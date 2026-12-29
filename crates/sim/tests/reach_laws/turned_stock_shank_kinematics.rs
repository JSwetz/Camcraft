//! #9463 Round 3: class-wide fail-closed machine kinematics rule for turning
//! moves, 0.001-deg post-rounding delta guard, and mutation pins.
//!
//! Provenance: analytic box fixtures reproducing the PR #9673 pre-check
//! BLOCKER cases (Haas TR210 trunnion great-circle turn, tilt-head RTCP
//! branch-changing turn, horizontal A/B `B90 -> B-89.9996` rounding to 180)
//! plus exact 180.0 deg and end-pose gimbal-pole mutation pins; no vendor
//! material consulted.
//!
//! Gate map (#9463): covers camcraft_sim::verify (kerf_stock_top,
//! lean_stock_top, lean_turn_path).

use camcraft_sim::cl::{Move, MoveKind, Toolpath, angles_to_axis};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{
    LeanTurnPath, Mode, ToolGeom, VerifyContext, Warning, acquit_kerf_by_stock_top,
};

fn box_solid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |ix: bool, iy: bool, iz: bool| {
        Point3::new(
            if ix { hi[0] } else { lo[0] },
            if iy { hi[1] } else { lo[1] },
            if iz { hi[2] } else { lo[2] },
        )
    };
    let q = |a: Point3, b: Point3, c: Point3, d: Point3| {
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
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

fn make_cx<'a>(
    region: &'a Region,
    stock: &'a Region,
    tool: &'a ToolGeom,
    lean_turn_path: LeanTurnPath,
) -> VerifyContext<'a> {
    VerifyContext {
        region,
        stock: Some(stock),
        tool,
        mode: Mode::Envelope,
        stock_top_z: 50.0,
        clearance_z: 80.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        lean_turn_path,
        ..Default::default()
    }
}

fn ab_axis(a_deg: f64, b_deg: f64) -> [f64; 3] {
    angles_to_axis([a_deg, b_deg, 0.0]).expect("ab axis")
}

/// PR #9673 pre-check BLOCKER 1: Haas TR210 A/B trunnion (B along Z) turns
/// (60, -60) -> (60, 60) on a great circle whose midpoint passes A-73.898
/// (+Y side) while canonical letters hold A+60 (-Y side). Both endpoints and
/// the entire canonical letter path clear an obstacle on the +Y side, so
/// `AbTableLetters` acquits while `Unknown` (trunnion / unstated machine)
/// MUST fail closed and keep `ShankHit`.
#[test]
fn non_canonical_trunnion_and_unknown_kinematics_keep_turning_hit_while_ab_table_and_lone_a_acquit() {
    // Tip at origin; at A-73.898 B0, axis = [0, +0.9608, 0.2773], s=50 ->
    // (0, +48.0, +13.9). Canonical A+60 B in [-60, 60] always has y <= -43.3.
    let trunnion_mid_box = box_solid([-2.0, 46.0, 11.0], [2.0, 50.0, 17.0]);
    let stock_xy = rect(-2.0, 46.0, 2.0, 50.0);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let tip = Point3::new(0.0, 0.0, 0.0);
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(60.0, -60.0))),
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(60.0, 60.0))),
        ],
        ..Toolpath::default()
    };

    let mut w_unknown = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(
        &path,
        &make_cx(&region, &stock_xy, &tool, LeanTurnPath::Unknown),
        &[],
        &[&trunnion_mid_box],
        1e-3,
        &mut w_unknown,
    );
    assert_eq!(stock_shank_hits(&w_unknown), vec![1], "unknown/trunnion kinematics must keep turning ShankHit");

    let mut w_ab = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(
        &path,
        &make_cx(&region, &stock_xy, &tool, LeanTurnPath::AbTableLetters),
        &[],
        &[&trunnion_mid_box],
        1e-3,
        &mut w_ab,
    );
    assert!(w_ab.is_empty(), "canonical A/B table clear of obstacle must acquit: {w_ab:?}");

    // Control: a static (non-turning) leaning move still acquits under Unknown.
    let still = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(60.0, -60.0))),
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(60.0, -60.0))),
        ],
        ..Toolpath::default()
    };
    let mut w_still = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(
        &still,
        &make_cx(&region, &stock_xy, &tool, LeanTurnPath::Unknown),
        &[],
        &[&trunnion_mid_box],
        1e-3,
        &mut w_still,
    );
    assert!(w_still.is_empty(), "non-turning leaning move must still acquit under Unknown: {w_still:?}");

    // LoneATable: pure-A turn clears and acquits, while a turn with nonzero B fails closed.
    let pure_a = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(10.0, 0.0))),
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(40.0, 0.0))),
        ],
        ..Toolpath::default()
    };
    let mut w_lone_a_ok = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(
        &pure_a,
        &make_cx(&region, &stock_xy, &tool, LeanTurnPath::LoneATable),
        &[],
        &[&trunnion_mid_box],
        1e-3,
        &mut w_lone_a_ok,
    );
    assert!(w_lone_a_ok.is_empty(), "clear pure-A turn on LoneATable must acquit: {w_lone_a_ok:?}");

    let mut w_lone_a_b = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(
        &path,
        &make_cx(&region, &stock_xy, &tool, LeanTurnPath::LoneATable),
        &[],
        &[&trunnion_mid_box],
        1e-3,
        &mut w_lone_a_b,
    );
    assert_eq!(stock_shank_hits(&w_lone_a_b), vec![1], "LoneATable must fail closed when B != 0");
}

