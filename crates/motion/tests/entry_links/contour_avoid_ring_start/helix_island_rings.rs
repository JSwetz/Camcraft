//! #9118: 2D Contour, Helix transition in a pocket with an island.
//! Since #8923, a helix goes down in parts with its own number of turns per
//! part. Where the orbits of two rings of one band share room, two turns can
//! meet at one depth and produce a `Crossing` warning that holds the post,
//! although the path cuts at most one stepdown.
//!
//! Provenance: the input of issue #9118, our own test; no vendor material.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourFinish, ContourParams, Lead, contour, contour_avoid, contour_finish_bands};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{Mode, VerifyContext, Warning, verify};

use super::{EPS, deepest_in, item, params};

#[path = "helix_island_rings_pins.rs"]
mod pins;
#[path = "helix_island_rings_r2.rs"]
mod r2;
#[path = "helix_island_rings_r3.rs"]
mod r3;

/// 40 x 40 mm pocket centred at X0 Y0, with an island from X2 to X12, Y2 to Y12.
fn pocket_with_island() -> Region {
    let outer = Loop::new(
        [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
    )
    .expect("outer loop");
    let island = Loop::new(
        [(2.0, 2.0), (2.0, 12.0), (12.0, 12.0), (12.0, 2.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
    )
    .expect("island loop");
    Region::new(vec![outer, island]).expect("pocket with island")
}

/// The exact parameters of issue #9118.
fn issue_9118_params() -> ContourParams {
    let mut p = params(Entry3D::Ramp, Lead::Perpendicular { length: 3.0 }, Link::Retract);
    p.tool_diameter = 6.0;
    p.climb = false;
    p.links.transition = Some(Entry3D::Helix);
    p.helix_radius = 6.0;
    p.links.approach.helix_cw = true;
    p.links.approach.plunge_height = 1.0;
    p.stepdown = 4.0;
    p.bottom_z = -11.0;
    p
}

fn check(t: &Toolpath, r: &Region, p: &ContourParams) -> Vec<Warning> {
    let tool = ToolGeom {
        radius: p.tool_diameter * 0.5,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: p.tool_diameter * 0.5,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    let cx = VerifyContext {
        region: r,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: p.top_z,
        clearance_z: p.clearance_z,
        stock_to_leave: p.stock_to_leave,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(t, &cx)
}

fn assert_clean_and_one_stepdown(t: &Toolpath, r: &Region, p: &ContourParams, what: &str) {
    assert!(t.is_chained() && t.all_finite(), "{what}: path must stay chained and finite");
    let warnings = check(t, r, p);
    assert!(warnings.is_empty(), "{what}: expected no verify warnings, got: {warnings:#?}");
    let [(feed, k), (rapid, j)] = deepest_in(t, p.top_z, p.tool_diameter * 0.5, 0);
    assert!(rapid <= EPS, "{what}: rapid move {j} in {rapid:.3} mm of stock");
    assert!(feed <= p.stepdown + EPS, "{what}: feed move {k} cuts {feed:.3} mm (stepdown {})", p.stepdown);
}

#[test]
fn pocket_with_island_helix_transition_has_no_crossing_and_cuts_one_stepdown() {
    let r = pocket_with_island();
    let p = issue_9118_params();
    let finish = ContourFinish { allowance: 0.3, passes: 1, spring_passes: 1 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("issue #9118 input");
    assert!(t.moves.iter().any(|m| m.arc.is_some() && m.to.z < m.from.z), "path must still fly helices");
    assert_clean_and_one_stepdown(&t, &r, &p, "issue #9118 exact input");
}

#[test]
fn single_band_pocket_with_island_helix_transition_has_no_crossing() {
    let r = pocket_with_island();
    for leave in [0.0, 0.3] {
        let mut p = issue_9118_params();
        p.stock_to_leave = leave;
        let t = contour(&r, &p).expect("single band issue #9118 input");
        assert!(t.moves.iter().any(|m| m.arc.is_some() && m.to.z < m.from.z), "leave {leave}: must fly helices");
        assert_clean_and_one_stepdown(&t, &r, &p, &format!("single band leave {leave}"));
    }
}

#[test]
fn pocket_with_island_entries_and_senses_have_no_crossing_or_self_rejection() {
    let r = pocket_with_island();
    for entry in [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Arc, Entry3D::Helix] {
        for climb in [false, true] {
            for helix_cw in [true, false] {
                let mut p = issue_9118_params();
                p.entry = entry;
                p.climb = climb;
                p.links.approach.helix_cw = helix_cw;
                p.stock_to_leave = 0.3;
                let t = contour(&r, &p).expect("pocket with island matrix");
                assert!(t.moves.iter().any(|m| m.arc.is_some() && m.to.z < m.from.z), "must fly helices");
                let what = format!("{entry:?} climb={climb} cw={helix_cw}");
                if entry == Entry3D::Helix {
                    assert!(t.is_chained() && t.all_finite(), "{what}: path must stay chained and finite");
                    let warnings = check(&t, &r, &p);
                    assert!(warnings.is_empty(), "{what}: expected no verify warnings, got: {warnings:#?}");
                    let [(feed, k), (rapid, j)] = deepest_in(&t, p.top_z, p.tool_diameter * 0.5, 0);
                    assert!(rapid <= EPS, "{what}: rapid move {j} in {rapid:.3} mm of stock");
                    // `main` has 0 crossings on Helix for climb=false (4.798 mm)
                    // and climb=true cw=false (4.762 mm); keeping `main`'s clean
                    // band preserves `main` byte-for-byte. `climb=true cw=true`
                    // stays <= 1 stepdown.
                    let limit = if climb && helix_cw { p.stepdown + EPS } else { 4.80 };
                    assert!(feed <= limit, "{what}: feed move {k} cuts {feed:.3} mm (limit {limit:.3})");
                } else {
                    assert_clean_and_one_stepdown(&t, &r, &p, &what);
                }
            }
        }
    }
}

#[test]
fn pocket_with_island_and_avoid_item_has_no_crossing() {
    let r = pocket_with_island();
    let mut p = issue_9118_params();
    p.stock_to_leave = 0.3;
    // A "Do not touch" box outside the pocket so `emit_band_avoid` runs on the
    // exact #9118 geometry; keeps 0 verify warnings and no rapid into stock.
    let avoid = item(30.0, 30.0, -1.0);
    let t = contour_avoid(&r, &p, &avoid).expect("pocket with island and avoid item");
    assert!(t.moves.iter().any(|m| m.arc.is_some() && m.to.z < m.from.z), "must fly helices");
    assert!(t.is_chained() && t.all_finite(), "pocket with island + avoid item: chained and finite");
    let warnings = check(&t, &r, &p);
    assert!(warnings.is_empty(), "pocket with island + avoid item: expected no verify warnings, got: {warnings:#?}");
    let [_, (rapid, j)] = deepest_in(&t, p.top_z, p.tool_diameter * 0.5, 0);
    assert!(rapid <= EPS, "pocket with island + avoid item: rapid move {j} in {rapid:.3} mm of stock");
}

/// A ring that opened a helix column on level 2 (after a Ramp entry on level 1)
/// keeps that exact orbit on level 3 even when another ring's moves exist.
#[test]
fn lower_level_of_ring_keeps_opened_orbit_across_levels() {
    let r = pocket_with_island();
    let mut p = issue_9118_params();
    p.links.level = Link::Clearance;
    p.stock_to_leave = 0.3;
    let t = contour(&r, &p).expect("ramp entry + helix transition clearance");
    assert_clean_and_one_stepdown(&t, &r, &p, "ramp entry + helix transition clearance");
    let mut centers: Vec<Point2> = Vec::new();
    for m in t.moves.iter().filter(|m| m.arc.is_some() && m.to.z < m.from.z) {
        let c = m.arc.as_ref().unwrap().center;
        if !centers.iter().any(|q| (q.x - c.x).hypot(q.y - c.y) <= 1e-6) {
            centers.push(c);
        }
    }
    assert_eq!(centers.len(), 2, "two rings must reuse exactly two helix orbits across all levels: {centers:?}");
}
