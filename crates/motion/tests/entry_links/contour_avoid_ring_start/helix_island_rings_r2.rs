//! Round-2 regression pins for PR #9292 (#9118):
//! - BLOCKER 1A/1B: lower level must not move to an unopened helix site.
//! - BLOCKER 2A/2B: main-clean multi-ring jobs must stay free of `Crossing`.
//! - BLOCKER 3: avoid-item helix job must not plunge deeper than `main`.
//! - SHOULD-FIX 4: lattice-rounded orbit reuse must not emit a false
//!   "fits only under its radius" note when flown at the requested radius.
//!
//! Provenance: repro cases from PR #9292 round-2 safety-floor review; our own tests.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourFinish, Lead, contour, contour_avoid, contour_finish_bands};

use super::super::{EPS, deepest_in, item, params};
use super::pins::{deepest_plunge_in, pocket_with_islands, rect_loop};
use super::{assert_clean_and_one_stepdown, check};

fn two_pockets() -> Region {
    Region::new(vec![
        rect_loop(-24.0, -12.0, -2.0, 12.0, true),
        rect_loop(2.0, -12.0, 24.0, 12.0, true),
    ])
    .expect("two pockets")
}

/// BLOCKER 1A: lower level moving to an unopened helix site cut 3.86 mm (> 2.54 mm stepdown).
#[test]
fn r2_blocker1a_lower_level_stays_within_stepdown() {
    let r = pocket_with_islands((-20.0, -14.0, 14.0, 14.0), &[(-6.0, -3.0, 2.0, 5.0)]);
    let mut p = params(Entry3D::Plunge, Lead::Arc { radius: 2.0 }, Link::Retract);
    p.tool_diameter = 3.175;
    p.climb = false;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Clearance;
    p.helix_radius = 3.81;
    p.links.approach.helix_min_radius = 1.0;
    p.links.helix_pitch = 1.5;
    p.links.approach.helix_cw = false;
    p.stepdown = 2.54;
    p.bottom_z = -12.7;
    p.stock_to_leave = 0.3;
    p.links.approach.plunge_height = 2.0;
    let t = contour(&r, &p).expect("r2 blocker 1A");
    assert_clean_and_one_stepdown(&t, &r, &p, "r2 blocker 1A");
}

/// BLOCKER 1B: lower level moving to an unopened helix site rapid-plunged to Z-7 into stock.
#[test]
fn r2_blocker1b_lower_level_has_no_rapid_into_stock() {
    let r = two_pockets();
    let mut p = params(Entry3D::Helix, Lead::Perpendicular { length: 3.0 }, Link::Clearance);
    p.tool_diameter = 6.0;
    p.climb = true;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Retract;
    p.helix_radius = 9.0;
    p.links.approach.helix_min_radius = 1.0;
    p.links.helix_pitch = 1.5;
    p.links.approach.helix_cw = true;
    p.stepdown = 3.0;
    p.bottom_z = -11.0;
    p.stock_to_leave = 0.3;
    p.links.approach.plunge_height = 2.0;
    let avoid = item(-14.0, -2.0, -1.0);
    let t = contour_avoid(&r, &p, &avoid).expect("r2 blocker 1B");
    assert!(t.is_chained() && t.all_finite(), "r2 blocker 1B: chained and finite");
    let warnings = check(&t, &r, &p);
    assert!(
        !warnings.iter().any(|w| matches!(w, camcraft_motion::verify::Warning::RapidInStock { .. })),
        "r2 blocker 1B: rapid in stock warning: {warnings:#?}"
    );
    let [_, (rapid, j)] = deepest_in(&t, p.top_z, p.tool_diameter * 0.5, 0);
    assert!(rapid <= EPS, "r2 blocker 1B: rapid move {j} in {rapid:.3} mm of stock");
}

