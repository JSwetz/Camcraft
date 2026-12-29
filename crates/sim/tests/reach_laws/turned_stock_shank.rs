//! #9463: a clear leaning shank or holder over a turned stock block must not
//! collide with the uncut stock, while a real shank, holder or mid-turn
//! collision into the turned stock must remain convicted.
//!
//! Provenance: our own analytic rotated-box fixtures and exact 3D solid
//! geometry; no vendor material consulted.
//!
//! Gate map (#9463): covers camcraft_sim::verify (kerf_stock_top,
//! lean_stock_top).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{Cutter, LeanTurnPath, Mode, ToolGeom, VerifyContext, Warning, acquit_kerf_by_stock_top, verify};

/// Closed outward box `[lo, hi]` rotated about X by `deg_x` and Y by `deg_y`.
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

/// 45-degree turned 42x22x16 stock block: a leaning feed square to the
/// tilted top face has its shank and holder in open air, below `stock_top_z`
/// of the upright box. `verify` raises a height-field `ShankHit`, and
/// `acquit_kerf_by_stock_top` clears it against the closed 3D stock solid.
#[test]
fn clear_leaning_pass_over_45_deg_turned_stock_is_acquitted() {
    let stock = turned_box([-30.0, -20.0, -8.0], [30.0, 20.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 40.0, lo[1] - 40.0, hi[0] + 40.0, hi[1] + 40.0);
    let tool = ball_10();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    // Normal to the rotated +Z face (z = +8 in local frame) is (0, -s, s).
    // Place the tip on the low end of that face (local y = -18, z = +8):
    // world (x, -18*s - 8*s, -18*s + 8*s) = (x, -26*s, -10*s).
    // Upright stock_top_z is 28*s (~19.8 mm), far above tip.z + flute (~7.9 mm),
    // so height-field laws convict while the 3D shank/holder stand in open air.
    let axis = [0.0, -s, s];
    let path = Toolpath {
        moves: vec![
            mv(
                MoveKind::Plunge,
                Point3::new(-15.0, -26.0 * s, hi[2] + 20.0),
                Point3::new(-15.0, -26.0 * s, -10.0 * s),
                Some(axis),
            ),
            mv(
                MoveKind::Feed,
                Point3::new(-15.0, -26.0 * s, -10.0 * s),
                Point3::new(15.0, -26.0 * s, -10.0 * s),
                Some(axis),
            ),
        ],
        ..Toolpath::default()
    };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&stock_xy),
        tool: &tool,
        mode: Mode::Area,
        stock_top_z: hi[2],
        clearance_z: hi[2] + 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        lean_turn_path: LeanTurnPath::AbTableLetters,
        ..Default::default()
    };
    let mut warns = verify(&path, &cx);
    assert!(
        !stock_shank_hits(&warns).is_empty(),
        "height-field laws must first convict against the upright stock top: {warns:?}"
    );
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut warns);
    assert!(
        stock_shank_hits(&warns).is_empty(),
        "clear leaning shank/holder in open air must be acquitted: {warns:?}"
    );
}

/// Real shank collision into the 45-degree turned stock block MUST stay
/// convicted after `acquit_kerf_by_stock_top`.
#[test]
fn real_shank_collision_into_turned_stock_stays_convicted() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 40.0, lo[1] - 40.0, hi[0] + 40.0, hi[1] + 40.0);
    let tool = ball_10();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    // Tip below the turned block, leaning +Y/+Z so the shank (s = 15..60)
    // pierces straight through the center of the turned stock block.
    let axis = [0.0, s, s];
    let path = Toolpath {
        moves: vec![mv(
            MoveKind::Feed,
            Point3::new(-5.0, -20.0 * s, -20.0 * s),
            Point3::new(5.0, -20.0 * s, -20.0 * s),
            Some(axis),
        )],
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
        ..Default::default()
    };
    let mut warns = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut warns);
    assert_eq!(stock_shank_hits(&warns), vec![0], "real shank collision must remain convicted");
}

/// Real holder collision into the 45-degree turned stock block (flute and
/// shank clear, holder enters the block) MUST stay convicted.
#[test]
fn real_holder_collision_into_turned_stock_stays_convicted() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 80.0, lo[1] - 80.0, hi[0] + 80.0, hi[1] + 80.0);
    let tool = ball_10();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    // Tip positioned so the shank passes alongside the turned stock in air
    // (radius 5 clears) while the 16 mm radius holder at s = 60..100 enters
    // the upper corner of the turned block.
    // Axis = (0, s, s); at s = 70 along axis from tip, center is at (0, 0, 14):
    // tip = (0, -70*s, 14 - 70*s). Check: shank (s=15..60) is below y=-7, z<7;
    // holder (s=60..100, r=16) reaches origin (0, 0, 0) inside the block.
    let axis = [0.0, s, s];
    let tip_y = -70.0 * s;
    let tip_z = 14.0 - 70.0 * s;
    let path = Toolpath {
        moves: vec![mv(
            MoveKind::Feed,
            Point3::new(-5.0, tip_y, tip_z),
            Point3::new(5.0, tip_y, tip_z),
            Some(axis),
        )],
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
        ..Default::default()
    };
    let mut warns = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut warns);
    assert_eq!(stock_shank_hits(&warns), vec![0], "real holder collision must remain convicted");
}

