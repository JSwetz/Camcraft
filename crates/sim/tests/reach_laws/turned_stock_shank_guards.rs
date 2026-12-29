//! #9463 Round 2: B180 wrap fail-closed pinning tests and mutation-killing
//! guards for `lean_stock_top` and `kerf_stock_top`.
//!
//! Provenance: analytic box fixtures reproducing the B180 wrap findings and
//! mutation table from PR #9673 review; no vendor material consulted.
//!
//! Gate map (#9463): covers camcraft_sim::verify (kerf_stock_top,
//! lean_stock_top).

use camcraft_sim::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath, angles_to_axis};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{LeanTurnPath, Mode, ToolGeom, VerifyContext, Warning, acquit_kerf_by_stock_top, verify};

fn box_solid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |ix: bool, iy: bool, iz: bool| {
        Point3::new(
            if ix { hi[0] } else { lo[0] },
            if iy { hi[1] } else { lo[1] },
            if iz { hi[2] } else { lo[2] },
        )
    };
    let q = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    [
        q(p(false, false, false), p(false, true, false), p(true, true, false), p(true, false, false)),
        q(p(false, false, true), p(true, false, true), p(true, true, true), p(false, true, true)),
        q(p(false, false, false), p(true, false, false), p(true, false, true), p(false, false, true)),
        q(p(false, true, false), p(false, true, true), p(true, true, true), p(true, true, false)),
        q(p(false, false, false), p(false, false, true), p(false, true, true), p(false, true, false)),
        q(p(true, false, false), p(true, true, false), p(true, true, true), p(true, false, true)),
    ]
    .concat()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let l = Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("rect: {e:?}"),
    }
}

fn ball_10() -> ToolGeom {
    ToolGeom {
        radius: 5.0,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: 5.0,
        shank_len: 45.0,
        holder_radius: 16.0,
        holder_len: 40.0,
    }
}

fn mv(kind: MoveKind, from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    Move {
        rotary: None,
        kind,
        from,
        to,
        feed: if kind == MoveKind::Rapid { None } else { Some(500.0) },
        arc: None,
        axis,
    }
}

fn stock_shank_hits(w: &[Warning]) -> Vec<usize> {
    w.iter()
        .filter_map(|w| match *w {
            Warning::ShankHit { at, part: false, .. } => Some(at),
            _ => None,
        })
        .collect()
}

fn make_cx<'a>(region: &'a Region, stock: &'a Region, tool: &'a ToolGeom) -> VerifyContext<'a> {
    VerifyContext {
        region,
        stock: Some(stock),
        tool,
        mode: Mode::Envelope,
        stock_top_z: 50.0,
        clearance_z: 80.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        lean_turn_path: LeanTurnPath::AbTableLetters,
        ..Default::default()
    }
}

fn ab_axis(a_deg: f64, b_deg: f64) -> [f64; 3] {
    angles_to_axis([a_deg, b_deg, 0.0]).expect("ab axis")
}

