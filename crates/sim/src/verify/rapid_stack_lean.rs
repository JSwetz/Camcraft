//! Law (d7), the shank and the holder on a leaning rapid (#9056) - our own reading of the shop rule "the whole tool, not the tip, must clear the work on a rapid" (machine-tool handbooks) on the verifier's rest model and the tilted band of [`super::tilt_band`]; no vendor material consulted.
//!
//! Law (d) stands down where the tip is at or over the stock top. That is
//! exact for an upright tool. A leaning tool carries its holder beside the
//! tip, and the rim of the holder stands under the tip's own height. This law
//! reads each shank and holder band of a leaning rapid, at each pose that the
//! rapid holds ([`super::midpose`]), whatever the height of the tip.
//!
//! The rapid is read at poses no more than [`STEP`] of travel apart at the far
//! end of the stack, both ends included. At each point of a lattice the law
//! keeps the lowest height at which a band stands ([`tilt_band::line_meets`],
//! the exact capped cylinder), and it reads the lowest point of each band's rim
//! at its own place, because that corner falls between the points. The rapid is named when stock stands over that
//! height: the lower of what the program ahead left (else the raw solid) and
//! what the cuts of this path before the rapid left, as law (d6) reads them
//! ([`super::rapid_stack`]).
//!
//! Air under an overhang of the part: a point with part material over the
//! band's highest point there is not read, as in [`super::rapids_posed`]. The
//! part itself is the solid law's (b2), which sweeps the whole stack of each
//! rapid.
//!
//! A straight rapid along its own axis, away from the tip, goes back through
//! the place where the stack stood, and law (c) reads the feed that put it
//! there. Only the far end of a band goes into new space. So that rapid is read
//! as the bands' far ends drawn out by the length of the run ([`far_ends`]):
//! the exact new space, at one pose.
//!
//! The finding is [`Warning::ShankHit`]. What can not be read (a number that is
//! not finite, a lattice of too many points, a rapid too long
//! for the pose count) proves nothing: the rapid is named.
//!
//! Limits. A sliver of stock that is thinner than half a cell can pass between
//! the points of the lattice. A cut of this path is a vertical disc of the
//! cutter's radius about its tip, also where the feed leaned, as law (c) reads
//! it. The flutes are not read: they are the cutter, law (d)'s. Raw stock under
//! an overhang of the part is read as air also where nothing cut it: a column
//! can not tell the two apart. Law (d) has the same limit.

use super::midpose::{self, Pose};
use super::probe::Cutter;
use super::rapid_stack::StandingStock;
use super::rest::Rest;
use super::sliced_stock::SlicedStock;
use super::stock_top_shell::closed_shell;
use super::tilt_band;
use super::types::{Mode, VerifyContext, Warning};
use super::upright::is_upright;