/// A move that changes pose from clear to clear while swinging the shank
/// through the turned stock mid-turn MUST stay convicted.
#[test]
fn midturn_shank_collision_into_turned_stock_stays_convicted() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 80.0, lo[1] - 80.0, hi[0] + 80.0, hi[1] + 80.0);
    let tool = ball_10();
    // Both endpoints at (0, 0, -35) lean past x = +-34 mm (clear of the
    // +-21 mm block), while the mid-turn passes through +Z into the stock.
    let az = (1.0_f64 - 0.85_f64 * 0.85_f64).sqrt();
    let a0 = [-0.85, 0.0, az];
    let a1 = [0.85, 0.0, az];
    let tip = Point3::new(0.0, 0.0, -35.0);
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, tip, tip, Some(a0)),
            mv(MoveKind::Feed, tip, tip, Some(a1)),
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
        ..Default::default()
    };
    let mut warns = vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut warns);
    assert_eq!(stock_shank_hits(&warns), vec![1], "mid-turn collision through stock must stay convicted");
}

/// Fail-closed guards: open shell, part hit, rapid, excess bridging the gap,
/// and unreadable axis all keep their convictions.
#[test]
fn leaning_re_read_fails_closed_on_every_doubt() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 30.0, 20.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 40.0, lo[1] - 40.0, hi[0] + 40.0, hi[1] + 40.0);
    let tool = ball_10();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let clear_move = mv(
        MoveKind::Feed,
        Point3::new(-15.0, -25.0, 2.0),
        Point3::new(15.0, -25.0, 2.0),
        Some([0.0, -s, s]),
    );
    let path = Toolpath { moves: vec![clear_move], ..Toolpath::default() };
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

    // Control: closed shell acquits the clear leaning feed.
    let mut w = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut w);
    assert!(w.is_empty(), "control must acquit: {w:?}");

    // Open shell keeps the hit.
    let mut open = stock.clone();
    open.pop();
    let mut w = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&open], 1e-3, &mut w);
    assert_eq!(w.len(), 1, "open shell must fail closed");

    // Part hit is never acquitted.
    let mut w = vec![Warning::ShankHit { at: 0, part: true, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(w.len(), 1, "part hit must never be acquitted");

    // Rapid is never acquitted.
    let rapid_path = Toolpath {
        moves: vec![mv(MoveKind::Rapid, clear_move.from, clear_move.to, clear_move.axis)],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&rapid_path, &cx, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(w.len(), 1, "rapid must never be acquitted");

    // Unreadable zero axis keeps the hit.
    let bad_axis = Toolpath {
        moves: vec![mv(MoveKind::Feed, clear_move.from, clear_move.to, Some([0.0, 0.0, 0.0]))],
        ..Toolpath::default()
    };
    let mut w = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&bad_axis, &cx, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(w.len(), 1, "unreadable axis must fail closed");

    // Large model_excess bridges the air gap and keeps the hit.
    let cx_coarse = VerifyContext { model_excess: 50.0, ..cx };
    let mut w = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx_coarse, &[], &[&stock], 1e-3, &mut w);
    assert_eq!(w.len(), 1, "coarse model_excess bridging the gap must keep hit");
}

/// A counterbore's non-cutting pilot (#4990) entering the turned stock while
/// the shank and holder stay in open air MUST remain convicted.
#[test]
fn counterbore_pilot_hitting_turned_stock_stays_convicted() {
    let stock = turned_box([-21.0, -11.0, -8.0], [21.0, 11.0, 8.0], 45.0, 0.0);
    let (lo, hi) = box_bounds(&stock);
    let stock_xy = rect(lo[0], lo[1], hi[0], hi[1]);
    let region = rect(lo[0] - 40.0, lo[1] - 40.0, hi[0] + 40.0, hi[1] + 40.0);
    let tool = ball_10();
    let mut cutter = Cutter::flat(&tool);
    cutter.pilot = Some((3.0, 8.0));
    let s = std::f64::consts::FRAC_1_SQRT_2;
    // Tip on the tilted +Z face (local y = 0, z = +8 -> world (0, -8*s, +8*s)),
    // plunged 4 mm into the face along -axis so the pilot (s = 0..8) enters
    // the turned stock while the shank (s = 15..60) and holder stay in air.
    let axis = [0.0, -s, s];
    let tip = Point3::new(0.0, -4.0 * s, 4.0 * s);
    let path = Toolpath {
        moves: vec![mv(MoveKind::Feed, tip, Point3::new(5.0, tip.y, tip.z), Some(axis))],
        ..Toolpath::default()
    };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&stock_xy),
        tool: &tool,
        cutter: Some(cutter),
        mode: Mode::Area,
        stock_top_z: hi[2],
        clearance_z: hi[2] + 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        ..Default::default()
    };
    let mut warns = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&stock], 1e-3, &mut warns);
    assert_eq!(stock_shank_hits(&warns), vec![0], "counterbore pilot hit must remain convicted");
}