/// PR #9673 Round 2 BLOCKER repro 1: stepped slab with boss; move 0 at (0,0,0)
/// A0 B100, move 1 feeds to (2,0,0) A0 B-100. An endless-B post writes B100 ->
/// B260 through B180 (tool pointing down into the slab). Canonical B differs by
/// 200 deg (> 180 deg) and MUST fail closed so move 1 keeps its `ShankHit`.
#[test]
fn blocker_9673_b100_to_b_neg100_wrap_stays_convicted() {
    let slab = box_solid([-150.0, -50.0, -100.0], [150.0, 50.0, -40.0]);
    let boss = box_solid([130.0, -50.0, -40.0], [150.0, 50.0, 50.0]);
    let stock_xy = rect(-150.0, -50.0, 150.0, 50.0);
    let region = rect(-200.0, -100.0, 200.0, 100.0);
    let tool = ball_10();
    let cx = make_cx(&region, &stock_xy, &tool);
    let a0 = ab_axis(0.0, 100.0);
    let a1 = ab_axis(0.0, -100.0);

    // Control: each end pose held alone is clear of the slab and boss.
    for (label, ax) in [("B100", a0), ("B-100", a1)] {
        let still = Toolpath {
            moves: vec![
                mv(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, 0.0), Some(ax)),
                mv(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(2.0, 0.0, 0.0), Some(ax)),
            ],
            ..Toolpath::default()
        };
        let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
        acquit_kerf_by_stock_top(&still, &cx, &[], &[&slab, &boss], 1e-3, &mut w);
        assert!(w.is_empty(), "control {label} held alone must acquit: {w:?}");
    }

    // Turning B100 -> B-100 crosses the +/-180 deg wrap seam and must stay convicted.
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, 0.0), Some(a0)),
            mv(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(2.0, 0.0, 0.0), Some(a1)),
        ],
        ..Toolpath::default()
    };
    let mut warns = verify(&path, &cx);
    assert!(stock_shank_hits(&warns).contains(&1), "verify must convict move 1: {warns:?}");
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&slab, &boss], 1e-3, &mut warns);
    assert!(
        stock_shank_hits(&warns).contains(&1),
        "B100 -> B-100 wrap turn must stay convicted: {warns:?}"
    );
}

/// PR #9673 Round 2 BLOCKER repro 2: 12 deg posted turn (B174 -> B186 = B-174)
/// over a small obstacle 55 mm below the tip. Canonical B differs by 348 deg
/// (> 180 deg) and MUST fail closed so move 1 keeps its `ShankHit`.
#[test]
fn blocker_9673_12_deg_b174_to_b_neg174_wrap_stays_convicted() {
    let obstacle = box_solid([-1.0, -1.0, -56.0], [1.0, 1.0, -54.0]);
    let stock_xy = rect(-10.0, -10.0, 10.0, 10.0);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let cx = make_cx(&region, &stock_xy, &tool);
    let a0 = ab_axis(0.0, 174.0);
    let a1 = ab_axis(0.0, -174.0);
    let tip = Point3::new(0.0, 0.0, 0.0);
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(a0)),
            mv(MoveKind::Feed, tip, Point3::new(0.0, 1.0, 0.0), Some(a1)),
        ],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&obstacle], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "12 deg B174 -> B-174 wrap turn must stay convicted");
}

/// Adversarial Round 1 BLOCKER repro: at A = +-90 deg (`axis = [0, -+1, 0]`),
/// `axis_to_angles` assigns `B = 0`, while `tilt_chain::unwound` holds the
/// previous `B`. Move 0 (A0 B90) -> Move 1 (A90 B0, posted A90 B90) -> Move 2
/// (A45 B90) has `|dA| = 45 < 180` and `|dB| = 90 < 180`, so proving canonical
/// `[90, 0] -> [45, 90]` instead of `[90, 90] -> [45, 90]` would drop a real
/// `ShankHit` at `(19.1, -46.2, 0.0)`. Failing closed near `|A| = 90` keeps it.
#[test]
fn gimbal_pole_a90_indeterminate_b_turn_stays_convicted() {
    let obstacle = box_solid([17.1, -48.2, -2.0], [21.1, -44.2, 2.0]);
    let stock_xy = rect(17.1, -48.2, 21.1, -44.2);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let cx = make_cx(&region, &stock_xy, &tool);
    let tip = Point3::new(0.0, 0.0, 0.0);
    let a0 = ab_axis(0.0, 90.0);
    let a1 = ab_axis(90.0, 0.0);
    let a2 = ab_axis(45.0, 90.0);
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(a0)),
            mv(MoveKind::Feed, tip, tip, Some(a1)),
            mv(MoveKind::Feed, tip, tip, Some(a2)),
        ],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 2, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&obstacle], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![2], "turn leaving A=90 gimbal pole must stay convicted");
}

