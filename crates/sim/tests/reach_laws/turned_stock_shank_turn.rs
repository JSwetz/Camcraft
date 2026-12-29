//! #9463 revision: turning-move `(path, turn)` rectangle proof, strict
//! mid-turn conviction with clear endpoints, and fail-closed mutation pins.
//!
//! Provenance: analytic rotated-box fixtures and exact 3D solid geometry,
//! including the two-move turning regression from PR #9673 review; no
//! vendor material consulted.
//!
//! Gate map (#9463): covers camcraft_sim::verify (kerf_stock_top,
//! lean_stock_top).

use camcraft_sim::cl::{ArcMove, ArcPlane, Cycle, CycleKind, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{LeanTurnPath, Mode, ToolGeom, VerifyContext, Warning, acquit_kerf_by_stock_top, verify};

fn turned_box(lo: [f64; 3], hi: [f64; 3], deg_x: f64, deg_y: f64) -> Vec<Triangle> {
    let (sx, cx) = deg_x.to_radians().sin_cos();
    let (sy, cy) = deg_y.to_radians().sin_cos();
    let rot = |x: f64, y: f64, z: f64| {
        let (y1, z1) = (y * cx - z * sx, y * sx + z * cx);
        let (x2, z2) = (x * cy + z1 * sy, -x * sy + z1 * cy);
        Point3::new(x2, y1, z2)
    };
    let p = |ix: bool, iy: bool, iz: bool| {
        rot(
            if ix { hi[0] } else { lo[0] },
            if iy { hi[1] } else { lo[1] },
            if iz { hi[2] } else { lo[2] },
        )
    };
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    [
        quad(p(false, false, false), p(false, true, false), p(true, true, false), p(true, false, false)),
        quad(p(false, false, true), p(true, false, true), p(true, true, true), p(false, true, true)),
        quad(p(false, false, false), p(true, false, false), p(true, false, true), p(false, false, true)),
        quad(p(false, true, false), p(false, true, true), p(true, true, true), p(true, true, false)),
        quad(p(false, false, false), p(false, false, true), p(false, true, true), p(false, true, false)),
        quad(p(true, false, false), p(true, true, false), p(true, true, true), p(true, false, true)),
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

fn box_bounds(facets: &[Triangle]) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in facets {
        for p in [t.a, t.b, t.c] {
            for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
            }
        }
    }
    (lo, hi)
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

/// PR #9673 BLOCKER repro: Move 1 turns while moving from p0 to p1. Both
/// endpoints and the diagonal are clear, while at `s = 0` (`p0`) with the
/// half-turned pose the shank is 9.7 mm and holder 7.9 mm inside the turned
/// stock. The conviction MUST stay.
#[test]
fn blocker_9673_turning_move_hit_at_s0_half_turn_stays_convicted() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(-200.0, -150.0, 100.0, 100.0);
    let tool = ball_10();
    let p0 = Point3::new(-13.364, -28.574, -28.837);
    let p1 = Point3::new(-157.821, -93.188, -28.401);
    let a0 = [0.0, -0.167695, 0.985839];
    let a1 = [0.0, 0.999460, 0.032857];
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, p0, p0, Some(a0)),
            mv(MoveKind::Feed, p0, p1, Some(a1)),
        ],
        ..Toolpath::default()
    };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&stock_xy),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: hi[2],
        clearance_z: hi[2] + 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        lean_turn_path: LeanTurnPath::AbTableLetters,
        ..Default::default()
    };
    let mut warns = verify(&path, &cx);
    assert!(
        stock_shank_hits(&warns).contains(&1),
        "verify must first convict move 1: {warns:?}"
    );
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut warns);
    assert!(
        stock_shank_hits(&warns).contains(&1),
        "turning move hitting turned stock at (s=0, t=0.5) must stay convicted: {warns:?}"
    );
}

/// Both endpoints are strictly clear of the turned stock (verified by
/// single-move controls that acquit), while the mid-turn sweep pierces the
/// block and MUST stay convicted.
#[test]
fn midturn_only_collision_with_clear_endpoints_stays_convicted() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 80.0, lo[1] - 80.0, hi[0] + 80.0, hi[1] + 80.0);
    let tool = ball_10();
    let tip = Point3::new(0.0, 0.0, -35.0);
    let az = (1.0_f64 - 0.85_f64 * 0.85_f64).sqrt();
    let a0 = [-0.85, 0.0, az];
    let a1 = [0.85, 0.0, az];
    let cx = VerifyContext {
        region: &region,
        stock: Some(&stock_xy),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: hi[2],
        clearance_z: hi[2] + 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        lean_turn_path: LeanTurnPath::AbTableLetters,
        ..Default::default()
    };

    // Controls: each endpoint held alone (without turning) acquits.
    for (label, ax) in [("start", a0), ("end", a1)] {
        let single = Toolpath {
            moves: vec![
                mv(MoveKind::Feed, tip, tip, Some(ax)),
                mv(MoveKind::Feed, tip, tip, Some(ax)),
            ],
            ..Toolpath::default()
        };
        let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
        acquit_kerf_by_stock_top(&single, &cx, &[], &[&stock], 1e-3, &mut w);
        assert!(w.is_empty(), "{label} endpoint held constant must acquit: {w:?}");
    }

    // Turning from a0 to a1 sweeps through the block and stays convicted.
    let turning = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(a0)),
            mv(MoveKind::Feed, tip, tip, Some(a1)),
        ],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&turning, &cx, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "mid-turn collision must stay convicted");
}

