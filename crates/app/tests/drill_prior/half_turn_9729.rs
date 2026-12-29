//! #9729: a 5-Axis Contour with lead 0 and lag 0 round a plain box, from a start
//! pick on one wall to an exit pick on the opposite wall. The tool lies on each
//! wall, so a rapid turns from B 90 to B -90, or from A -90 to A 90 between two Y
//! walls: exactly a half turn, which a machine can make over the tip or under it.
//! Under the tip the holder goes into the block. Verify must name the turn. A high
//! Clearance leaves it clear each way. The post is not read: the limits of the
//! machine hold it at each Clearance.
//!
//! Provenance: the jobs of the review and the pre-check of #9766, our own synthetic
//! fixture (a 30 x 20 x 20 box in a 32 x 22 x 20 block, and the same turned by 90
//! degrees); no vendor material.
//!
//! Gate map (#9729): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack_lean, midpose).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, TWO_WAY_TURN, plunge_named};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;

/// The two walls that the picks are on.
#[derive(Clone, Copy, Debug)]
enum Walls {
    X,
    Y,
}

/// One step of a 32-bit number at 15 mm: the noise of a wall in an STL file.
const STL_STEP: f64 = 9.5367431640625e-7;

/// The rapids that turn from one of the `walls` to the other, and those of them
/// that verify names for the holder. The part is `wider` at its bottom on each side.
fn run(walls: Walls, clearance: f64, wider: f64) -> (Vec<usize>, Vec<usize>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    // The long side is across the two walls.
    let turned = |along: f64, across: f64| match walls {
        Walls::X => (along, across),
        Walls::Y => (across, along),
    };
    let (dx, dy) = turned(32.0, 22.0);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: 20.0 }, Default::default()).expect("stock"));
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    let ball = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 10.0, holder_len: 25.0, ..ball };
    h.execute(&world, AddTool::new(&world, "Ball", ball).expect("tool"));
    let (px, py) = turned(15.0, 10.0);
    let mut part = cube(Point3::new(-px, -py, 0.0), Point3::new(px, py, 20.0));
    for p in std::sync::Arc::make_mut(&mut part.facets).iter_mut().flat_map(|t| [&mut t.a, &mut t.b, &mut t.c]).filter(|p| p.z == 0.0) {
        (p.x, p.y) = (p.x + wider * p.x.signum(), p.y + wider * p.y.signum());
    }
    h.execute(&world, ImportModel::from_mesh("part", part));
    let at = |along: f64| {
        let (x, y) = turned(along, 0.0);
        vec![PathPick::xy(Point2::new(x, y))]
    };
    let params = OpParams::Contour5D {
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(15.0),
        bottom_z: Height::fixed(5.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        shank_avoid: false,
        picks: PathPicks { start: at(18.0), exit: at(-18.0), tabs: Vec::new() },
    };
    h.execute(&world, CreateOperation::new(&world, "Walls", "Ball", SrcRef::Entity("part".into()), params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Walls").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Walls").expect("op")).expect("path");
    let moves = &tp.path.moves;
    let side = match walls {
        Walls::X => 0,
        Walls::Y => 1,
    };
    let over = |k: &usize| {
        let (Some(a), Some(b)) = (moves[k - 1].axis, moves[*k].axis) else { return false };
        moves[*k].kind == MoveKind::Rapid && a[2].abs() < 1e-7 && b[2].abs() < 1e-7 && a[side] * b[side] < -0.999
    };
    let turns: Vec<usize> = (1..moves.len()).filter(over).collect();
    let named = |k: &usize| tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { at, part: false, .. } if at == k));
    let hits: Vec<usize> = turns.iter().copied().filter(named).collect();
    // The text names the turn and the way out, on these findings alone.
    let op = model::operation_of(&world, &model::find_by_name(&world, "Walls").expect("op")).expect("operation");
    for w in &tp.warnings {
        let on_a_turn = matches!(w, Warning::ShankHit { at, part: false, .. } if turns.contains(at));
        assert_eq!(plunge_named(w, &op, &tp.path).contains(TWO_WAY_TURN), on_a_turn, "{w:?}");
    }
    (turns, hits)
}

#[test]
fn a_half_turn_from_wall_to_wall_with_the_holder_in_the_block_is_named() {
    for walls in [Walls::X, Walls::Y] {
        for clearance in [30.0, 40.0, 50.0] {
            let (turns, hits) = run(walls, clearance, 0.0);
            assert_eq!(turns.len(), 10, "{walls:?} at {clearance}: the rapids from wall to wall");
            assert_eq!(hits, turns, "{walls:?} at {clearance}: each turn is named");
        }
    }
}

/// The walls of an STL lean by the rounding of its numbers, and the program has the
/// same B 90. to B -90.
#[test]
fn a_half_turn_between_the_walls_of_an_stl_is_named() {
    for walls in [Walls::X, Walls::Y] {
        let (turns, hits) = run(walls, 40.0, STL_STEP);
        assert_eq!(turns.len(), 10, "{walls:?}: the rapids from wall to wall");
        assert_eq!(hits, turns, "{walls:?}: each turn is named");
    }
}

#[test]
fn a_half_turn_from_wall_to_wall_in_clear_air_is_not_named() {
    for (walls, wider) in [(Walls::X, 0.0), (Walls::Y, 0.0), (Walls::X, STL_STEP), (Walls::Y, STL_STEP)] {
        let (turns, hits) = run(walls, 100.0, wider);
        assert_eq!(turns.len(), 10, "{walls:?}: the rapids from wall to wall");
        assert_eq!(hits, Vec::<usize>::new(), "{walls:?}: clear each way");
    }
}