/// Kills `lean:258` (second half of turn interval not read): obstacle placed at
/// t = 0.75 (B = +30 deg) while t = 0, 0.5, 1.0 (B = -60, 0, +60 deg) are clear.
#[test]
fn second_half_of_turn_interval_hit_stays_convicted() {
    let obstacle = box_solid([18.0, -3.0, -18.0], [22.0, 3.0, -12.0]);
    let stock_xy = rect(18.0, -3.0, 22.0, 3.0);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let cx = make_cx(&region, &stock_xy, &tool);
    let tip = Point3::new(0.0, 0.0, -50.0);
    let a0 = ab_axis(0.0, -60.0);
    let a1 = ab_axis(0.0, 60.0);
    // Control: both leaning endpoints clear the obstacle.
    for (label, ax) in [("B-60", a0), ("B60", a1)] {
        let still = Toolpath {
            moves: vec![mv(MoveKind::Feed, tip, tip, Some(ax)), mv(MoveKind::Feed, tip, tip, Some(ax))],
            ..Toolpath::default()
        };
        let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
        acquit_kerf_by_stock_top(&still, &cx, &[], &[&obstacle], 1e-3, &mut w);
        assert!(w.is_empty(), "control {label} must acquit: {w:?}");
    }
    let path = Toolpath {
        moves: vec![mv(MoveKind::Feed, tip, tip, Some(a0)), mv(MoveKind::Feed, tip, tip, Some(a1))],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&obstacle], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "hit in [0.5, 1.0] turn half must stay convicted");
}

/// Kills `lean:254` (depth cap fails open) through the public API: a 90 deg
/// turn with `swing_arm > 100 mm` has `turn_pad > 0.30 mm` at depth 8, so a
/// solid 0.05 mm clear of the true swept cylinder cannot be proved clear at
/// the depth cap and MUST fail closed.
#[test]
fn depth_cap_unresolved_clearance_fails_closed_in_public_api() {
    // Tip at (0, 0, -50), turning B = -45 to +45 deg. At B = 0, shank r = 5
    // reaches y = +5 at z = -35..10. Place box at y = 5.05..10.0 (0.05 mm clear
    // of every pose in B in [-45, 45] since B turns in XZ plane, keeping y = 0).
    let near_box = box_solid([-2.0, 5.05, -25.0], [2.0, 10.0, -15.0]);
    let stock_xy = rect(-2.0, 5.05, 2.0, 10.0);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let cx = make_cx(&region, &stock_xy, &tool);
    let tip = Point3::new(0.0, 0.0, -50.0);
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(0.0, -45.0))),
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(0.0, 45.0))),
        ],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&near_box], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "unresolved 0.05 mm gap at depth cap must fail closed");
}

/// Kills `lean:151` (turning move read at start point only) and `lean:149`
/// (only first chord piece of a turning arc move read).
#[test]
fn turning_move_endpoint_and_later_arc_chord_hits_stay_convicted() {
    let tool = ball_10();
    let region = rect(-120.0, -120.0, 120.0, 120.0);
    let a0 = ab_axis(0.0, -15.0);
    let a1 = ab_axis(0.0, 15.0);

    // 1) Straight turning move from x = -50 to x = +50; obstacle only at x = +50.
    let end_box = box_solid([48.0, -3.0, -20.0], [56.0, 3.0, -10.0]);
    let end_xy = rect(48.0, -3.0, 56.0, 3.0);
    let cx_end = make_cx(&region, &end_xy, &tool);
    let straight = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, Point3::new(-50.0, 0.0, -40.0), Point3::new(-50.0, 0.0, -40.0), Some(a0)),
            mv(MoveKind::Feed, Point3::new(-50.0, 0.0, -40.0), Point3::new(50.0, 0.0, -40.0), Some(a1)),
        ],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&straight, &cx_end, &[], &[&end_box], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "turning move hit at endpoint must stay convicted");

    // 2) 180 deg XY turning arc from (30, 0, -40) to (-30, 0, -40) CCW; obstacle
    // near (-30, 0, -15) is clear of the first chord piece at (+30, 0) and hit on
    // the later chord pieces.
    let arc_box = box_solid([-33.0, -3.0, -20.0], [-27.0, 3.0, -10.0]);
    let arc_xy = rect(-33.0, -3.0, -27.0, 3.0);
    let cx_arc = VerifyContext { stock: Some(&arc_xy), ..cx_end };
    let mut arc_mv = mv(
        MoveKind::Feed,
        Point3::new(30.0, 0.0, -40.0),
        Point3::new(-30.0, 0.0, -40.0),
        Some(a1),
    );
    arc_mv.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    let arc_path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, Point3::new(30.0, 0.0, -40.0), Point3::new(30.0, 0.0, -40.0), Some(a0)),
            arc_mv,
        ],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&arc_path, &cx_arc, &[], &[&arc_box], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "turning arc hit on later chord piece must stay convicted");
}

