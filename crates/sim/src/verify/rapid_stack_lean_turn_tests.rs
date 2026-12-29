//! Tests of law (d7) on a turn that a machine can make in B either way round (#9729);
//! our own fixtures.

use super::*;

/// A turn in place at `(0, 0, z)` from the axis `from` to the axis `to`.
fn turn_at(z: f64, from: [f64; 3], to: [f64; 3]) -> Vec<Move> {
    let at = (0.0, 0.0, z);
    vec![go(MoveKind::Rapid, at, at, Some(from)), go(MoveKind::Rapid, at, at, Some(to))]
}

/// The unit axis at `deg` in B.
fn axis_b(deg: f64) -> [f64; 3] {
    [deg.to_radians().sin(), 0.0, deg.to_radians().cos()]
}

/// #9729: B 90 to B -90 (lead 0 and lag 0 on two opposite walls) is a half turn,
/// and neither way is shorter. The rim of the holder is at `z - 25` at the two
/// ends, over the block from Z 55. Under the tip its corner comes down to
/// `z - 44.7`, over the block from Z 74.7. An axis Z of 1e-9 is rounding, on each
/// side of the horizontal.
#[test]
fn a_half_turn_in_b_is_read_both_ways() {
    let t = tool(50.0);
    let named = |z: f64, from: [f64; 3], to: [f64; 3]| alone(turn_at(z, from, to), &t, Mode::Envelope, None);
    let (right, left) = ([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
    for z in [56.0, 60.0, 66.0] {
        assert_eq!(named(z, right, left), hit(1), "B90 to B-90 at Z{z}");
        assert_eq!(named(z, left, right), hit(1), "B-90 to B90 at Z{z}");
    }
    assert_eq!(named(80.0, right, left), vec![], "clear air each way");
    for e in [1e-9, -1e-9] {
        assert_eq!(named(56.0, [1.0, 0.0, e], [-1.0, 0.0, e]), hit(1), "an axis Z of {e}");
        assert_eq!(named(80.0, [1.0, 0.0, e], [-1.0, 0.0, e]), vec![], "an axis Z of {e} in clear air");
    }
    assert_eq!(named(60.0, right, axis_b(-89.0)), vec![], "179 degrees: one way only, over the block");
}

/// #9729: B 0 to B 180 goes through B 90 or through B -90. A wall that stands on
/// one side only is named, whichever side it is.
#[test]
fn a_half_turn_from_the_upright_meets_a_wall_on_each_side() {
    let named = |cut: &dyn Fn(Point2) -> bool| {
        let prior = grid(cut);
        alone(turn_at(45.0, axis_b(0.0), [0.0, 0.0, -1.0]), &tool(20.0), Mode::Boundary, Some(&prior))
    };
    assert_eq!(named(&|p| p.x < 25.0), hit(1), "a wall at +X");
    assert_eq!(named(&|p| p.x > -25.0), hit(1), "a wall at -X");
    assert_eq!(named(&|_| true), vec![], "no wall");
}

/// #9729: B 150 to B -60 is 210 degrees through B 0 and 150 degrees under the tip.
/// The long way passes the wall at +X, and the short way does not come near it
/// (its largest X is 27.2). Only the canonical walk can name this row.
#[test]
fn a_wall_on_the_way_through_b0_is_named_too() {
    let named = |cut: &dyn Fn(Point2) -> bool| {
        let prior = grid(cut);
        alone(turn_at(45.0, axis_b(150.0), axis_b(-60.0)), &tool(20.0), Mode::Boundary, Some(&prior))
    };
    assert_eq!(named(&|p| p.x < 29.0), hit(1), "a wall on the way through B0");
    assert_eq!(named(&|_| true), vec![], "no wall");
}

/// The unit axis at `deg` about X from the upright: A `deg` with B 0.
fn axis_a(deg: f64) -> [f64; 3] {
    [0.0, -deg.to_radians().sin(), deg.to_radians().cos()]
}

/// #9729: the half turn between two Y walls is about X. The letters are then A -90
/// and A 90, where B is any value: a Z or an X of rounding size puts it at 0, 90 or
/// 180. The heights are those of [`a_half_turn_in_b_is_read_both_ways`].
#[test]
fn a_half_turn_about_x_is_read_both_ways() {
    let t = tool(50.0);
    let named = |z: f64, from: [f64; 3], to: [f64; 3]| alone(turn_at(z, from, to), &t, Mode::Envelope, None);
    // The last row is one bit under a Y of 1: its canonical A is 1.2e-6 degrees off 90.
    let bit = 1.0 - f64::EPSILON / 2.0;
    let rows = [
        ([0.0, 1.0, 0.0], [0.0, -1.0, 0.0]),
        ([0.0, 1.0, 1e-9], [0.0, -1.0, 1e-9]),
        ([0.0, 1.0, -1e-9], [0.0, -1.0, -1e-9]),
        ([6e-17, 1.0, 0.0], [6e-17, -1.0, 0.0]),
        ([6e-17, 1.0, 0.0], [-6e-17, -1.0, 0.0]),
        ([1e-9, bit, 0.0], [1e-9, -bit, 0.0]),
    ];
    for (a, b) in rows {
        for (from, to) in [(a, b), (b, a)] {
            for z in [56.0, 60.0, 66.0] {
                assert_eq!(named(z, from, to), hit(1), "{from:?} to {to:?} at Z{z}");
            }
            assert_eq!(named(80.0, from, to), vec![], "{from:?} to {to:?} in clear air");
        }
    }
}

/// #9729: one degree on each side of the half turn about X, as in B. Under it the
/// turn goes one way only, over the block. From it on, the way under the tip is read.
#[test]
fn a_turn_about_x_is_read_both_ways_from_the_half_turn_on() {
    let t = tool(50.0);
    let named = |z: f64, from: f64, to: f64| {
        let about_x = alone(turn_at(z, axis_a(from), axis_a(to)), &t, Mode::Envelope, None);
        assert_eq!(about_x, alone(turn_at(z, axis_b(from), axis_b(to)), &t, Mode::Envelope, None), "{from} to {to} at Z{z}: as in B");
        about_x
    };
    for (from, to) in [(-90.0, 90.0), (90.0, -90.0), (-90.0, 91.0), (91.0, -90.0), (-91.0, 91.0), (-60.0, 121.0)] {
        assert_eq!(named(62.0, from, to), hit(1), "{from} to {to}");
        assert_eq!(named(90.0, from, to), vec![], "{from} to {to} in clear air");
    }
    for (from, to) in [(-90.0, 89.0), (89.0, -90.0), (-89.5, 89.5)] {
        assert_eq!(named(62.0, from, to), vec![], "{from} to {to}: one way only");
    }
}

/// #9729: 210 degrees about X over the tip and 150 degrees under it: a wall that only
/// the way over the tip meets is named, as [`a_wall_on_the_way_through_b0_is_named_too`].
#[test]
fn a_wall_on_the_way_over_the_tip_about_x_is_named_too() {
    let named = |cut: &dyn Fn(Point2) -> bool| {
        let prior = grid(cut);
        alone(turn_at(45.0, axis_a(150.0), axis_a(-60.0)), &tool(20.0), Mode::Boundary, Some(&prior))
    };
    assert_eq!(named(&|p| p.y > -29.0), hit(1), "a wall on the way through the upright");
    assert_eq!(named(&|_| true), vec![], "no wall");
}

/// #9729: the walls of an STL are not exactly vertical. A wall 20 mm high that is wider
/// at the bottom by one step of a 32-bit number at 15 mm has its axis 2.7e-6 degrees over
/// the horizontal. A program writes three decimals, so the turn is still B 90 to B -90. An
/// axis that the program writes as 89.997 is under a half turn, and goes one way only.
#[test]
fn a_half_turn_between_the_walls_of_an_stl_is_read_both_ways() {
    let t = tool(50.0);
    let named = |z: f64, from: [f64; 3], to: [f64; 3]| alone(turn_at(z, from, to), &t, Mode::Envelope, None);
    for off in [2.7e-6, 1e-4, 4.9e-4] {
        for z in [56.0, 60.0, 66.0] {
            assert_eq!(named(z, axis_b(90.0 - off), axis_b(off - 90.0)), hit(1), "B, {off} degrees off at Z{z}");
            assert_eq!(named(z, axis_a(90.0 - off), axis_a(off - 90.0)), hit(1), "about X, {off} degrees off at Z{z}");
        }
        assert_eq!(named(80.0, axis_b(90.0 - off), axis_b(off - 90.0)), vec![], "{off} degrees off in clear air");
    }
    assert_eq!(named(60.0, axis_b(89.997), axis_b(-89.997)), vec![], "one way only");
    assert_eq!(named(60.0, axis_a(89.997), axis_a(-89.997)), vec![], "one way only about X");
}

/// #9729: the text of a finding asks [`turns_two_ways`], which reads the pose that is held
/// coming in, and the limit of the law.
#[test]
fn a_rapid_that_can_turn_two_ways_is_told_from_the_others() {
    let at = |axis: Option<[f64; 3]>| go(MoveKind::Rapid, (0.0, 0.0, 60.0), (0.0, 0.0, 60.0), axis);
    let feed = |axis: Option<[f64; 3]>| Move { kind: MoveKind::Feed, ..at(axis) };
    let two = |moves: Vec<Move>| {
        let n = moves.len();
        let path = Toolpath::new(moves);
        (0..=n).filter(|i| turns_two_ways(&path, *i)).collect::<Vec<_>>()
    };
    let (right, left) = (Some(axis_b(90.0)), Some(axis_b(-90.0)));
    assert_eq!(two(vec![at(right), at(None), at(left), at(None)]), vec![2], "the pose is held up to the turn");
    assert_eq!(two(vec![at(Some(axis_a(-90.0))), at(Some(axis_a(90.0)))]), vec![1], "about X");
    assert_eq!(two(vec![at(right), feed(left)]), Vec::<usize>::new(), "a feed");
    assert_eq!(two(vec![at(right), at(Some(axis_b(-89.0)))]), Vec::<usize>::new(), "179 degrees");
    assert_eq!(two(vec![at(None), at(right)]), Vec::<usize>::new(), "from the upright");
    assert_eq!(two(vec![at(right), at(Some([f64::NAN; 3]))]), Vec::<usize>::new(), "no direction");
}
