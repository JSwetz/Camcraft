//! Issue #1091: generate's wiring of `verify::acquit_by_stock_top` - a vertical dive the column law convicted against the stock's highest point is re-read against the stock and part solids under the tool; our own reading of the shop rule "never rapid into uncut stock", no vendor material consulted.

use std::borrow::Cow;

use crate::cl::Toolpath;
use crate::operation::SrcRef;
use crate::geometry::Triangle;
use crate::tools::ToolGeom;
use crate::verify::{self, Mode, VerifyContext, Warning};

use super::material::{Material, Z_TOL};

/// Re-read `warns`' dive convictions against the solids that bound what
/// the op can meet, in the path's own frame: `stock`, the stock the
/// column law judged (`material_source::judged_stock`, [`stock_solids`]), and
/// `part`, the op's own material. With no judged stock the column law read the op's
/// region in its place - no solid bounds that reading, so every
/// conviction stands. The caller passes no stock either when the stock's
/// chord is unknown (#1091 review, #1056: a from-model copy whose source
/// is gone - `model_fidelity::stock_fidelity_known`). `excess` is the op's model excess (#864/#904):
/// the material may stand that much outside its facets. Only removes
/// convictions (see the sim's module). #2658: the feed plunges of law (d3)
/// too (`verify::acquit_plunge_by_stock_top`).
pub(super) fn acquit(
    path: &Toolpath,
    mode: Mode,
    stock: &[&[Triangle]],
    part: &[Triangle],
    tool: &ToolGeom,
    excess: f64,
    warns: &mut Vec<Warning>,
) {
    if stock.is_empty() {
        return;
    }
    let solids = [stock, &[part]].concat();
    if warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })) {
        verify::acquit_by_stock_top(path, mode, &solids, tool, Z_TOL, excess, warns);
    }
    // #2658: a feed plunge (#3679) the depth law read against the stock's
    // highest point, re-read against the same solids under the tool.
    if warns.iter().any(|w| matches!(w, Warning::PlungeTooDeep { .. })) {
        verify::acquit_plunge_by_stock_top(path, mode, &solids, tool.radius, Z_TOL, excess, warns);
    }
}

/// #5448, #9463: law (c4), law (c) and leaning stock convictions are
/// re-read against `stock` (including any wider round solid) and `part`
/// in the frame `cx` was judged in, `bodies` as the verdict read them.
/// With no stock, every conviction stands. Only removes convictions.
pub(super) fn acquit_kerf(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    stock: &[&[Triangle]],
    part: &[Triangle],
    warns: &mut Vec<Warning>,
) {
    if stock.is_empty() {
        return;
    }
    if !warns.iter().any(|w| matches!(w, Warning::ShankHit { part: false, .. })) {
        return;
    }
    let mut solids = stock.to_vec();
    if !part.is_empty() {
        solids.push(part);
    }
    verify::acquit_kerf_by_stock_top(path, cx, bodies, &solids, Z_TOL, warns);
}

/// #1091, #5448, #9463: both re-reads of one verdict, in the frame `cx`
/// was judged in - [`acquit`] for a dive against `stock`, then
/// [`acquit_kerf`] for law (c)/(c4)/(c5) against `kerf` ([`kerf_stock`]
/// in that frame, plus any wider round solid), each with `m`, the op's
/// material as the verdict read it. When a carried setup judged the upright
/// box around a turned stock, `carried` supplies the proved closed stock
/// solid(s) and their mesh error so remaining stock shank findings are
/// re-read against the true turned stock too. The caller passes no solid
/// for a stock whose chord is unknown. Only removes convictions.
pub(super) fn acquit_both(
    path: &Toolpath,
    cx: &VerifyContext,
    m: &Material,
    stock: &[&[Triangle]],
    kerf: Option<&[Triangle]>,
    carried: Option<&super::rapid_stack::Carried>,
    warns: &mut Vec<Warning>,
) {
    acquit(path, cx.mode, stock, &m.facets, cx.tool, m.excess, warns);
    if kerf.is_some() && warns.iter().any(|w| matches!(w, Warning::ShankHit { part: false, .. })) {
        let round = round_solid(cx, kerf);
        let kerf_solids = stock_solids(kerf, round.as_deref());
        acquit_kerf(path, cx, &m.bodies, &kerf_solids, &m.facets, warns);
    }
    if let Some(carried) = carried
        && kerf.is_some()
        && !carried.solids.is_empty()
        && warns.iter().any(|w| matches!(w, Warning::ShankHit { part: false, .. }))
    {
        let solids: Vec<&[Triangle]> = carried.solids.iter().map(Vec::as_slice).collect();
        let excess = if cx.model_excess.is_finite() && carried.error.is_finite() {
            cx.model_excess.max(carried.error)
        } else {
            f64::NAN
        };
        let cx_carried = VerifyContext { model_excess: excess, ..cx.clone() };
        acquit_kerf(path, &cx_carried, &m.bodies, &solids, &m.facets, warns);
    }
}