/// PR #9673 pre-check BLOCKER 2: `tilthead.mch` (A carries B, RTCP, `AOuter`)
/// changes joint branch on `A5 B85 -> A5 B95` (`A45.109 B82.933 -> A-45.109
/// B97.067`) so the middle passes `A0 B90` (`+X` with `y = 0`) instead of
/// `A5 B90` (`y = -sin 5`). Because `tilthead.mch` classifies as `Unknown`,
/// the obstacle on the `y > 0` side of `A0 B90` stays convicted.
#[test]
fn tilthead_rtcp_branch_flip_b85_to_b95_at_a5_stays_convicted() {
    // Tip at origin; at A0 B90, s=55 is (55, 0, 0) with shank r=5 reaching y=+5.
    // Box at y in [0.5, 4.5] hits A0 B90 (4.5 mm contact) while clearing A5 B90
    // (y = -4.79, gap 5.29 > 5.0) and both endpoints (z = +-4.77).
    let head_mid_box = box_solid([50.0, 0.5, -2.0], [58.0, 4.5, 2.0]);
    let stock_xy = rect(50.0, 0.5, 58.0, 4.5);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let tip = Point3::new(0.0, 0.0, 0.0);
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(5.0, 85.0))),
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(5.0, 95.0))),
        ],
        ..Toolpath::default()
    };

    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(
        &path,
        &make_cx(&region, &stock_xy, &tool, LeanTurnPath::Unknown),
        &[],
        &[&head_mid_box],
        1e-3,
        &mut w,
    );
    assert_eq!(stock_shank_hits(&w), vec![1], "tilthead AOuter branch flip must stay convicted");
}