/// Kills `lean:167` (midpose turn pair dropped) and `lean:174` (sweep modal turn
/// pair dropped): constructs a move where only `midpose` sees a turn (after a
/// rapid reorientation back to the prior cut's pose) and a move where only
/// `sweep` sees a turn (first move turning from home +Z).
#[test]
fn midpose_only_and_sweep_only_turn_pairs_stay_convicted() {
    let obstacle = box_solid([-2.0, -2.0, -20.0], [2.0, 2.0, -10.0]);
    let stock_xy = rect(-2.0, -2.0, 2.0, 2.0);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let cx = make_cx(&region, &stock_xy, &tool);
    let tip = Point3::new(0.0, 0.0, -50.0);
    let a0 = ab_axis(0.0, -60.0);
    let a1 = ab_axis(0.0, 60.0);

    // 1) Midpose-only turn: move 0 Feed a1, move 1 Rapid a0, move 2 Feed a1.
    // `sweep` holds a1 across the rapid (no turn on move 2); `midpose` sees a0 -> a1
    // which sweeps through B0 (hitting the obstacle at x = 0).
    let midpose_only = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(a1)),
            mv(MoveKind::Rapid, tip, tip, Some(a0)),
            mv(MoveKind::Feed, tip, tip, Some(a1)),
        ],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 2, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&midpose_only, &cx, &[], &[&obstacle], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![2], "midpose-only turn pair must stay convicted");

    // 2) Sweep-only turn: move 0 Feed a1. `midpose` starts at a1 (no turn);
    // `sweep` starts from home +Z (B0) -> a1 (B60), hitting the obstacle at B0.
    let sweep_only = Toolpath {
        moves: vec![mv(MoveKind::Feed, tip, tip, Some(a1))],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&sweep_only, &cx, &[], &[&obstacle], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![0], "sweep-only turn pair must stay convicted");
}

/// Kills `lean:135` (only first solid read) and `kerf:137` (unbuildable probe
/// acquits).
#[test]
fn second_solid_hit_and_unbuildable_probe_stay_convicted() {
    let far_solid = box_solid([200.0, 200.0, -10.0], [210.0, 210.0, 10.0]);
    let hit_solid = box_solid([-2.0, -2.0, -20.0], [2.0, 2.0, -10.0]);
    let stock_xy = rect(-10.0, -10.0, 10.0, 10.0);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let cx = make_cx(&region, &stock_xy, &tool);
    let ax = ab_axis(0.0, 5.0);
    let tip = Point3::new(-3.0, 0.0, -50.0);
    let path = Toolpath {
        moves: vec![mv(MoveKind::Feed, tip, tip, Some(ax)), mv(MoveKind::Feed, tip, tip, Some(ax))],
        ..Toolpath::default()
    };

    // 1) Clear of solids[0] (`far_solid`), hits solids[1] (`hit_solid`).
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&far_solid, &hit_solid], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "hit on second solid must stay convicted");

    // 2) Tool with no shank/holder/pilot causes `LeanSolid::build` to return `None`,
    // which MUST fail closed even when clear of `far_solid`.
    let no_body_tool = ToolGeom { shank_len: 0.0, holder_len: 0.0, ..tool };
    let cx_no_body = VerifyContext { tool: &no_body_tool, ..cx };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx_no_body, &[], &[&far_solid], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "unbuildable LeanSolid probe must fail closed");
}
