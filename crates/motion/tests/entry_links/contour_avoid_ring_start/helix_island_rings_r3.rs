//! Round-3 regression pins for PR #9292 (#9118):
//! - BLOCKER 1A: main-clean Arc entry + Helix transition finish job keeps 0 `Crossing`.
//! - BLOCKER 1B: main-clean two-island Helix entry + Ramp transition job keeps 0 `Crossing`.
//! - BLOCKER 2: main-clean avoid-item Helix job keeps `main`'s exact depth (<= 3.000 mm).
//!
//! Provenance: repro cases from PR #9292 round-3 safety-floor review; our own tests.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{
    ContourFinish, Lead, contour, contour_avoid, contour_finish_bands, contour_finish_each,
};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

use super::super::{EPS, deepest_in, item, params};
use super::pins::pocket_with_islands;
use super::{assert_clean_and_one_stepdown, check};

/// BLOCKER 1A: pocket X-20..20 Y-20..20, island X-6..2 Y-6..2, D8, Arc entry,
/// Helix transition r=6 (min 1), stepdown 4, bottom -8, finish 0.5 (2 passes),
/// stock to leave 0, climb, CCW, plunge height 1, Clearance links, perp lead 3.
#[test]
fn r3_blocker1a_arc_entry_helix_transition_finish_has_no_crossing() {
    let r = pocket_with_islands((-20.0, -20.0, 20.0, 20.0), &[(-6.0, -6.0, 2.0, 2.0)]);
    let mut p = params(Entry3D::Arc, Lead::Perpendicular { length: 3.0 }, Link::Clearance);
    p.tool_diameter = 8.0;
    p.climb = true;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Clearance;
    p.helix_radius = 6.0;
    p.links.approach.helix_min_radius = 1.0;
    p.links.approach.helix_cw = false;
    p.stepdown = 4.0;
    p.bottom_z = -8.0;
    p.stock_to_leave = 0.0;
    p.links.approach.plunge_height = 1.0;
    let finish = ContourFinish { allowance: 0.5, passes: 2, spring_passes: 0 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("r3 blocker 1A");
    assert_clean_and_one_stepdown(&t, &r, &p, "r3 blocker 1A");
}

/// BLOCKER 1B: two islands X-9..-2 Y-9..-2 and X3..10 Y3..10, D6.35, Helix entry,
/// Ramp transition r=2.54, stepdown 5.08, bottom -12.7, finish 0.3 (1 pass, 1 spring),
/// climb, CW, Retract level link, Clearance pass link, perpendicular lead 3.
#[test]
fn r3_blocker1b_two_islands_helix_entry_ramp_transition_has_no_crossing() {
    let r = pocket_with_islands(
        (-20.0, -20.0, 20.0, 20.0),
        &[(-9.0, -9.0, -2.0, -2.0), (3.0, 3.0, 10.0, 10.0)],
    );
    let mut p = params(Entry3D::Helix, Lead::Perpendicular { length: 3.0 }, Link::Retract);
    p.tool_diameter = 6.35;
    p.climb = true;
    p.links.transition = Some(Entry3D::Ramp);
    p.links.pass = Link::Clearance;
    p.helix_radius = 2.54;
    p.links.approach.helix_cw = true;
    p.stepdown = 5.08;
    p.bottom_z = -12.7;
    p.links.approach.plunge_height = 1.0;
    let finish = ContourFinish { allowance: 0.3, passes: 1, spring_passes: 1 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("r3 blocker 1B");
    assert!(t.is_chained() && t.all_finite(), "r3 blocker 1B: chained and finite");
    let warnings = check(&t, &r, &p);
    assert!(warnings.is_empty(), "r3 blocker 1B: expected no verify warnings, got: {warnings:#?}");
}

/// BLOCKER 2: pocket 40x40 about X0 Y0, island X2..12 Y2..12, item box X-6..-2
/// Y-14..-10 up to Z-5, D6, Helix entry, no transition, r=4 (min 0), stepdown 2,
/// bottom -8, finish 0.3 (1 pass, 1 spring), stock to leave 0.3, conventional,
/// CCW, plunge height 2, Retract level link, Clearance pass link, arc lead 2.
#[test]
fn r3_blocker2_avoid_item_helix_finish_deepest_cut_matches_main() {
    let r = pocket_with_islands((-20.0, -20.0, 20.0, 20.0), &[(2.0, 2.0, 12.0, 12.0)]);
    let mut p = params(Entry3D::Helix, Lead::Arc { radius: 2.0 }, Link::Retract);
    p.tool_diameter = 6.0;
    p.climb = false;
    p.links.transition = None;
    p.links.pass = Link::Clearance;
    p.helix_radius = 4.0;
    p.links.approach.helix_min_radius = 0.0;
    p.links.approach.helix_cw = false;
    p.stepdown = 2.0;
    p.bottom_z = -8.0;
    p.stock_to_leave = 0.3;
    p.links.approach.plunge_height = 2.0;
    let avoid = item(-6.0, -14.0, -5.0);
    let finish = ContourFinish { allowance: 0.3, passes: 1, spring_passes: 1 };
    let t = contour_finish_each(&p, &finish, None, |bp| contour_avoid(&r, bp, &avoid))
        .expect("r3 blocker 2");
    assert!(t.is_chained() && t.all_finite(), "r3 blocker 2: chained and finite");
    let [(feed, k), (rapid, j)] = deepest_in(&t, p.top_z, p.tool_diameter * 0.5, 0);
    assert!(rapid <= EPS, "r3 blocker 2: rapid move {j} in {rapid:.3} mm of stock");
    assert!(
        feed <= 3.0 + EPS,
        "r3 blocker 2: feed move {k} cuts {feed:.3} mm (expected <= 3.000 mm, identical to main)"
    );
}

/// SHOULD-FIX 3 / Seed 213526: pocket +-20, island X-8..0 Y-8..0, D6, Arc entry,
/// Helix transition r=3 (min 1), pitch 1.5, stepdown 4, bottom -8, finish 0.5
/// (2 passes), conventional, CCW, plunge height 0, Retract level link,
/// Clearance pass link, no lead: stays clean, no rapid in stock, <= 1 stepdown.
#[test]
fn seed_213526_pocket_island_arc_entry_helix_transition_stays_one_stepdown() {
    let r = pocket_with_islands((-20.0, -20.0, 20.0, 20.0), &[(-8.0, -8.0, 0.0, 0.0)]);
    let mut p = params(Entry3D::Arc, Lead::None, Link::Retract);
    p.tool_diameter = 6.0;
    p.climb = false;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Clearance;
    p.helix_radius = 3.0;
    p.links.approach.helix_min_radius = 1.0;
    p.links.helix_pitch = 1.5;
    p.links.approach.helix_cw = false;
    p.stepdown = 4.0;
    p.bottom_z = -8.0;
    p.links.approach.plunge_height = 0.0;
    let finish = ContourFinish { allowance: 0.5, passes: 2, spring_passes: 0 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("seed 213526");
    assert_clean_and_one_stepdown(&t, &r, &p, "seed 213526");
}

fn box_tris(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1])
    };
    let quad = |a, b, c, d| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat()
}

