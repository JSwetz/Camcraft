//! Provenance: original straight, circular and re-entry cases for #6481.
//! Gate map (#6481): covers sim::verify::air_only.

use super::*;
use crate::cl::MoveKind;

fn test_moves(moves: Vec<Move>) -> Result<(), (Point3, String)> {
    let path = Toolpath {
        moves,
        cycles: vec![],
        notes: vec![],
        comps: vec![],
        threads: vec![],
        probes: vec![],
        breaks: vec![],
        plasma: None,
        skipped: 0,
        lost: vec![],
    };
    let stock = (
        Point3::new(-10.0, -10.0, 0.0),
        Point3::new(10.0, 10.0, 10.0),
    );
    check(&path, 2.0, Some(stock), Some(0.0), None, true)
}

fn descent(kind: MoveKind, x0: f64, x1: f64) -> Move {
    Move::new(
        kind,
        Point3::new(x0, 0.0, 15.0),
        Point3::new(x1, 0.0, 6.0),
        Some(150.0),
    )
}

#[test]
fn a_clear_centre_or_a_clear_core_cannot_excuse_the_rim_or_margin() {
    for kind in [MoveKind::Rapid, MoveKind::Plunge, MoveKind::Feed] {
        for x in [11.5, 12.0, 12.05, 12.1] {
            let d = descent(kind, x, x);
            let (at, why) = test_moves(vec![d]).unwrap_err();
            assert_eq!(at, d.to);
            assert!(why.contains("plunge"), "{why}");
        }
        test_moves(vec![descent(kind, 12.2, 12.2)]).unwrap();
    }
}

#[test]
fn a_ramp_or_helix_with_clear_ends_can_sweep_stock() {
    let ramp = descent(MoveKind::Feed, -14.0, 14.0);
    let helix = descent(MoveKind::Feed, 14.0, 14.0).with_arc(Point2::new(11.0, 0.0), true);
    for (m, kind) in [(ramp, "ramp"), (helix, "helix")] {
        let (_, why) = test_moves(vec![m]).unwrap_err();
        assert!(why.contains(kind), "{why}");
    }
}

#[test]
fn later_descents_need_their_own_proof() {
    let plunge = descent(MoveKind::Plunge, -13.0, -13.0);
    let cut = Move::new(
        MoveKind::Feed,
        plunge.to,
        Point3::new(0.0, 0.0, 6.0),
        Some(300.0),
    );
    let dive = descent(MoveKind::Plunge, 0.0, 0.0);
    let up = Move::new(MoveKind::Rapid, cut.to, dive.from, None);
    let (_, why) = test_moves(vec![plunge, cut, up, dive]).unwrap_err();
    assert!(why.contains("move 4"), "{why}");
}
