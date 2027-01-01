//! #7782 pinning laws for V2 2D Contour cleared material: larger tools,
//! non-flat tools (bullnose, ball nose, cone/drill), smaller tools, and
//! refusal whenever uncut material remains (tight corner, floor fillet,
//! narrow slot, or uncleared wall). Provenance: our own tests over plane
//! geometry of round and stadium/rounded-square pockets.

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::links::{Link, Links};

use super::super::super::contour_params::{ContourParams, Lead, Side};
use super::super::{ContourJob, V2_NOT_ROUGHED, WallPass, WallTool, contour_v2};
use super::flattened;

fn inside<'a>(walls: &'a Region, passes: &'a [WallPass]) -> ContourJob<'a> {
    ContourJob { walls, stock: None, passes, corner: 0.0 }
}

const R_WALL: f64 = 20.0;
const R_TOOL: f64 = 3.0;
const N: usize = 360;

fn circle(r: f64) -> Vec<Point2> {
    (0..N)
        .map(|k| {
            let a = std::f64::consts::TAU * (k as f64) / (N as f64);
            Point2::new(r * a.cos(), r * a.sin())
        })
        .collect()
}

fn round_walls() -> Region {
    Region::new(vec![Loop::new(circle(R_WALL)).expect("loop")]).expect("region")
}

/// One ring of feeds at `z` around a circle of radius `r`.
fn ring(r: f64, z: f64) -> Vec<Move> {
    let mut pts = circle(r);
    pts.push(pts[0]);
    let at = |p: &Point2| Point3::new(p.x, p.y, z);
    let mut b = PathBuilder::new(at(&pts[0]));
    for p in &pts[1..] {
        b.push(MoveKind::Feed, at(p), Some(500.0));
    }
    b.finish().moves
}

/// Concentric rings filling the round pocket up to `outer` at height `z`.
fn fill_rings(outer: f64, step: f64, z: f64) -> Vec<Move> {
    let mut moves = Vec::new();
    let mut r = step * 0.5;
    while r < outer - 1e-6 {
        moves.extend(ring(r, z));
        r += step;
    }
    moves.extend(ring(outer, z));
    moves
}

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R_TOOL,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -5.0,
        stepdown: 5.0,
        stock_solid: None,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Arc { radius: 3.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
    }
}

fn check_round_wall(path: &Toolpath, z: f64) {
    let pts: Vec<Point2> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9 && (m.from.z - z).abs() < 1e-9)
        .flat_map(|m| flattened(m).expect("xy"))
        .collect();
    assert!(!pts.is_empty(), "must cut at Z{z}");
    let far = pts.iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
    assert!(far <= R_WALL - R_TOOL + 0.005, "no gouge: tool centre reaches {far}");
    for k in 0..72 {
        let a = std::f64::consts::TAU * f64::from(k) / 72.0;
        let wall = Point2::new(R_WALL * a.cos(), R_WALL * a.sin());
        let near = pts.iter().map(|p| (p.x - wall.x).hypot(p.y - wall.y)).fold(f64::INFINITY, f64::min);
        assert!(near <= R_TOOL + 0.01, "rest at {k}: {near}");
    }
}

#[test]
fn wall_tool_radius_at_is_exact_and_conservative() {
    assert!((WallTool::Flat { radius: 5.0 }.radius_at(0.0) - 5.0).abs() < 1e-12);
    assert_eq!(WallTool::Flat { radius: 5.0 }.radius_at(-0.1), 0.0);
    assert_eq!(WallTool::Flat { radius: f64::NAN }.radius_at(1.0), 0.0);

    let bull = WallTool::Bull { radius: 5.0, corner: 1.0 };
    assert!((bull.radius_at(0.0) - 4.0).abs() < 1e-12);
    assert!((bull.radius_at(0.5) - (4.0 + 0.75_f64.sqrt())).abs() < 1e-12);
    assert!((bull.radius_at(1.0) - 5.0).abs() < 1e-12);
    assert!((bull.radius_at(3.0) - 5.0).abs() < 1e-12);
    assert_eq!(WallTool::Bull { radius: 5.0, corner: 5.0 }.radius_at(1.0), 0.0);

    let ball = WallTool::Ball { radius: 3.0 };
    assert_eq!(ball.radius_at(0.0), 0.0);
    assert!((ball.radius_at(1.0) - 5.0_f64.sqrt()).abs() < 1e-12);
    assert!((ball.radius_at(3.0) - 3.0).abs() < 1e-12);
    assert!((ball.radius_at(5.0) - 3.0).abs() < 1e-12);

    let cone = WallTool::Cone { radius: 4.0, cot: 1.0 };
    assert_eq!(cone.radius_at(0.0), 0.0);
    assert!((cone.radius_at(2.0) - 2.0).abs() < 1e-12);
    assert!((cone.radius_at(4.0) - 4.0).abs() < 1e-12);
    assert!((cone.radius_at(6.0) - 4.0).abs() < 1e-12);
}

