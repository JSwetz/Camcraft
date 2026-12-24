//! #7778 outside-contour laws for V2 2D Contour: radial stock to leave,
//! holding tabs on an ellipse wall (`fit_arcs_sided` climb-sided safety), and
//! the radial finish sequence on an outside round part. Provenance: our own
//! tests over plane geometry of a round boss and a 50 x 30 mm ellipse.

use super::super::contour_finish::ContourFinish;
use super::super::contour_tab_ride::TAB_RIDE_LIFT;
use super::tests::{R_TOOL, R_WALL, cut_points, params, walls};
use super::*;
use crate::geo2d::Loop;

fn outside_stock() -> Region {
    let square = [(-45.0, -45.0), (45.0, -45.0), (45.0, 45.0), (-45.0, 45.0)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(square.to_vec()).expect("loop")]).expect("stock")
}

fn round_outside_rough(leave: f64, z: f64) -> WallPass {
    let start = R_WALL + R_TOOL + leave;
    let moves = [start, start + 3.0, start + 6.0, start + 9.0]
        .iter()
        .flat_map(|&r| loop_moves(&ellipse_pts(r, r, 360), z))
        .collect();
    WallPass { moves, leave }
}

fn ellipse_pts(a: f64, b: f64, n: usize) -> Vec<Point2> {
    (0..n)
        .map(|k| {
            let t = std::f64::consts::TAU * (k as f64) / (n as f64);
            Point2::new(a * t.cos(), b * t.sin())
        })
        .collect()
}

fn loop_moves(pts: &[Point2], z: f64) -> Vec<Move> {
    let at = |p: &Point2| Point3::new(p.x, p.y, z);
    let mut b = PathBuilder::new(at(&pts[0]));
    for p in pts.iter().skip(1).chain(pts.first()) {
        b.push(MoveKind::Feed, at(p), Some(500.0));
    }
    b.finish().moves
}

fn point_to_segment(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

fn sample_feed_xy(path: &Toolpath, z: f64) -> Vec<Point2> {
    let mut pts = Vec::new();
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9) {
        if let Some(arc) = &m.arc {
            let c = arc.center;
            let from = Point2::new(m.from.x, m.from.y);
            let to = Point2::new(m.to.x, m.to.y);
            let r = (from.x - c.x).hypot(from.y - c.y);
            let a0 = (from.y - c.y).atan2(from.x - c.x);
            let a1 = (to.y - c.y).atan2(to.x - c.x);
            let tau = std::f64::consts::TAU;
            let sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
            for k in 0..=80 {
                let a = a0 + sweep * f64::from(k) / 80.0;
                pts.push(Point2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
        } else {
            let n = ((m.to.x - m.from.x).hypot(m.to.y - m.from.y) / 0.25).ceil().max(1.0) as usize;
            for k in 0..=n {
                let t = k as f64 / n as f64;
                pts.push(Point2::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t));
            }
        }
    }
    pts
}

/// #7778: outside contour stock to leave offsets outward by `stock_to_leave`,
/// refuses an already-cut wall, and the outside finish sequence plans rough,
/// finishing, and spring bands in order.
#[test]
fn outside_contour_stock_to_leave_and_finish_sequence() {
    let part = walls();
    let stock = outside_stock();
    let cp = ContourParams { side: Side::Outside, stock_to_leave: 0.2, ..params() };
    let rough_05 = [round_outside_rough(0.5, -5.0)];
    let path = contour_v2(&cp, ContourJob { walls: &part, stock: Some(&stock), passes: &rough_05 }).expect("outside leave 0.2");
    let pts = cut_points(&path, -5.0);
    let target_r = R_WALL + R_TOOL + 0.2;
    let near = pts.iter().map(|p| p.x.hypot(p.y)).fold(f64::INFINITY, f64::min);
    assert!(near >= target_r - 0.005, "no cut into outside stock_to_leave: {near} vs {target_r}");
    for k in 0..72 {
        let a = std::f64::consts::TAU * f64::from(k) / 72.0;
        let wall = Point2::new(R_WALL * a.cos(), R_WALL * a.sin());
        let dist = pts.iter().map(|p| (p.x - wall.x).hypot(p.y - wall.y)).fold(f64::INFINITY, f64::min);
        assert!((dist - (R_TOOL + 0.2)).abs() <= 0.02, "outside radial stock at {k}: {dist}");
    }
    let rough_01 = [round_outside_rough(0.1, -5.0)];
    let err = contour_v2(&cp, ContourJob { walls: &part, stock: Some(&stock), passes: &rough_01 }).expect_err("already cut nearer");
    assert!(err.to_string().contains("already left 0.100 mm"), "{err}");

    let fin = ContourFinish { allowance: 0.3, passes: 2, spring_passes: 1 };
    let fin_cp = ContourParams { side: Side::Outside, ..params() };
    let fin_path = contour_v2_finish(&fin_cp, ContourJob { walls: &part, stock: Some(&stock), passes: &rough_05 }, &fin, Some(300.0))
        .expect("outside finish sequence");
    let rough_near = fin_path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.feed == Some(600.0) && (m.to.z + 5.0).abs() < 1e-9)
        .map(|m| m.to.x.hypot(m.to.y))
        .fold(f64::INFINITY, f64::min);
    let finish_near = fin_path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.feed == Some(300.0) && (m.to.z + 5.0).abs() < 1e-9)
        .map(|m| m.to.x.hypot(m.to.y))
        .fold(f64::INFINITY, f64::min);
    assert!((rough_near - (R_WALL + R_TOOL + 0.3)).abs() <= 0.02, "outside rough band radius: {rough_near}");
    assert!((finish_near - (R_WALL + R_TOOL)).abs() <= 0.02, "outside finish/spring band radius: {finish_near}");
    let plunges = fin_path.moves.iter().filter(|m| m.kind == MoveKind::Plunge && (m.to.z + 5.0).abs() < 1e-9).count();
    assert_eq!(plunges, 4, "one plunge per outside band");
}