/// PR #9673 pre-check BLOCKER 3 + Mutation Kill 1 (`>= 180` -> `> 180`):
/// - Horizontal A/B `B90 -> B-89.9996` has unrounded delta `179.9996 < 180`,
///   but rounds at `0.001 deg` to `-90.000` (`delta = 180.000`) and posts
///   `B270.` through `B180` (`-Z`). It MUST stay convicted.
/// - Exact `B90 -> B-90` (`delta = 180.000`) MUST stay convicted, killing the
///   `>= 180` -> `> 180` mutation.
/// - Control: `B90 -> B-89.999` (`delta = 179.999 < 180`) passes through `B0`
///   (`+Z`) and clears the obstacle at `B180` (`-Z`).
#[test]
fn post_rounded_and_exact_180_deg_turns_stay_convicted() {
    // Tip at (0, 0, 0); obstacle below tip at z in [-55, -45] is hit at B180
    // (-Z) while clear of B90 (+X), B-90 (-X), and B0 (+Z).
    let below_box = box_solid([-2.0, -2.0, -55.0], [2.0, 2.0, -45.0]);
    let stock_xy = rect(-2.0, -2.0, 2.0, 2.0);
    let region = rect(-100.0, -100.0, 100.0, 100.0);
    let tool = ball_10();
    let cx = make_cx(&region, &stock_xy, &tool, LeanTurnPath::AbTableLetters);
    let tip = Point3::new(0.0, 0.0, 0.0);

    for (label, end_b) in [("rounded_180 (B-89.9996)", -89.9996), ("exact_180 (B-90.0)", -90.0)] {
        let path = Toolpath {
            moves: vec![
                mv(MoveKind::Feed, tip, tip, Some(ab_axis(0.0, 90.0))),
                mv(MoveKind::Feed, tip, tip, Some(ab_axis(0.0, end_b))),
            ],
            ..Toolpath::default()
        };
        let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
        acquit_kerf_by_stock_top(&path, &cx, &[], &[&below_box], 1e-3, &mut w);
        assert_eq!(stock_shank_hits(&w), vec![1], "{label} must stay convicted");
    }

    // Control: B90 -> B-89.999 (179.999 deg after rounding) turns via B0 (+Z) and acquits.
    let clear_path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(0.0, 90.0))),
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(0.0, -89.999))),
        ],
        ..Toolpath::default()
    };
    let mut w_clear = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&clear_path, &cx, &[], &[&below_box], 1e-3, &mut w_clear);
    assert!(w_clear.is_empty(), "B90 -> B-89.999 (< 180 after rounding) must acquit: {w_clear:?}");
}

/// Mutation Kill 2 (no pole test on the END pose): start pose `A45 B90` is
/// away from `|A| = 90`, while the END pose hits `A = +90` (`A90 B0` canonical,
/// `A90 B90` held by a post). Canonical lerps `B90 -> B0`, missing the box at
/// `(19.1, -46.2, 0.0)` on `A67.5 B90`. Also verifies `A = -90` end pose.
#[test]
fn end_pose_at_a90_gimbal_pole_stays_convicted() {
    let tip = Point3::new(0.0, 0.0, 0.0);
    let tool = ball_10();
    let region = rect(-100.0, -100.0, 100.0, 100.0);

    // 1) End pose at A = +90 deg: obstacle at (19.1, -46.2, 0.0).
    let pos_box = box_solid([17.1, -48.2, -2.0], [21.1, -44.2, 2.0]);
    let pos_xy = rect(17.1, -48.2, 21.1, -44.2);
    let pos_path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(45.0, 90.0))),
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(90.0, 0.0))),
        ],
        ..Toolpath::default()
    };
    let mut w_pos = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(
        &pos_path,
        &make_cx(&region, &pos_xy, &tool, LeanTurnPath::AbTableLetters),
        &[],
        &[&pos_box],
        1e-3,
        &mut w_pos,
    );
    assert_eq!(stock_shank_hits(&w_pos), vec![1], "turn ending at A=+90 pole must stay convicted");

    // 2) End pose at A = -90 deg: obstacle at (19.1, +46.2, 0.0) on A-67.5 B90.
    let neg_box = box_solid([17.1, 44.2, -2.0], [21.1, 48.2, 2.0]);
    let neg_xy = rect(17.1, 44.2, 21.1, 48.2);
    let neg_path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(-45.0, 90.0))),
            mv(MoveKind::Feed, tip, tip, Some(ab_axis(-90.0, 0.0))),
        ],
        ..Toolpath::default()
    };
    let mut w_neg = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(
        &neg_path,
        &make_cx(&region, &neg_xy, &tool, LeanTurnPath::AbTableLetters),
        &[],
        &[&neg_box],
        1e-3,
        &mut w_neg,
    );
    assert_eq!(stock_shank_hits(&w_neg), vec![1], "turn ending at A=-90 pole must stay convicted");
}