/// #5448: the stock [`acquit_kerf`] reads, in the world frame: the judged
/// stock, else - for a Stock source, whose source IS the stock and has no
/// separate judged one - the source's own facets (`material`), as the tap
/// entry and the band around the parts read it. Under a compound index
/// the verdict caps an uncut column at the corner max of the stock's world
/// box in the plane's frame, far over a turned stock's own top; with no
/// stock to re-read, every pass of a Stock pocket there was a shank hit.
/// A model source with no judged stock keeps none: its region stands in.
pub(super) fn kerf_stock<'a>(judged: Option<&'a [Triangle]>, src: &SrcRef, material: &'a [Triangle]) -> Option<&'a [Triangle]> {
    judged.or_else(|| matches!(src, SrcRef::Stock).then_some(material))
}

/// #9289: `stock` ([`kerf_stock`]'s answer) as the re-reads that clear a rapid may read it. The mesh of
/// a round stands inside its true circle, so a rapid that law (d) holds there
/// meets no facet of it, and a lower part under the tool cleared the rapid.
/// The round gives a second solid that holds the circle, upright or on its side
/// (#9335); each other stock gives none.
pub(super) fn round_solid(cx: &VerifyContext, stock: Option<&[Triangle]>) -> Option<Vec<Triangle>> {
    let stock = stock?;
    verify::RoundStock::of(cx).map(|r| r.around(stock)).or_else(|| cx.round_bar.map(|b| b.solid()))
}

/// #9335: the bar that a declared round is, from `stock` ([`kerf_stock`]'s
/// answer, in the frame of the path), for `VerifyContext::round_bar`.
pub(super) fn round_bar(analytic: bool, stock: Option<&[Triangle]>) -> Option<verify::RoundBar> {
    stock.filter(|_| analytic).and_then(verify::RoundBar::of)
}

/// The solids that stand for the judged stock: itself, and [`round_solid`]
/// beside it. On a round that leans the wider one has a flatter top, so alone it
/// would stand lower than the stock on the high side. Empty without a stock.
pub(super) fn stock_solids<'a>(stock: Option<&'a [Triangle]>, round: Option<&'a [Triangle]>) -> Vec<&'a [Triangle]> {
    stock.map_or_else(Vec::new, |s| std::iter::once(s).chain(round).collect())
}

/// [`stock_solids`] for the re-read at Clearance (`clearance_stock::Reread`),
/// which also runs without a judged stock: for a Stock source the mesh is then the
/// part, and the round stands beside it (#9335). [`acquit`] keeps none there.
pub(super) fn clearance_solids<'a>(stock: Option<&'a [Triangle]>, round: Option<&'a [Triangle]>) -> Vec<&'a [Triangle]> {
    stock.into_iter().chain(round).collect()
}

/// #9000: the footprint of `stock` ([`kerf_stock`]'s answer, in the frame
/// of the path) for `VerifyContext::stock_outline`, where the context names
/// no stock region. A Slot off the stock has its own channel for a region,
/// so without it the stock under a holder beside the channel read as air.
pub(super) fn outline(stock_region: Option<&crate::geo2d::Region>, stock: Option<&[Triangle]>) -> Option<crate::geo2d::Region> {
    if stock_region.is_some() {
        return None;
    }
    crate::geometry::slice::project(stock?, super::material::FOOTPRINT_SAMPLES).ok().filter(|r| !r.is_empty())
}

/// #5645 review: every solid a tilted plane's corner cap was raised over
/// (`first_traverse::tilted_stock_top`: the stock and the op's own
/// material), for `VerifyContext::cap_solids`, in the plane's frame.
/// `stock` is [`tilted_solid`]'s answer and `part` the material's facets,
/// the pair [`acquit`] reads. A part taller than its stock is material
/// over the slab, so the slab alone proves no shank clear. No stock solid
/// gives no list: the part alone bounds nothing, and the cap stands.
pub(super) fn cap_solids<'a>(stock: Option<&'a [Triangle]>, part: &'a [Triangle]) -> Vec<&'a [Triangle]> {
    let Some(stock) = stock else { return Vec::new() };
    if part.is_empty() { vec![stock] } else { vec![stock, part] }
}