/// #7778: outside contour tabs on a 50 x 30 mm ellipse (D6, 3 tabs of 4 mm,
/// tolerance 0.05) fit arcs on the air side (`Some(cp.climb)`), never gouging
/// the wall (`dist >= R_TOOL - 0.005`), while keeping all 3 tab bridges intact.
#[test]
fn outside_ellipse_tabs_stay_on_air_side_without_gouge() {
    let wall_pts = ellipse_pts(25.0, 15.0, 360);
    let part = Region::new(vec![Loop::new(wall_pts.clone()).expect("ellipse")]).expect("region");
    let stock = outside_stock();
    let leave = 0.2;
    let mut rough_moves = Vec::new();
    for d in [R_TOOL + leave, R_TOOL + leave + 2.5, R_TOOL + leave + 5.0, R_TOOL + leave + 7.5] {
        let band = part.offset(d).expect("offset");
        for l in band.loops() {
            rough_moves.extend(loop_moves(l.points(), -5.0));
        }
    }
    let rough = [WallPass { moves: rough_moves, leave }];
    let cp = ContourParams {
        side: Side::Outside,
        tolerance: 0.05,
        tab_count: 3,
        tab_width: 4.0,
        tab_height: 2.0,
        stepdown: 5.0,
        ..params()
    };
    let path = contour_v2(&cp, ContourJob { walls: &part, stock: Some(&stock), passes: &rough }).expect("outside ellipse tabs");
    let wall_dist = |p: Point2| {
        wall_pts
            .windows(2)
            .map(|w| point_to_segment(p, w[0], w[1]))
            .chain(std::iter::once(point_to_segment(p, wall_pts[wall_pts.len() - 1], wall_pts[0])))
            .fold(f64::INFINITY, f64::min)
    };
    let ride_z = -3.0 + TAB_RIDE_LIFT;
    for z in [-3.0, -5.0, ride_z] {
        let pts = sample_feed_xy(&path, z);
        assert!(!pts.is_empty(), "cuts at Z{z}");
        let min_d = pts.iter().map(|&p| wall_dist(p)).fold(f64::INFINITY, f64::min);
        assert!(min_d >= R_TOOL - 0.005, "gouge at Z{z}: min wall distance {min_d} < {}", R_TOOL - 0.005);
    }
    let bot_pts = sample_feed_xy(&path, -5.0);
    let mut bridges = 0usize;
    let mut in_bridge = false;
    for &w in &wall_pts {
        let near = bot_pts.iter().map(|&p| (p.x - w.x).hypot(p.y - w.y)).fold(f64::INFINITY, f64::min);
        if near > R_TOOL + 0.1 {
            if !in_bridge {
                bridges += 1;
                in_bridge = true;
            }
        } else {
            in_bridge = false;
        }
    }
    assert_eq!(bridges, 3, "all 3 tab bridges intact on ellipse");
}