use crate::cl::{axis_to_angles, normalize_axis, Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

#[path = "rapid_stack_lattice.rs"]
mod lattice;
use lattice::{cell_tops, Lattice, Points};

/// The most travel at the stack's far end between two poses, mm:
/// [`midpose`]'s own interval. A wider one is a walk at its count cap.
const STEP: f64 = 0.5;
/// The ladder that the overhang planes are rounded up to, mm
/// ([`super::rapids_posed`]'s).
const PLANE: f64 = 0.5;
/// Off-axis travel that a withdrawal along the axis may carry, mm: rounding.
const LIFT_TOL: f64 = 1e-6;
/// The least turn in B, or about X, that a machine can make either way round, degrees: 180
/// less the step of an angle in a program. The posts write three decimals, so each of the
/// two letters is up to 0.0005 off. The walls of an STL (32-bit numbers) are some 1e-6
/// degrees off the vertical, and the program then has the same half turn.
const HALF_TURN: f64 = 180.0 - 1e-3;

/// A band `(bottom over the tip, radius, length)`.
type Band = (f64, f64, f64);
/// The tip and the unit axis at one place of the rapid.
type At = (Point3, [f64; 3]);

/// The shank and holder bands, each radius grown by the model excess and less
/// the gouge tolerance, as law (d6) reads them. A leaning band stands beside
/// the cutter, so a band no wider than it is read too, as law (c) does.
fn bands(cx: &VerifyContext) -> Vec<Band> {
    if matches!(cx.mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return Vec::new();
    }
    let judged = Cutter::judged(cx.tool, cx.cutter);
    let grow = cx.model_excess.max(0.0) - cx.gouge_tol;
    let real = |&(_, r, len): &Band| !(len <= 0.0 || r <= 0.0);
    judged.shank_bands().into_iter().chain(judged.holder_bands()).filter(real).map(|(above, r, len)| (above, (r + grow).max(0.0), len)).collect()
}

/// Whether this law reads `m`: a rapid with a held or stated pose off the
/// upright, a pose that is no direction included.
fn reads(m: &Move, pose: (Pose, Pose)) -> bool {
    let off = |a: Pose| a.is_some_and(|a| normalize_axis(a).is_none_or(|a| !is_upright(&a)));
    m.kind == MoveKind::Rapid && (off(pose.0) || off(pose.1))
}

/// The unit axis and the length of `m` where it is a straight run up its own
/// axis under one pose.
fn withdraws(m: &Move, pose: (Pose, Pose)) -> Option<([f64; 3], f64)> {
    let a = pose.1.and_then(normalize_axis)?;
    if m.arc.is_some() || midpose::change(pose.0, pose.1).is_some() {
        return None;
    }
    let d = [m.to.x - m.from.x, m.to.y - m.from.y, m.to.z - m.from.z];
    let h = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let off = [d[0] - a[0] * h, d[1] - a[1] * h, d[2] - a[2] * h];
    (h >= 0.0 && off[0].hypot(off[1]).hypot(off[2]) <= LIFT_TOL).then_some((a, h))
}

/// The space that `bands` enter on a run of `run` up their own axis, as bands
/// at the start of the run: each far end drawn out by `run`, up to the next
/// band that is as wide and ends farther out. Past that one, the wide band's
/// own place and its own far end hold the narrow one.
fn far_ends(bands: &[Band], run: f64) -> Vec<Band> {
    let far = |&(above, r, len): &Band| {
        let end = above + len;
        let wide = bands.iter().filter(|b| b.1 >= r && b.0 + b.2 > end);
        let to = wide.map(|b| b.0).fold(end + run, f64::min);
        (to > end).then_some((end, r, to - end))
    };
    bands.iter().filter_map(far).collect()
}

/// The unit axis of a pose, `None` for one that is no direction.
fn unit(a: Pose) -> Option<[f64; 3]> {
    a.map_or(Some([0.0, 0.0, 1.0]), normalize_axis)
}

/// Whether the turn from `a` to `b` is a half turn in B or more.
fn half_turn_in_b(a: [f64; 3], b: [f64; 3]) -> bool {
    (axis_to_angles(b)[1] - axis_to_angles(a)[1]).abs() >= HALF_TURN
}

/// The angles about X of a turn between two poses in the YZ plane that is a half turn
/// or more: B does not show it.
fn half_turn_about_x(a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
    midpose::turn_about_x(a, b).filter(|(from, to)| (to - from).abs() >= HALF_TURN)
}

/// Whether move `at` is a rapid that turns the tool axis by a half turn or more, so that a
/// machine can go either way round and this law reads the two ways (#9729). The words of a
/// finding on it name the turn and the way out.
#[must_use]
pub fn turns_two_ways(path: &Toolpath, at: usize) -> bool {
    let Some(m) = path.moves.get(at).filter(|m| m.kind == MoveKind::Rapid) else { return false };
    // The modal pose, as `midpose::poses` reads it: the first move starts on its own.
    let held = path.moves.iter().take(at).rev().find_map(|m| m.axis).or(if at == 0 { m.axis } else { None });
    let (Some(a), Some(b)) = (unit(held), unit(m.axis.or(held))) else { return false };
    half_turn_in_b(a, b) || half_turn_about_x(a, b).is_some()
}

/// The tip and the axis along `m`, both ends included, and the most travel of
/// the stack's far end between two of them. `None` where a place or a pose is
/// no number.
fn places(m: &Move, pose: (Pose, Pose), reach: f64, chord_tol: f64) -> Option<(Vec<At>, f64)> {
    let (a, b) = (unit(pose.0)?, unit(pose.1)?);
    if !reach.is_finite() {
        return None;
    }
    // From a half turn in B on, the letters do not say which way round the machine
    // goes (#8085, #9729): read the canonical way and the other way.
    let two_ways = half_turn_in_b(a, b);
    let mut out = Vec::new();
    let mut widest = 0.0f64;
    let mut push_walk = |ivs: Vec<midpose::Interval>| -> Option<()> {
        let last = *ivs.last()?;
        out.reserve(ivs.len() + 1);
        for iv in ivs {
            let run = (iv.p1.x - iv.p0.x).hypot(iv.p1.y - iv.p0.y).hypot(iv.p1.z - iv.p0.z);
            let turn = (iv.a1[0] - iv.a0[0]).hypot(iv.a1[1] - iv.a0[1]).hypot(iv.a1[2] - iv.a0[2]);
            let step = run + reach * turn;
            if !step.is_finite() {
                return None;
            }
            widest = widest.max(step);
            out.push((iv.p0, iv.a0));
        }
        out.push((last.p1, last.a1));
        Some(())
    };
    push_walk(midpose::even_intervals(m, a, b, reach, chord_tol))?;
    if two_ways {
        push_walk(midpose::even_intervals_other_way(m, a, b, reach, chord_tol))?;
    }
    // The same turn between two Y walls is about X, and B does not show it.
    if let Some((from, to)) = half_turn_about_x(a, b) {
        let round = if to >= from { to - 360.0 } else { to + 360.0 };
        for end in [to, round] {
            push_walk(midpose::even_intervals_about_x(m, (from, end), reach, chord_tol))?;
        }
    }
    Some((out, widest))
}

/// The plan boxes and the bottoms of the bands along `at`, those alone that
/// come under `top`. `None` when one of them is no number.
fn low_bands(bands: &[Band], at: &[At], excess: f64, top: f64) -> Option<Vec<Placed>> {
    let mut out = Vec::new();
    for &(tip, a) in at {
        for &(above, r, len) in bands {
            let col = tilt_band::lean(&a, above, r, len);
            let low = tip.z + col.lo - col.dip - excess;
            let c = Point2::new(tip.x + col.off.0, tip.y + col.off.1);
            if !(low.is_finite() && c.x.is_finite() && c.y.is_finite() && col.r.is_finite()) {
                return None;
            }
            if low < top {
                out.push(Placed { tip, a, band: (above, r, len), c, r: col.r });
            }
        }
    }
    Some(out)
}

/// One band at one place: the plan circle `c`, `r` holds all of it.
struct Placed {
    tip: Point3,
    a: [f64; 3],
    band: Band,
    c: Point2,
    r: f64,
}

impl Placed {
    /// The lowest point of the band's rim ([`tilt_band`]'s `w = -h`), which is
    /// a corner that falls between the points of a lattice. `None` upright,
    /// where the whole disc is that low.
    fn lowest(&self) -> Option<Point3> {
        let ([ax, ay, az], (above, r, len)) = (self.a, self.band);
        let h = ax.hypot(ay);
        let s = if az >= 0.0 { above } else { above + len };
        // h = (Z - az a) / sin: its plan part is -az (ax, ay) / sin.
        let out = s + r * az / h;
        let p = Point3::new(self.tip.x + ax * out, self.tip.y + ay * out, self.tip.z + s * az - r * h);
        (h > 0.0 && p.is_finite()).then_some(p)
    }
}

/// What the raw geometry says of rapid `m`.
enum Reading {
    /// Each band stays at or over the stock top.
    Clear,
    /// The bands that come under it.
    Low(Vec<Placed>),
    /// It proves nothing.
    Unread,
}

fn read(m: &Move, pose: (Pose, Pose), bands: &[Band], cx: &VerifyContext) -> Reading {
    let reach = bands.iter().map(|&(above, _, len)| above + len).fold(0.0, f64::max);
    let top = cx.stock_top_z - cx.z_tol;
    if !top.is_finite() {
        return Reading::Unread;
    }
    let excess = cx.model_excess.max(0.0);
    if let Some((a, run)) = withdraws(m, pose) {
        return match low_bands(&far_ends(bands, run), &[(m.from, a)], excess, top) {
            None => Reading::Unread,
            Some(p) if p.is_empty() => Reading::Clear,
            Some(p) => Reading::Low(p),
        };
    }
    let Some((at, widest)) = places(m, pose, reach, cx.gouge_tol) else { return Reading::Unread };
    // A walk at its count cap: between two of its poses the stack can come
    // lower by that much, so only a rapid that is clear by more is clear.
    let coarse = widest > STEP + 1e-6;
    let top = if coarse { top + widest } else { top };
    match low_bands(bands, &at, excess, top) {
        None => Reading::Unread,
        Some(p) if p.is_empty() => Reading::Clear,
        Some(_) if coarse => Reading::Unread,
        Some(p) => Reading::Low(p),
    }
}

/// The leaning rapids of `path` with a shank or holder band under the stock
/// top. Cheap: it reads no grid and no cut, so the caller cuts the program
/// ahead only when a rapid is left.
#[must_use]
pub fn leaning_stack_suspects(path: &Toolpath, cx: &VerifyContext) -> Vec<usize> {
    let bands = bands(cx);
    if bands.is_empty() {
        return Vec::new();
    }
    let poses = midpose::poses(path);
    let rapids = path.moves.iter().zip(poses).enumerate().filter(|(_, (m, pose))| reads(m, *pose));
    rapids.filter(|(_, (m, pose))| !matches!(read(m, *pose, &bands, cx), Reading::Clear)).map(|(i, _)| i).collect()
}

/// Name each of the `suspects` ([`leaning_stack_suspects`]) whose shank or
/// holder meets stock that stands at the rapid. `warns` are the findings so
/// far: a rapid that they name as a rapid in stock or a shank hit is not named
/// again. `bodies` as [`super::verify_bodies`] reads them.
pub fn leaning_stack_hits(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    suspects: &[usize],
    stock: &StandingStock<'_>,
    warns: &mut Vec<Warning>,
) {
    let named: std::collections::HashSet<usize> = warns
        .iter()
        .filter_map(|w| match *w {
            Warning::ShankHit { at, .. } | Warning::RapidInStock { at } => Some(at),
            _ => None,
        })
        .collect();
    let open: Vec<usize> = suspects.iter().copied().filter(|i| !named.contains(i)).collect();
    if open.is_empty() {
        return;
    }
    let (bands, poses) = (bands(cx), midpose::poses(path));
    let rest = Rest::new(path, cx, cx.gouge_tol, bodies);
    // An open shell bounds nothing: the raw stock then stands to its cap.
    let stock = &StandingStock { solid: stock.solid.filter(|s| stock.prior.is_none() && closed_shell(s)), ..*stock };
    for i in open {
        let (Some(m), Some(&pose)) = (path.moves.get(i), poses.get(i)) else { continue };
        let hit = match read(m, pose, &bands, cx) {
            Reading::Clear => false,
            Reading::Unread => true,
            Reading::Low(placed) => meets(&rest, stock, i, &placed),
        };
        if hit {
            warns.push(Warning::ShankHit { at: i, part: false, point: None, short_mm: 0.0 });
        }
    }
}

/// Whether one of the `placed` bands meets stock that stands before move `at`.
fn meets(rest: &Rest, stock: &StandingStock<'_>, at: usize, placed: &[Placed]) -> bool {
    let cx = rest.cx();
    let l = match Lattice::under(placed, stock) {
        Err(()) => return true,
        Ok(None) => return false, // beside the grid of the program ahead
        Ok(Some(l)) => l,
    };
    let (mut corners, mut centres) = (Points::new(&l, 0.0, 1), Points::new(&l, 0.5, 0));
    for p in placed {
        corners.lay(p, cx.model.is_some());
        centres.lay(p, cx.model.is_some());
    }
    let raw = stock.solid.map(|s| cell_tops(s, &l));
    let excess = cx.model_excess.max(0.0);
    // An outline from slices can end inside the metal: the facets are read there, as law (d) does (#9360).
    let sliced = stock.facets.filter(|_| stock.prior.is_none()).and_then(|f| SlicedStock::of(&VerifyContext { stock_facets: Some(f), ..cx.clone() }));
    // Raw metal at `q` between the band's low side and what still stands there.
    let in_stock = |q: Point2, low: f64, left: f64| {
        stock.outline.map_or_else(|| rest.in_stock(q), |o| o.contains(q)) || sliced.as_ref().is_some_and(|s| s.metal(q, low, left))
    };
    // Whether `top`, the stock ahead of this path in the cell, and its cuts leave stock
    // over the band at a point. A height that is no number is stock.
    let struck = |q: Point2, (low, high): (f64, f64), top: f64| {
        if low == f64::INFINITY {
            return false; // no band stands on this point
        }
        let low = low - excess + cx.z_tol;
        let over = |z: f64| z.partial_cmp(&low).is_none_or(|o| o.is_gt());
        let (top, left) = (top.min(cx.stock_top_z), rest.surface_before(q, at));
        if !over(top) || !over(left) || (stock.prior.is_none() && !in_stock(q, low, top.min(left))) {
            return false;
        }
        let plane = (high.min(cx.stock_top_z) / PLANE).ceil() * PLANE;
        cx.model.is_none() || rest.part_over(q, plane, at) != Some(true)
    };
    let top_of = |ix: usize, iy: usize| match (stock.prior, &raw) {
        (Some(p), _) => p.top_at(l.ix + ix, l.iy + iy),
        (None, Some(tops)) => tops.get(iy * l.nx + ix).copied().unwrap_or(f64::NAN),
        (None, None) => cx.stock_top_z,
    };
    // The lowest point of each band, exactly.
    let rim = placed.iter().filter_map(|p| p.lowest().map(|low| (p, low))).any(|(p, low)| {
        let (ix, iy) = (((low.x - l.x0) / l.cell).floor(), ((low.y - l.y0) / l.cell).floor());
        if !(ix >= 0.0 && iy >= 0.0 && ix < l.nx as f64 && iy < l.ny as f64) {
            return false; // beside the grid of the program ahead
        }
        let col = tilt_band::lean(&p.a, p.band.0, p.band.1, p.band.2);
        let cell = (ix as usize, iy as usize);
        struck(Point2::new(low.x, low.y), (low.z, p.tip.z + col.hi + col.dip), top_of(cell.0, cell.1))
    });
    rim || (0..l.ny).any(|iy| {
        (0..l.nx).any(|ix| {
            let top = top_of(ix, iy);
            if top == f64::NEG_INFINITY {
                return false; // no stock in this cell
            }
            let of = |p: &Points, px: usize, py: usize| {
                let span = p.span.get(py * p.nx + px).copied().unwrap_or((f64::NAN, f64::NAN));
                struck(p.at(px, py), span, top)
            };
            of(&centres, ix, iy) || [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|&(dx, dy)| of(&corners, ix + dx, iy + dy))
        })
    })
}

#[cfg(test)]
#[path = "rapid_stack_lean_tests.rs"]
mod tests;