#[test]
fn a_larger_flat_end_mill_clears_a_round_wall_and_leaves_tight_corners_refused() {
    let r_big = 5.0;
    let leave = 0.2;
    let pass = WallPass {
        moves: fill_rings(R_WALL - r_big - leave, r_big * 1.5, -5.0),
        leave,
        tool: WallTool::Flat { radius: r_big },
    };
    let path = contour_v2(&params(), inside(&round_walls(), &[pass])).expect("larger flat clears round wall");
    check_round_wall(&path, -5.0);

    // Keep-down between levels works after larger-tool clearing.
    let two = ContourParams { stepdown: 2.5, links: Links { level: Link::KeepDown, ..Links::PLANAR }, ..params() };
    let pass2 = WallPass {
        moves: fill_rings(R_WALL - r_big - leave, r_big * 1.5, -5.0),
        leave,
        tool: WallTool::Flat { radius: r_big },
    };
    let down = contour_v2(&two, inside(&round_walls(), &[pass2])).expect("keep-down after larger flat");
    assert_eq!(down.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count(), 2, "stays down between levels");

    // A rounded square whose corners have radius 4.0 mm (< r_big = 5.0 mm):
    // the larger tool cannot reach the corners, so V2 must refuse by name.
    let sq = Region::square(40.0).expect("square").offset(-4.0).expect("shrink").offset(4.0).expect("round 4 mm");
    let big_room = sq.offset(-(r_big + leave)).expect("big room");
    let big_moves: Vec<Move> = big_room
        .loops()
        .iter()
        .flat_map(|l| {
            let pts = l.points();
            let mut b = PathBuilder::new(Point3::new(pts[0].x, pts[0].y, -5.0));
            for p in pts.iter().skip(1).chain(std::iter::once(&pts[0])) {
                b.push(MoveKind::Feed, Point3::new(p.x, p.y, -5.0), Some(500.0));
            }
            b.finish().moves
        })
        .collect();
    let corner_pass = WallPass { moves: big_moves, leave, tool: WallTool::Flat { radius: r_big } };
    let err = contour_v2(&params(), inside(&sq, &[corner_pass])).expect_err("unreached corner must be refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");
}

