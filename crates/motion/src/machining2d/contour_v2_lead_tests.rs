//! #8182: the leads of the V2 2D Contour, each proved by the finish stage:
//! the Perpendicular lead (a line square to the wall), the Tangential lead
//! (a half circle), the Arc lead, the Linear lead (a line along the wall)
//! and no lead. A lead that starts in the leave, or leaves cleared
//! material, is refused by name. Provenance: our own design record
//! `docs/decisions/8182-v2-contour-leads.md`; lead shapes as in machine-tool
//! handbooks (Smid, CNC Programming Handbook, 2003, ch. 26 and 28).

use super::tests::{R_TOOL, R_WALL, cut_points, params, refusal, roughing, square_roughing, square_walls, walls};
use super::*;

/// The plunge of the first lap, and the end of the first move after it.
fn entry(path: &Toolpath) -> (Point3, Point3) {
    let k = path.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("a plunge");
    (path.moves[k].to, path.moves[k + 1].to)
}

fn xy(p: Point3) -> f64 {
    p.x.hypot(p.y)
}

#[test]
fn the_perpendicular_tangential_and_arc_leads_plan_on_a_roughed_round_wall_without_a_gouge() {
    let lap = R_WALL - R_TOOL;
    for (lead, plunge_at) in [
        (Lead::Perpendicular { length: 3.0 }, lap - 3.0),
        (Lead::Tangential { radius: 3.0 }, lap - 6.0),
        (Lead::Arc { radius: 3.0 }, f64::NAN),
    ] {
        let cp = ContourParams { lead, ..params() };
        let path = contour_v2(&cp, &walls(), &[roughing(0.2, -5.0)]).unwrap_or_else(|e| panic!("{lead:?}: {e}"));
        let far = cut_points(&path, -5.0).iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
        assert!(far <= lap + 0.005, "{lead:?}: no gouge, the tool centre reaches {far}");
        let (plunge, next) = entry(&path);
        if plunge_at.is_finite() {
            assert!((xy(plunge) - plunge_at).abs() < 0.01, "{lead:?}: the lead starts at {}", xy(plunge));
        }
        if let Lead::Perpendicular { length } = lead {
            assert!(((next.x - plunge.x).hypot(next.y - plunge.y) - length).abs() < 1e-6, "{lead:?}: one line of the length");
            assert!((xy(next) - lap).abs() < 0.01, "{lead:?}: the line ends on the lap");
        }
    }
}

#[test]
fn a_lead_that_starts_in_the_leave_or_leaves_cleared_material_is_refused_by_name() {
    let none = ContourParams { lead: Lead::None, ..params() };
    let text = refusal(&none, &[roughing(0.2, -5.0)]);
    assert!(text.contains("cannot enter by no lead") && text.contains("DEBUGGING V2 PATHS"), "{text}");
    // A straight lead of length 0 is no lead.
    let zero = ContourParams { lead: Lead::Perpendicular { length: 0.0 }, ..params() };
    assert!(refusal(&zero, &[roughing(0.2, -5.0)]).contains("cannot enter by no lead"));
    // Along a round wall the line leaves the lap area.
    let along = ContourParams { lead: Lead::Linear { length: 3.0 }, ..params() };
    assert!(refusal(&along, &[roughing(0.2, -5.0)]).contains("no straight lead of the length asked"));
    // Along a straight wall it stays on the lap line, in the leave.
    let path = contour_v2(&along, &square_walls(), &[square_roughing(0.2, -5.0)]);
    let text = path.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(text.contains("cannot enter by the Linear lead"), "{text}");
}

#[test]
fn no_lead_and_the_linear_lead_plan_where_the_clearing_left_no_leave() {
    let lap = R_WALL - R_TOOL;
    // No lead: the plunge is on the lap, which the clearing already cut.
    let none = ContourParams { lead: Lead::None, ..params() };
    let path = contour_v2(&none, &walls(), &[roughing(0.0, -5.0)]).expect("no lead on a wall cut to size");
    let (plunge, _) = entry(&path);
    assert!((xy(plunge) - lap).abs() < 0.01, "the plunge is on the lap: {}", xy(plunge));
    let far = cut_points(&path, -5.0).iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
    assert!(far <= lap + 0.005, "no gouge: {far}");
    // The Linear lead on a square wall: one line of its length along the edge.
    let along = ContourParams { lead: Lead::Linear { length: 3.0 }, ..params() };
    let path = contour_v2(&along, &square_walls(), &[square_roughing(0.0, -5.0)]).expect("a line along a wall cut to size");
    let (plunge, next) = entry(&path);
    assert!(((next.x - plunge.x).hypot(next.y - plunge.y) - 3.0).abs() < 1e-6, "one line of the length: {plunge:?} {next:?}");
    assert!((plunge.x.abs().max(plunge.y.abs()) - lap).abs() < 0.01 && (next.x.abs().max(next.y.abs()) - lap).abs() < 0.01, "along the lap: {plunge:?} {next:?}");
    let far = cut_points(&path, -5.0).iter().map(|p| p.x.abs().max(p.y.abs())).fold(0.0_f64, f64::max);
    assert!(far <= lap + 0.005, "no gouge: {far}");
}