/// BLOCKER 2A: main-clean 48x48 pocket with 20x20 island, Ramp + Helix transition, finish 0.5 (2 passes).
#[test]
fn r2_blocker2a_main_clean_finish_job_stays_free_of_crossing() {
    let r = pocket_with_islands((-24.0, -24.0, 24.0, 24.0), &[(-10.0, -10.0, 10.0, 10.0)]);
    let mut p = params(Entry3D::Ramp, Lead::None, Link::Retract);
    p.tool_diameter = 8.0;
    p.climb = true;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Retract;
    p.helix_radius = 6.0;
    p.links.approach.helix_min_radius = 1.0;
    p.links.approach.helix_cw = true;
    p.stepdown = 2.0;
    p.bottom_z = -8.0;
    p.links.approach.plunge_height = 1.0;
    let finish = ContourFinish { allowance: 0.5, passes: 2, spring_passes: 0 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("r2 blocker 2A");
    assert_clean_and_one_stepdown(&t, &r, &p, "r2 blocker 2A");
}

/// BLOCKER 2B: main-clean 48x48 pocket with 20x20 island, Helix entry + transition r=3, plunge height 0.
#[test]
fn r2_blocker2b_main_clean_zero_plunge_height_stays_free_of_crossing() {
    let r = pocket_with_islands((-24.0, -24.0, 24.0, 24.0), &[(-10.0, -10.0, 10.0, 10.0)]);
    let mut p = params(Entry3D::Helix, Lead::None, Link::Retract);
    p.tool_diameter = 8.0;
    p.climb = true;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Retract;
    p.helix_radius = 3.0;
    p.links.approach.helix_min_radius = 1.0;
    p.links.approach.helix_cw = true;
    p.stepdown = 4.0;
    p.bottom_z = -11.0;
    p.links.approach.plunge_height = 0.0;
    let finish = ContourFinish { allowance: 0.5, passes: 2, spring_passes: 0 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("r2 blocker 2B finish");
    let warnings = check(&t, &r, &p);
    assert!(warnings.is_empty(), "r2 blocker 2B finish: unexpected warnings: {warnings:#?}");
    let t2 = contour(&r, &p).expect("r2 blocker 2B single");
    let warnings2 = check(&t2, &r, &p);
    assert!(warnings2.is_empty(), "r2 blocker 2B single: unexpected warnings: {warnings2:#?}");
}

/// BLOCKER 3: avoid-item helix job must not plunge deeper than main (4.425 mm).
#[test]
fn r2_blocker3_avoid_item_plunge_not_deeper_than_main() {
    let r = pocket_with_islands((-20.0, -14.0, 14.0, 14.0), &[(-6.0, -3.0, 2.0, 5.0)]);
    let mut p = params(Entry3D::Helix, Lead::Perpendicular { length: 3.0 }, Link::Retract);
    p.tool_diameter = 6.0;
    p.climb = false;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Retract;
    p.helix_radius = 1.5;
    p.links.approach.helix_min_radius = 1.0;
    p.links.approach.helix_cw = false;
    p.stepdown = 2.0;
    p.bottom_z = -8.0;
    p.links.approach.plunge_height = 1.0;
    let avoid = item(-6.0, -14.0, -5.0);
    let t = contour_avoid(&r, &p, &avoid).expect("r2 blocker 3");
    assert!(t.is_chained() && t.all_finite(), "r2 blocker 3: chained and finite");
    let (plunge_depth, pk) = deepest_plunge_in(&t, p.top_z, p.tool_diameter * 0.5);
    assert!(
        plunge_depth <= 4.45,
        "r2 blocker 3: plunge move {pk} cut {plunge_depth:.3} mm (main is <= 4.425 mm)"
    );
}

/// SHOULD-FIX 4: lattice-rounded reused orbit must not emit false "fits only under its radius" note.
#[test]
fn r2_should_fix4_no_false_under_radius_note() {
    let r = two_pockets();
    let mut p = params(Entry3D::Plunge, Lead::None, Link::Retract);
    p.tool_diameter = 6.0;
    p.climb = false;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::KeepDown;
    p.helix_radius = 6.0;
    p.links.helix_pitch = 3.0;
    p.links.approach.helix_cw = false;
    p.stepdown = 4.0;
    p.bottom_z = -11.0;
    p.links.approach.plunge_height = 2.0;
    let t = contour(&r, &p).expect("r2 should-fix 4");
    assert!(
        !t.notes.iter().any(|n| n.contains("fits only under its radius")),
        "r2 should-fix 4: false under-radius note emitted: {:#?}",
        t.notes
    );
    let _ = Point2::new(0.0, 0.0);
}
