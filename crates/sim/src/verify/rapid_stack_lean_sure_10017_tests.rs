//! #10017: what the proof of [`Upright::sure`] stands on. Each band that it reads holds the real
//! band at each place of the rapid, and an upright cut clears a line only with all that is half a
//! cell round it. Our own synthetic rapids; no vendor material consulted.

use super::*;
use crate::cl::{MoveKind, angles_to_axis};
use crate::geometry::Point3;
use crate::tools::ToolGeom;
use crate::verify::types::Mode;

const TOOL: ToolGeom =
    ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 25.0, holder_len: 40.0 };

fn b(deg: f64) -> [f64; 3] {
    angles_to_axis([0.0, deg, 0.0]).expect("axis")
}

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64), axis: [f64; 3]) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis: Some(axis) }
}

fn context() -> VerifyContext<'static> {
    VerifyContext { tool: &TOOL, mode: Mode::Boundary, stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() }
}

/// The farthest (mm) that the band `real` at the tip `tip` and the axis `a` stands past what
/// `swept` has on the lines through it, each line moved flat by `half` in eight ways.
fn past(swept: &[Swept], (above, r, len): Band, tip: Point3, a: [f64; 3], half: f64) -> f64 {
    let mut worst = 0.0f64;
    let (u, v) = ([a[2], 0.0, -a[0]], [0.0, 1.0, 0.0]);
    for (i, j) in (0..=8).flat_map(|i| (0..24).map(move |j| (i, j))) {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(j) / 24.0).sin_cos();
        let s = above + len * f64::from(i) / 8.0;
        let at = |k: usize| s * a[k] + r * (cos * u[k] + sin * v[k]);
        let p = Point3::new(tip.x + at(0), tip.y + at(1), tip.z + at(2));
        for way in 0..8 {
            let (dy, dx) = (std::f64::consts::TAU * f64::from(way) / 8.0).sin_cos();
            let q = Point2::new(p.x + half * dx, p.y + half * dy);
            // How far the nearest band is from the point on this line.
            let gap = swept.iter().filter_map(|s| s.span(q)).map(|(lo, hi)| (lo - p.z).max(p.z - hi).max(0.0)).fold(f64::INFINITY, f64::min);
            worst = worst.max(gap);
        }
    }
    worst
}

fn swept_of(moves: &[Move], at: usize, bands: &[Band], half: f64) -> Vec<Swept> {
    let (path, cx) = (Toolpath::new(moves.to_vec()), context());
    let poses = midpose::poses(&path);
    let stock = StandingStock { solid: None, outline: None, facets: None, prior: None };
    let upright = Upright::new(&path, &poses, &cx, &[], bands, &stock);
    upright.swept(&moves[at], poses[at], half).expect("the bands")
}

/// A turn is read at poses up to 0.5 mm apart at the far end of the holder. Between two of them
/// the rim stands off both. Without the growth of half that travel it is not held.
#[test]
fn the_bands_of_a_turn_hold_the_holder_between_two_poses() {
    let holder = (40.0, 25.0, 40.0);
    let at = (0.0, 0.0, 10.0);
    let moves = [go(MoveKind::Rapid, at, at, b(20.0)), go(MoveKind::Rapid, at, at, b(24.0))];
    let swept = swept_of(&moves, 1, &[holder], 0.0);
    let tip = Point3::new(at.0, at.1, at.2);
    let worst = (0..=400).map(|k| past(&swept, holder, tip, b(20.0 + 4.0 * f64::from(k) / 400.0), 0.0)).fold(0.0, f64::max);
    assert!(worst <= 1e-6, "{worst} mm of the holder is past the bands");
}

/// A held rapid is the exact sweep of its bands, grown by half a cell: it holds the band at each
/// place, moved flat by that half cell. Three places of the travel do not show it.
#[test]
fn the_bands_of_a_held_rapid_hold_the_holder_at_each_place() {
    let holder = (40.0, 25.0, 40.0);
    for lean in [15.0, 45.0, 80.0] {
        let moves = [go(MoveKind::Rapid, (0.0, 0.0, 10.0), (0.0, 0.0, 10.0), b(lean)), go(MoveKind::Rapid, (0.0, 0.0, 10.0), (30.0, 40.0, 25.0), b(lean))];
        let swept = swept_of(&moves, 1, &[holder], 0.25);
        let place = |t: f64| Point3::new(30.0 * t, 40.0 * t, 10.0 + 15.0 * t);
        let worst = (0..=60).map(|k| past(&swept, holder, place(f64::from(k) / 60.0), b(lean), 0.25)).fold(0.0, f64::max);
        assert!(worst <= 1e-6, "{lean} degrees: {worst} mm of the holder is past the bands");
    }
}

/// An upright slot of radius 5 along X. A line nearer to its wall than half a cell has metal
/// beside it, so the slot does not clear its column.
#[test]
fn an_upright_slot_clears_a_line_only_with_the_half_cell_round_it() {
    let path = Toolpath::new(vec![go(MoveKind::Feed, (-20.0, 0.0, 4.0), (20.0, 0.0, 4.0), [0.0, 0.0, 1.0])]);
    let cx = context();
    let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]);
    let top = |y: f64| surface_round(&rest, Point2::new(0.0, y), 1, 0.3);
    assert_eq!((top(4.69), top(-4.69)), (4.0, 4.0), "0.31 mm from the wall");
    assert_eq!((top(4.71), top(-4.71)), (30.0, 30.0), "0.29 mm from the wall");
}