/// A `part: true` warning alongside an acquitted `part: false` warning on
/// the same clear leaning move MUST stay convicted.
#[test]
fn part_hit_stays_convicted_alongside_acquitted_stock_hit() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 40.0, lo[1] - 40.0, hi[0] + 40.0, hi[1] + 40.0);
    let tool = ball_10();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let m = mv(MoveKind::Feed, Point3::new(-15.0, -25.0, 2.0), Point3::new(15.0, -25.0, 2.0), Some([0.0, -s, s]));
    let path = Toolpath { moves: vec![m, m], ..Toolpath::default() };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&stock_xy),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: hi[2],
        clearance_z: hi[2] + 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        ..Default::default()
    };
    let mut w = vec![
        Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 },
        Warning::ShankHit { at: 1, part: true, point: None, short_mm: 0.0 },
    ];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(w.len(), 1, "only part: false may be acquitted: {w:?}");
    assert!(matches!(w[0], Warning::ShankHit { at: 1, part: true, .. }));
}

/// A leaning stack wholly inside a large closed stock (no facet crossing)
/// MUST stay convicted.
#[test]
fn stack_swallowed_whole_inside_turned_stock_stays_convicted() {
    let stock = turned_box([-200.0, -200.0, -200.0], [200.0, 200.0, 200.0], 30.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0], lo[1], hi[0], hi[1]);
    let tool = ball_10();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let m = mv(MoveKind::Feed, Point3::new(-5.0, 0.0, -20.0), Point3::new(5.0, 0.0, -20.0), Some([0.0, -s, s]));
    let path = Toolpath { moves: vec![m, m], ..Toolpath::default() };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&stock_xy),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: hi[2],
        clearance_z: hi[2] + 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        ..Default::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "swallowed stack must stay convicted");
}

/// Rotary moves, cycle first moves, and arc sagitta grazing hits all stay
/// convicted.
#[test]
fn lean_ineligible_and_arc_sagitta_guards_stay_convicted() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 40.0, lo[1] - 40.0, hi[0] + 40.0, hi[1] + 40.0);
    let tool = ball_10();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let clear = mv(MoveKind::Feed, Point3::new(-15.0, -25.0, 2.0), Point3::new(15.0, -25.0, 2.0), Some([0.0, -s, s]));
    let cx = VerifyContext {
        region: &region,
        stock: Some(&stock_xy),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: hi[2],
        clearance_z: hi[2] + 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        ..Default::default()
    };

    // Rotary move keeps its conviction.
    let mut rot_mv = clear;
    rot_mv.rotary = Some(10.0);
    let rot_path = Toolpath { moves: vec![clear, rot_mv], ..Toolpath::default() };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&rot_path, &cx, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "rotary move must stay convicted");

    // Cycle first move keeps its conviction.
    let cyc_path = Toolpath {
        moves: vec![clear, clear],
        cycles: vec![Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(0.0, 0.0),
            r_z: 2.0,
            bottom_z: -5.0,
            entry_z: 0.0,
            peck: 0.0,
            dwell: 0.0,
            first_move: 1,
            deep: None,
        }],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&cyc_path, &cx, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "cycle first move must stay convicted");

    // Upright box with a leaning arc whose chords clear by 0.004 mm (< ARC_SAG = 0.01 mm).
    let upright_box = turned_box([-10.0, 0.0, 0.0], [10.0, 20.0, 30.0], 0.0, 0.0);
    let (ulo, uhi) = box_bounds(&upright_box);
    let u_xy = rect(ulo[0], ulo[1], uhi[0], uhi[1]);
    let u_reg = rect(-50.0, -50.0, 50.0, 50.0);
    // Axis slightly off upright so it takes LeanSolid; shank r=5 at y = -5.004
    // has 0.004 mm gap to y = 0 plane, which ARC_SAG (0.01 mm) bridges.
    let lean = [0.02_f64, 0.0, (1.0 - 0.02_f64 * 0.02_f64).sqrt()];
    let mut arc_mv = mv(
        MoveKind::Feed,
        Point3::new(-1.0, -5.004, -15.0),
        Point3::new(1.0, -5.004, -15.0),
        Some(lean),
    );
    arc_mv.arc = Some(ArcMove { center: Point2::new(0.0, -105.004), ccw: false, plane: ArcPlane::Xy });
    let arc_path = Toolpath { moves: vec![arc_mv, arc_mv], ..Toolpath::default() };
    let u_cx = VerifyContext {
        region: &u_reg,
        stock: Some(&u_xy),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: uhi[2],
        clearance_z: uhi[2] + 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        ..Default::default()
    };
    let mut w = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&arc_path, &u_cx, &[], &[&upright_box], 1e-3, &mut w);
    assert_eq!(stock_shank_hits(&w), vec![1], "arc sagitta bridging 0.004 mm gap must stay convicted");
}
