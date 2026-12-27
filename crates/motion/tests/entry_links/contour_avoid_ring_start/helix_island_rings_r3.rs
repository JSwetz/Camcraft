//! Round-3 regression pins for PR #9292 (#9118):
//! - BLOCKER 1A: main-clean Arc entry + Helix transition finish job keeps 0 `Crossing`.
//! - BLOCKER 1B: main-clean two-island Helix entry + Ramp transition job keeps 0 `Crossing`.
//! - BLOCKER 2: main-clean avoid-item Helix job keeps `main`'s exact depth (<= 3.000 mm).
//!
//! Provenance: repro cases from PR #9292 round-3 safety-floor review; our own tests.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{
    ContourFinish, Lead, contour_avoid, contour_finish_bands, contour_finish_each,
};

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