/// #4816: the stock solid a tilted plane's shank law may read under its
/// corner cap (the first of `VerifyContext::cap_solids`), in the plane's frame.
/// `judged` is the judged stock's facets in that frame, and `stock_box`
/// builds the stock box there for a stock that has no facets (a box or a
/// cylinder: the box is the solid, or holds it). An unknown stock chord
/// (#1056, `model_fidelity::stock_fidelity_known`) gives no solid, and
/// never the box in its place: the corner cap stands and the hit stays.
/// The sim gates what is passed here once more (closed shell, excess).
pub(super) fn tilted_solid<'a>(
    judged: Option<&'a [Triangle]>,
    fidelity_known: bool,
    stock_box: impl FnOnce() -> Option<Vec<Triangle>>,
) -> Option<Cow<'a, [Triangle]>> {
    if !fidelity_known {
        return None;
    }
    match judged {
        Some(s) if !s.is_empty() => Some(Cow::Borrowed(s)),
        _ => stock_box().filter(|s| !s.is_empty()).map(Cow::Owned),
    }
}

#[cfg(test)]
mod tests {
    use super::{cap_solids, tilted_solid};
    use crate::geometry::{Point3, cube};

    /// #5645 review: a stock whose chord is unknown is no solid to acquit
    /// against, and the box does not stand in for it.
    #[test]
    fn an_unknown_stock_chord_passes_no_solid_and_no_box() {
        let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0));
        let facets = mesh.facets.to_vec();
        let boxed = || Some(facets.clone());
        assert!(tilted_solid(Some(&facets), false, boxed).is_none());
        assert!(tilted_solid(Some(&[]), false, boxed).is_none());
        assert!(tilted_solid(None, false, boxed).is_none());
        // Known: the judged stock, or the box for a stock with no facets.
        assert_eq!(tilted_solid(Some(&facets[..2]), true, boxed).map(|s| s.len()), Some(2));
        assert_eq!(tilted_solid(None, true, boxed).map(|s| s.len()), Some(facets.len()));
        assert!(tilted_solid(None, true, || Some(Vec::new())).is_none());
        assert!(tilted_solid(None, true, || None).is_none());
    }

    /// #9289 review: a traverse over the high side of a round that leans by 5
    /// degrees. The two solids hold it 0.03 mm under the top of the mesh, where
    /// the wider solid alone cleared it, and they clear it over the top.
    #[test]
    fn the_wider_solid_of_a_leaning_round_never_reads_under_its_mesh() {
        use super::{round_solid, stock_solids};
        use crate::cl::{Move, MoveKind, Toolpath};
        use crate::geo2d::{Loop, Point2, Region};
        use crate::geometry::Triangle;
        use crate::verify::{self, Mode, ToolGeom, VerifyContext, Warning};
        let (s, c) = 5.0_f64.to_radians().sin_cos();
        let at = |k: usize, z: f64| {
            let (y, x) = (std::f64::consts::TAU * (k % 32) as f64 / 32.0).sin_cos();
            Point3::new(150.0 * x, 150.0 * y * c - z * s, 150.0 * y * s + z * c)
        };
        let mid = |z: f64| Point3::new(0.0, -z * s, z * c);
        let stock: Vec<Triangle> = (0..32)
            .flat_map(|k| {
                let (a, b, d, e) = (at(k, 0.0), at(k + 1, 0.0), at(k + 1, 30.0), at(k, 30.0));
                [Triangle::new(a, b, d), Triangle::new(a, d, e), Triangle::new(mid(0.0), b, a), Triangle::new(mid(30.0), e, d)]
            })
            .collect();
        let outline = Region::new(vec![Loop::new((0..32).map(|k| at(k, 0.0)).map(|p| Point2::new(p.x, p.y)).collect()).expect("loop")]).expect("region");
        let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 3.0, holder_len: 30.0 };
        let cx = VerifyContext { stock: Some(&outline), analytic_stock: true, tool: &tool, ..VerifyContext::default() };
        let held = |solids: &[&[Triangle]], z: f64| {
            let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, Point3::new(-20.0, 112.5, z), Point3::new(20.0, 112.5, z), None)], ..Toolpath::default() };
            let mut warns = vec![Warning::RapidInStock { at: 0 }];
            verify::acquit_traverses_by_solids(&path, Mode::Boundary, solids, &tool, (z, 1e-3, 0.0), &mut warns);
            !warns.is_empty()
        };
        // The top plane of the mesh at the far rim of the strip.
        let top = 30.0 * c + (115.5 + 30.0 * s) * s / c;
        let round = round_solid(&cx, Some(&stock)).expect("a solid");
        let two = stock_solids(Some(&stock), Some(&round));
        assert!(!held(&[&round], top - 0.03), "the wider solid alone reads lower");
        assert!(held(&two, top - 0.03), "in the mesh");
        assert!(!held(&two, top + 0.2), "over both");
    }

    /// #5645 review: the part is under the cap with the stock, and never
    /// without it.
    #[test]
    fn the_cap_solids_are_the_stock_and_the_part_or_nothing() {
        let stock = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0)).facets.to_vec();
        let part = cube(Point3::new(2.0, 2.0, 0.0), Point3::new(8.0, 8.0, 30.0)).facets.to_vec();
        let both = cap_solids(Some(&stock), &part);
        assert_eq!(both.len(), 2);
        assert!(std::ptr::eq(both[0], &stock[..]) && std::ptr::eq(both[1], &part[..]));
        assert_eq!(cap_solids(Some(&stock), &[]).len(), 1, "no part: the stock alone");
        assert!(cap_solids(None, &part).is_empty(), "no stock solid: no acquittal");
    }

    /// Kills `law:103` (carried mesh error dropped), `law:105` (non-finite
    /// carried error fails open), and `law:97` (carried re-read without a
    /// known judged stock).
    #[test]
    fn acquit_both_respects_carried_error_non_finite_and_known_stock() {
        use super::acquit_both;
        use super::super::material::Material;
        use super::super::rapid_stack::Carried;
        use crate::cl::{Move, MoveKind, Toolpath};
        use crate::geo2d::{Loop, Point2, Region};
        use crate::tools::ToolGeom;
        use crate::verify::{Mode, VerifyContext, Warning};

        let big_box = cube(Point3::new(-40.0, -40.0, -10.0), Point3::new(40.0, 40.0, 40.0)).facets.to_vec();
        let small_box = cube(Point3::new(-5.0, -5.0, -10.0), Point3::new(5.0, 5.0, 5.0)).facets.to_vec();
        let stock_xy = Region::new(vec![Loop::new(vec![
            Point2::new(-40.0, -40.0), Point2::new(40.0, -40.0),
            Point2::new(40.0, 40.0), Point2::new(-40.0, 40.0),
        ]).expect("loop")]).expect("region");
        let tool = ToolGeom {
            radius: 5.0, nose_radius: 0.0, flute_len: 15.0,
            shank_radius: 5.0, shank_len: 45.0, holder_radius: 10.0, holder_len: 20.0,
        };
        let ax = [0.1_f64, 0.0, (1.0 - 0.01_f64).sqrt()];
        // Shank (r=5) at x=12, z=0..45 clears small_box (x<=5) by ~2 mm, hits big_box.
        let m = Move {
            rotary: None, kind: MoveKind::Feed,
            from: Point3::new(12.0, 0.0, -15.0), to: Point3::new(12.0, 5.0, -15.0),
            feed: Some(500.0), arc: None, axis: Some(ax),
        };
        let path = Toolpath { moves: vec![m, m], ..Toolpath::default() };
        let cx = VerifyContext {
            region: &stock_xy, stock: Some(&stock_xy), tool: &tool,
            mode: Mode::Envelope, stock_top_z: 40.0, clearance_z: 60.0,
            gouge_tol: 0.01, z_tol: 1e-3, ..VerifyContext::default()
        };
        let mat = Material { facets: Vec::new(), top: 40.0, bodies: Vec::new(), excess: 0.0, file_tolerance: false };

        // Control: known judged stock + zero carried error acquits against small_box.
        let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
        let c_ok = Carried { solids: vec![small_box.clone()], error: 0.0 };
        acquit_both(&path, &cx, &mat, &[&big_box], Some(&big_box), Some(&c_ok), &mut w);
        assert!(w.is_empty(), "control with zero carried error must acquit: {w:?}");

        // Large carried mesh error bridges the ~2 mm gap and keeps the hit (`law:103`).
        let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
        let c_err = Carried { solids: vec![small_box.clone()], error: 5.0 };
        acquit_both(&path, &cx, &mat, &[&big_box], Some(&big_box), Some(&c_err), &mut w);
        assert_eq!(w.len(), 1, "carried mesh error bridging the gap must keep hit");

        // Non-finite carried error fails closed (`law:105`).
        for bad in [f64::NAN, f64::INFINITY] {
            let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
            let c_bad = Carried { solids: vec![small_box.clone()], error: bad };
            acquit_both(&path, &cx, &mat, &[&big_box], Some(&big_box), Some(&c_bad), &mut w);
            assert_eq!(w.len(), 1, "non-finite carried error {bad} must fail closed");
        }

        // Without a known judged stock (`kerf: None`), carried re-read does not run (`law:97`).
        let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
        acquit_both(&path, &cx, &mat, &[], None, Some(&c_ok), &mut w);
        assert_eq!(w.len(), 1, "carried re-read without known judged stock must keep hit");
    }

    /// Kills `law:92` (no wider round solid in `acquit_both`): a shank standing
    /// in the chord-sag crescent outside a faceted 32-gon cylinder mesh yet
    /// inside the true circle MUST stay convicted.
    #[test]
    fn acquit_both_keeps_hit_in_wider_round_solid_crescent() {
        use super::{acquit_both, round_solid};
        use super::super::material::Material;
        use crate::cl::{Move, MoveKind, Toolpath};
        use crate::geo2d::{Loop, Point2, Region};
        use crate::geometry::Triangle;
        use crate::tools::ToolGeom;
        use crate::verify::{Mode, VerifyContext, Warning};

        let (r, n) = (150.0_f64, 32usize);
        let pt = |k: usize, z: f64| {
            let a = std::f64::consts::TAU * (k % n) as f64 / n as f64;
            Point3::new(r * a.cos(), r * a.sin(), z)
        };
        let cyl: Vec<Triangle> = (0..n)
            .flat_map(|k| {
                let (a, b, d, e) = (pt(k, 0.0), pt(k + 1, 0.0), pt(k + 1, 30.0), pt(k, 30.0));
                [
                    Triangle::new(a, b, d), Triangle::new(a, d, e),
                    Triangle::new(Point3::new(0.0, 0.0, 0.0), b, a),
                    Triangle::new(Point3::new(0.0, 0.0, 30.0), e, d),
                ]
            })
            .collect();
        let outline = Region::new(vec![Loop::new(
            (0..n).map(|k| pt(k, 0.0)).map(|p| Point2::new(p.x, p.y)).collect(),
        ).expect("loop")]).expect("region");
        let tool = ToolGeom {
            radius: 3.0, nose_radius: 0.0, flute_len: 5.0,
            shank_radius: 3.0, shank_len: 30.0, holder_radius: 3.0, holder_len: 20.0,
        };
        // Midpoint of chord 0 (pi/32) is at 150*cos(pi/32) = 149.278 mm.
        // Shank (r=3) at 152.6 mm has inner edge 149.6 mm: clears the 32-gon mesh
        // facet yet sits 0.4 mm inside the true R=150 circle (wider round solid).
        let ang = std::f64::consts::PI / n as f64;
        let (x, y) = (152.6 * ang.cos(), 152.6 * ang.sin());
        let ax = [0.005_f64, 0.0, (1.0 - 0.000025_f64).sqrt()];
        let m = Move {
            rotary: None, kind: MoveKind::Feed,
            from: Point3::new(x, y, 0.0), to: Point3::new(x, y, 0.0),
            feed: Some(500.0), arc: None, axis: Some(ax),
        };
        let path = Toolpath { moves: vec![m, m], ..Toolpath::default() };
        let cx = VerifyContext {
            region: &outline, stock: Some(&outline), analytic_stock: true,
            tool: &tool, mode: Mode::Envelope, stock_top_z: 30.0, clearance_z: 50.0,
            gouge_tol: 0.01, z_tol: 1e-3, ..VerifyContext::default()
        };
        assert!(round_solid(&cx, Some(&cyl)).is_some(), "32-gon must build wider round solid");
        let mat = Material { facets: Vec::new(), top: 30.0, bodies: Vec::new(), excess: 0.0, file_tolerance: false };
        let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
        acquit_both(&path, &cx, &mat, &[&cyl], Some(&cyl), None, &mut w);
        assert_eq!(w.len(), 1, "shank inside wider round solid crescent must stay convicted");
    }
}
