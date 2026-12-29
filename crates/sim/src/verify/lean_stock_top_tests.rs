//! Unit tests for `lean_stock_top`: padding bounds, letter-rate bound,
//! `max_abs_cos`, and depth-cap fail-closed invariants.

use super::{Atom, MAX_TURN_DEPTH, Prof, SolidIndex, hits_padded, max_abs_cos, turn_rect_hits};
use crate::geometry::{Point3, Triangle};

fn box_facets(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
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

#[test]
fn non_finite_pad_fails_closed() {
    let facets = box_facets([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    let mut index = SolidIndex::build(&facets).expect("solid index");
    let atom = [Atom { z0: 10.0, z1: 20.0, prof: Prof::Flat(5.0), seat: false, cap: false }];
    let far = Point3::new(100.0, 100.0, 100.0);
    let axis = [0.0, 0.0, 1.0];
    assert!(!hits_padded(&mut index, far, far, axis, &atom, 1e-3, 0.0), "control far away is clear");
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        assert!(hits_padded(&mut index, far, far, axis, &atom, 1e-3, bad), "bad pad {bad} must fail closed");
    }
}

/// Kills `lean:307` (no padding below bottom end) and `lean:313` (padding short
/// at top end): expanding `[z0, z1] = [10, 20]` by `pad = 2.0` must cover both
/// `[8, 10)` below the bottom and `(20, 22]` above the top.
#[test]
fn hits_padded_expands_both_top_and_bottom_axial_ends() {
    let atom = [Atom { z0: 10.0, z1: 20.0, prof: Prof::Flat(5.0), seat: false, cap: false }];
    let tip = Point3::new(0.0, 0.0, 0.0);
    let axis = [0.0, 0.0, 1.0];

    let below = box_facets([-1.0, -1.0, 8.5], [1.0, 1.0, 9.5]);
    let mut idx_below = SolidIndex::build(&below).expect("below index");
    assert!(!hits_padded(&mut idx_below, tip, tip, axis, &atom, 1e-3, 0.0), "unpadded clears box below z0");
    assert!(hits_padded(&mut idx_below, tip, tip, axis, &atom, 1e-3, 2.0), "padded must cover z0 - pad");

    let above = box_facets([-1.0, -1.0, 20.5], [1.0, 1.0, 21.5]);
    let mut idx_above = SolidIndex::build(&above).expect("above index");
    assert!(!hits_padded(&mut idx_above, tip, tip, axis, &atom, 1e-3, 0.0), "unpadded clears box above z1");
    assert!(hits_padded(&mut idx_above, tip, tip, axis, &atom, 1e-3, 2.0), "padded must cover z1 + pad");
}

/// Kills `lean:265` (`max_abs_cos` ignoring a multiple of 180 inside the span).
#[test]
fn max_abs_cos_includes_interior_multiples_of_180() {
    assert_eq!(max_abs_cos(-90.0, 90.0), 1.0, "0 deg is inside [-90, 90]");
    assert_eq!(max_abs_cos(170.0, 190.0), 1.0, "180 deg is inside [170, 190]");
    assert_eq!(max_abs_cos(-190.0, -170.0), 1.0, "-180 deg is inside [-190, -170]");
    assert!((max_abs_cos(30.0, 60.0) - 30.0_f64.to_radians().cos()).abs() < 1e-12);
}

/// Kills `lean:231` (letter-rate bound dropped) and `lean:254` (depth cap fails
/// open): on `[-10, -10, 0] -> [10, 10, 0]`, the letter-rate bound is 20 deg
/// (`0.3491 rad`) while each end-pose angle to `am = +Z` is only `14.11 deg`
/// (`0.2462 rad`). With `swing_arm = 40`, `bound * 40 = 13.96 mm` vs
/// `end * 40 = 9.85 mm`. A box placed 12 mm outside the cylinder hits only the
/// letter-rate enclosure and MUST fail closed at `MAX_TURN_DEPTH`.
#[test]
fn letter_rate_bound_exceeds_end_angles_and_depth_cap_fails_closed() {
    let atom = [Atom { z0: 15.0, z1: 35.0, prof: Prof::Flat(5.0), seat: false, cap: false }];
    let tip = Point3::new(0.0, 0.0, 0.0);
    let la = [-10.0, -10.0, 0.0];
    let lb = [10.0, 10.0, 0.0];
    // Cylinder radius 5 at x = 0; box at x in [17.0, 19.0] has 12.0 mm radial gap:
    // > 9.85 mm (end-pose angle pad) and < 13.96 mm (letter-rate bound pad).
    let gap_box = box_facets([17.0, -1.0, 20.0], [19.0, 1.0, 30.0]);
    let mut index = SolidIndex::build(&gap_box).expect("gap box");
    assert!(
        turn_rect_hits(&mut index, (tip, tip), (la, lb), &atom, 1e-3, 0.0, 40.0, 0.0, 1.0, MAX_TURN_DEPTH),
        "letter-rate bound and depth cap must fail closed when bound pad reaches the box"
    );
    // Control: a box at x in [21.0, 23.0] (16.0 mm gap > 13.96 mm) clears even at MAX_TURN_DEPTH.
    let clear_box = box_facets([21.0, -1.0, 20.0], [23.0, 1.0, 30.0]);
    let mut clear_idx = SolidIndex::build(&clear_box).expect("clear box");
    assert!(
        !turn_rect_hits(&mut clear_idx, (tip, tip), (la, lb), &atom, 1e-3, 0.0, 40.0, 0.0, 1.0, MAX_TURN_DEPTH),
        "box outside letter-rate pad clears"
    );
}