#[test]
fn bullnose_and_ballnose_clear_when_deep_enough_and_refuse_when_fillet_remains() {
    let leave = 0.2;
    let r_prior = 5.0;

    // Bullnose (R=5, corner=1): at Z=-6 (dz=1 >= corner), full R=5 clears the wall.
    let bull = WallTool::Bull { radius: r_prior, corner: 1.0 };
    let deep_bull = WallPass { moves: fill_rings(R_WALL - r_prior - leave, r_prior * 1.5, -6.0), leave, tool: bull };
    let path = contour_v2(&params(), inside(&round_walls(), &[deep_bull])).expect("deep bullnose clears");
    check_round_wall(&path, -5.0);

    // Same bullnose cut only to Z=-5 (dz=0): effective radius is 4.0 mm, leaving 1.2 mm on the wall -> refused.
    let shallow_bull = WallPass { moves: fill_rings(R_WALL - r_prior - leave, r_prior * 1.5, -5.0), leave, tool: bull };
    let err = contour_v2(&params(), inside(&round_walls(), &[shallow_bull])).expect_err("shallow bullnose fillet refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");

    // Ballnose (R=3): at Z=-8 (dz=3 >= R), full R=3 clears the wall.
    let ball = WallTool::Ball { radius: R_TOOL };
    let deep_ball = WallPass { moves: fill_rings(R_WALL - R_TOOL - leave, R_TOOL * 1.5, -8.0), leave, tool: ball };
    let path = contour_v2(&params(), inside(&round_walls(), &[deep_ball])).expect("deep ballnose clears");
    check_round_wall(&path, -5.0);

    // Ballnose at Z=-5 (dz=0): effective radius is 0 -> refused.
    let tip_ball = WallPass { moves: fill_rings(R_WALL - R_TOOL - leave, R_TOOL * 1.5, -5.0), leave, tool: ball };
    let err = contour_v2(&params(), inside(&round_walls(), &[tip_ball])).expect_err("ballnose at tip refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");

    // Ballnose at Z=-6 (dz=1 < R=3): effective radius is sqrt(5) ~ 2.236 < 3.0 -> leaves uncut wall -> refused.
    let mid_ball = WallPass { moves: fill_rings(R_WALL - R_TOOL - leave, R_TOOL * 1.5, -6.0), leave, tool: ball };
    let err = contour_v2(&params(), inside(&round_walls(), &[mid_ball])).expect_err("ballnose partial fillet refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");
}

#[test]
fn cone_and_smaller_flat_clear_where_sure_and_refuse_otherwise() {
    let leave = 0.2;
    // 90-degree cone (cot=1, R=4): at Z=-9 (dz=4 >= R*cot), full R=4 clears the wall.
    let cone = WallTool::Cone { radius: 4.0, cot: 1.0 };
    let deep_cone = WallPass { moves: fill_rings(R_WALL - 4.0 - leave, 6.0, -9.0), leave, tool: cone };
    let path = contour_v2(&params(), inside(&round_walls(), &[deep_cone])).expect("deep cone clears");
    check_round_wall(&path, -5.0);

    // Same cone at Z=-5 (dz=0): effective radius is 0 -> refused.
    let tip_cone = WallPass { moves: fill_rings(R_WALL - 4.0 - leave, 6.0, -5.0), leave, tool: cone };
    let err = contour_v2(&params(), inside(&round_walls(), &[tip_cone])).expect_err("cone at tip refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");

    // Smaller flat end mill (R=2) clearing the whole pocket -> plans cleanly.
    let small = WallTool::Flat { radius: 2.0 };
    let full_small = WallPass { moves: fill_rings(R_WALL - 2.0 - leave, 3.0, -5.0), leave, tool: small };
    let path = contour_v2(&params(), inside(&round_walls(), &[full_small])).expect("smaller flat clears full pocket");
    check_round_wall(&path, -5.0);

    // Smaller flat end mill (R=2) cutting only a single narrow ring (4 mm wide < 6 mm contour tool) -> refused.
    let narrow = WallPass { moves: ring(R_WALL - 2.0 - leave, -5.0), leave, tool: small };
    let err = contour_v2(&params(), inside(&round_walls(), &[narrow])).expect_err("narrow slot refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");
}

#[test]
fn sharp_square_corner_after_larger_tool_is_refused() {
    let r_big = 4.0;
    let leave = 0.2;
    let sq = Region::square(40.0).expect("square");
    let big_room = sq.offset(-(r_big + leave)).expect("big room");
    let big_moves: Vec<Move> = big_room
        .loops()
        .iter()
        .flat_map(|l| {
            let pts = l.points();
            let mut b = PathBuilder::new(Point3::new(pts[0].x, pts[0].y, -5.0));
            for p in pts.iter().skip(1).chain(std::iter::once(&pts[0])) {
                b.push(MoveKind::Feed, Point3::new(p.x, p.y, -5.0), Some(500.0));
            }
            b.finish().moves
        })
        .collect();
    let pass = WallPass { moves: big_moves, leave, tool: WallTool::Flat { radius: r_big } };
    let err = contour_v2(&params(), inside(&sq, &[pass])).expect_err("sharp corner after larger tool must be refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");
}
