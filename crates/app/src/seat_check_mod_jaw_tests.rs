//! Two boxes against each other, and the way out of steel in a jaw (#9966).
//! Provenance: our own cases; the figures are worked by hand.

use super::*;

const UP: Point3 = Point3 { x: 0.0, y: 0.0, z: 1.0 };

fn cube(at: Location) -> Solid {
    Solid::new(&at, Point3::new(-5.0, -5.0, -5.0), Point3::new(5.0, 5.0, 5.0))
}

/// The box from `lo` to `hi`, not turned.
fn plain(lo: [f64; 3], hi: [f64; 3]) -> Solid {
    Solid::new(&Location::default(), Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))
}

/// Two edges that cross with no face between them: only an edge direction
/// shows the gap.
#[test]
fn crossed_edges_are_read_by_their_own_direction() {
    let (s, c) = std::f64::consts::FRAC_PI_8.sin_cos();
    // One cube on its edge along X, one on its edge along Y, over it.
    let low = cube(Location { pos: Point3::ZERO, rot: [s, 0.0, 0.0, c] });
    let edge = 5.0 * std::f64::consts::SQRT_2;
    for (gap, want) in [(0.5, -0.5), (0.0, 0.0), (-0.5, 0.5)] {
        let high = cube(Location { pos: Point3::new(0.0, 0.0, 2.0 * edge + gap), rot: [0.0, s, 0.0, c] });
        assert!((high.depth_in(&low) - want).abs() < 1e-9, "{gap}: {}", high.depth_in(&low));
        assert!((low.depth_in(&high) - want).abs() < 1e-9, "{gap}: the other way round");
    }
}

/// A box that is all inside another one has the depth of the way out.
#[test]
fn a_box_all_inside_has_the_way_out() {
    let big = cube(Location::default());
    let small = plain([1.0, -1.0, -1.0], [3.0, 1.0, 1.0]);
    assert!((small.depth_in(&big) - 4.0).abs() < 1e-9, "{}", small.depth_in(&big));
    assert!((way_out(&small, &[big], UP) - 4.0).abs() < 1e-9);
}

/// Half in the insert and half in the body behind it: one box alone would come
/// out into the other one after 10.
#[test]
fn the_way_out_does_not_stop_in_the_next_box() {
    let jaw = [plain([-50.0, -60.0, 0.0], [50.0, -10.0, 40.0]), plain([-50.0, -10.0, 0.0], [50.0, 0.0, 40.0])];
    let deep = |steel: Solid| way_out(&steel, &jaw, UP);
    assert!((deep(plain([-5.0, -20.0, 0.0], [5.0, 0.0, 30.0])) - 20.0).abs() < 1e-9);
    // Low steel goes out over the face, not down through the base.
    assert!((deep(plain([-5.0, -8.0, 0.0], [5.0, 2.0, 3.0])) - 8.0).abs() < 1e-9);
}
