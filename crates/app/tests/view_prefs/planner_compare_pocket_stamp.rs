//! #8181 for the 2D Pocket (#7786): its path of one planner is Stale under
//! the other, and a pocket that V2 refuses by a setting keeps its v1 path.
//! Provenance: our own tests of the operation stamp.

use super::*;

/// #8181 for the 2D Pocket: a path of one planner is Stale under the other,
/// so no change of the choice leaves a path of the other planner current.
#[test]
fn a_pocket_of_one_planner_reads_stale_under_the_other() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let status = |w: &World| operation::status_of(w, &model::find_by_name(w, OP).expect("op"));
    for start_v2 in [false, true] {
        let (world, mut h) = job(0.0, TOP, |_| {});
        if start_v2 {
            v2(&world, &mut h).expect("the V2 path");
        } else {
            v1(&world, &mut h);
        }
        assert_eq!(status(&world), operation::OpStatus::Ok, "v2 = {start_v2}");
        set_planner_choice(&world, !start_v2);
        assert_eq!(status(&world), operation::OpStatus::Stale, "a path of the other planner is not current (v2 = {start_v2})");
    }
}

/// #7786: V2 refuses a pocket that leaves stock, and the V2 Contour needs
/// one ahead of it: its v1 path stays current under V2, or no job with a V2
/// Contour could be simulated.
#[test]
fn a_v1_roughing_with_stock_to_leave_stays_current_under_v2() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |p| {
        if let OpParams::Pocket { stock_to_leave, .. } = p {
            *stock_to_leave = 0.2;
        }
    });
    v1(&world, &mut h);
    set_planner_choice(&world, true);
    let e = model::find_by_name(&world, OP).expect("op");
    assert_eq!(operation::status_of(&world, &e), operation::OpStatus::Ok);
}
