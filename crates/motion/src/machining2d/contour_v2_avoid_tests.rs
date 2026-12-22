//! #7780: 'Do not touch' laws on the V2 2D Contour: distant items clear,
//! blocking items are refused by name, keep-down links across a protected item
//! lift to the retract plane, and rapid links across a tall protected item
//! elevate above its clearance height. Provenance: our own tests over plane
//! geometry of round pockets.

use super::tests::{R_TOOL, R_WALL, between_levels, circle, params, roughing, two_levels, walls};
use super::*;
use crate::geo2d::Loop;
use crate::links::Link;

fn avoid_post(label: &str, x: f64, y: f64, z_lo: f64, z_hi: f64, clearance: f64) -> camcraft_sim::verify::AvoidSpec {
    use camcraft_sim::verify::{AvoidItem, AvoidSpec, Cutter};
    AvoidSpec {
        items: vec![AvoidItem { label: label.into(), tris: Vec::new(), edges: vec![([x, y, z_lo], [x, y, z_hi])] }],
        cutter: Cutter {
            radius: R_TOOL,
            corner_r: 0.0,
            tip_angle: 0.0,
            flute_len: 30.0,
            shank_radius: R_TOOL,
            shank_len: 20.0,
            holder_radius: R_TOOL,
            holder_len: 0.0,
            body: None,
            neck: None,
            undercut: None,
            pilot: None,
        },
        clearance,
    }
}

/// #7780: 'Do not touch' on V2 2D Contour: a distant protected item plans
/// cleanly, and a protected item that the lap cannot clear is refused by name.
#[test]
fn do_not_touch_clears_distant_item_and_refuses_blocking_item_by_name() {
    let rough = [roughing(0.2, -5.0)];
    let far = avoid_post("clamp#1", 40.0, 0.0, -5.0, 15.0, 1.0);
    let clear = contour_v2_avoid(&params(), &walls(), &rough, Some(&far)).expect("distant item clears");
    assert!(far.hits_named(&clear, camcraft_sim::verify::AVOID_VERIFY_TOL).expect("verify").is_empty());

    let blocking = avoid_post("pin#2", R_WALL, 0.0, -5.0, 0.0, 1.0);
    let Err(err) = contour_v2_avoid(&params(), &walls(), &rough, Some(&blocking)) else {
        panic!("a lap that violates 'Do not touch' must be refused");
    };
    let text = err.to_string();
    assert!(text.contains("pin#2") && text.contains("Do not touch"), "{text}");
}

/// #7780: a keep-down link whose direct chord crosses a protected pin must
/// subtract the keep-out region and lift to the retract plane by name.
#[test]
fn keep_down_link_across_protected_pin_lifts_to_retract_plane() {
    let r_big = 30.0;
    let big_walls = Region::new(vec![Loop::new(circle(r_big)).expect("loop")]).expect("region");
    let big_moves: Vec<Move> = [2.5, 7.0, 12.0, 17.0, 22.0, r_big - R_TOOL - 0.2]
        .iter()
        .flat_map(|&r| {
            let mut pts = circle(r);
            pts.push(pts[0]);
            let at = |p: &Point2| Point3::new(p.x, p.y, -5.0);
            let mut b = PathBuilder::new(at(&pts[0]));
            for p in &pts[1..] {
                b.push(MoveKind::Feed, at(p), Some(500.0));
            }
            b.finish().moves
        })
        .collect();
    let rough = [WallPass { moves: big_moves, leave: 0.2 }];
    let cp = ContourParams { lead: Lead::Arc { radius: 12.0 }, ..two_levels(Link::KeepDown, 0.0) };
    // Without avoid, the level link stays down along a straight feed chord.
    let plain = contour_v2(&cp, &big_walls, &rough).expect("plain keep-down");
    let dive = plain.moves.iter().position(|m| m.kind == MoveKind::Plunge && (m.from.z + 2.5).abs() < 1e-9).expect("plunge");
    let chord = plain.moves[dive - 1];
    assert_eq!(chord.kind, MoveKind::Feed, "plain link stays down: {chord:?}");
    let mid_x = 0.5 * (chord.from.x + chord.to.x);
    let mid_y = 0.5 * (chord.from.y + chord.to.y);

    // Place a short protected pin directly on the midpoint of that chord, well
    // below retract_z=2.0 and clear of the lap and both lead arcs.
    let pin = avoid_post("pin#keepdown", mid_x, mid_y, -5.0, -1.0, 0.5);
    let lifted = contour_v2_avoid(&cp, &big_walls, &rough, Some(&pin)).expect("keep-down lifts over pin");
    assert!(pin.hits_named(&lifted, camcraft_sim::verify::AVOID_VERIFY_TOL).expect("verify").is_empty());
    let hop = between_levels(&lifted);
    assert!(hop.iter().any(|m| m.kind == MoveKind::Rapid && (m.to.z - cp.retract_z).abs() < 1e-9), "lifted to retract: {hop:?}");
    assert!(
        lifted.notes.iter().any(|n| n.contains("lifts to the retract plane") && n.contains(crate::links::NOT_PROVED)),
        "{:?}",
        lifted.notes
    );
}

/// #7780: a rapid link crossing above a tall protected pin must be elevated
/// above the pin's top Z plus clearance so full-tool verification passes.
#[test]
fn rapid_link_over_tall_protected_pin_elevates_above_clearance() {
    let shift = |m: &Move, dx: f64| Move { from: Point3::new(m.from.x + dx, m.from.y, m.from.z), to: Point3::new(m.to.x + dx, m.to.y, m.to.z), ..*m };
    let two = Region::new(
        [-30.0, 30.0]
            .iter()
            .map(|&dx| Loop::new(circle(R_WALL).into_iter().map(|p| Point2::new(p.x + dx, p.y)).collect()).expect("loop"))
            .collect(),
    )
    .expect("two walls");
    let rough = roughing(0.2, -5.0);
    let moves = [-30.0, 30.0].iter().flat_map(|&dx| rough.moves.iter().map(move |m| shift(m, dx))).collect();
    let cp = ContourParams { links: Links { pass: Link::Retract, ..Links::PLANAR }, ..params() };

    // A tall pin at (0, 0) up to Z=8.0 stands well above retract_z=2.0 right
    // on the horizontal rapid link between the two pockets.
    let tall_pin = avoid_post("clamp#tall", 0.0, 0.0, -5.0, 8.0, 1.0);
    let path = contour_v2_avoid(&cp, &two, &[WallPass { moves, leave: 0.2 }], Some(&tall_pin)).expect("rapid elevates over tall pin");
    assert!(tall_pin.hits_named(&path, camcraft_sim::verify::AVOID_VERIFY_TOL).expect("verify").is_empty());
    let crossing: Vec<_> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.from.x * m.to.x) < 0.0)
        .collect();
    assert!(!crossing.is_empty(), "expected horizontal rapid crossing between pockets");
    assert!(crossing.iter().all(|m| m.from.z >= 9.0 && m.to.z >= 9.0), "rapid must clear tall pin + 1 mm: {crossing:?}");
}