fn avoid_boxes(boxes: &[([f64; 3], [f64; 3])]) -> AvoidSpec {
    let cutter = Cutter::flat(&ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 40.0,
        shank_radius: 3.0,
        shank_len: 30.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    });
    AvoidSpec {
        items: boxes
            .iter()
            .enumerate()
            .map(|(i, &(lo, hi))| AvoidItem { label: format!("box{i}"), tris: box_tris(lo, hi), edges: vec![] })
            .collect(),
        cutter,
        clearance: 0.5,
    }
}

/// Pin `contour_avoid_emit`'s `ring_spans` tracking across all three ring paths:
/// 1) unclipped ring (`Clip::Unclipped`),
/// 2) clipped ring (`Clip::Pieces`),
/// 3) `rotate_clear_start -> None` open-piece fallback.
#[test]
fn contour_avoid_helix_crossing_tracks_ring_spans_across_all_three_paths() {
    let r = pocket_with_islands((-20.0, -20.0, 20.0, 20.0), &[(2.0, 2.0, 12.0, 12.0)]);
    let mut p = params(Entry3D::Helix, Lead::Perpendicular { length: 3.0 }, Link::Retract);
    p.tool_diameter = 6.0;
    p.climb = true;
    p.links.transition = Some(Entry3D::Helix);
    p.helix_radius = 6.0;
    p.links.approach.helix_cw = true;
    p.stepdown = 4.0;
    p.bottom_z = -4.0;

    // 1. Unclipped ring path: both rings unclipped, Ring 0 + Ring 1 cross in `dive_room` on main.
    let avoid_far = item(30.0, 30.0, -1.0);
    let t1 = contour_avoid(&r, &p, &avoid_far).expect("avoid far");
    assert!(check(&t1, &r, &p).is_empty(), "avoid unclipped must have 0 warnings");

    // 2. Clipped `Clip::Pieces` path: item clips Ring 0's left wall while Ring 1 remains unclipped.
    let avoid_clip = avoid_boxes(&[([-22.0, -5.0, -30.0], [-14.0, 5.0, 5.0])]);
    let t2 = contour_avoid(&r, &p, &avoid_clip).expect("avoid clip pieces");
    assert!(check(&t2, &r, &p).is_empty(), "avoid clipped pieces must have 0 warnings");

    // 3. `rotate_clear_start -> None` path: hovering frame at Z-2..5 covers Ring 0's perimeter in `ko_entry`
    //    while leaving `ko_cut` at Z-4 empty and leaving the interior open for Ring 1.
    let mut p_none = p;
    p_none.lead = Lead::None;
    let hover = avoid_boxes(&[
        ([-22.0, -22.0, -2.0], [-15.0, 22.0, 5.0]),
        ([15.0, -22.0, -2.0], [22.0, 22.0, 5.0]),
        ([-22.0, -22.0, -2.0], [22.0, -15.0, 5.0]),
        ([-22.0, 15.0, -2.0], [22.0, 22.0, 5.0]),
    ]);
    let t3 = contour_avoid(&r, &p_none, &hover).expect("avoid hover rotate_clear_start none");
    assert!(check(&t3, &r, &p_none).is_empty(), "avoid rotate_clear_start=None must have 0 warnings");
    let _ = (contour as fn(&_, &_) -> _, Point2::new(0.0, 0.0), MoveKind::Feed, Toolpath::new(Vec::new()));
}
