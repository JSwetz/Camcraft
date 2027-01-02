//! #10155: what still stands over R after the program ahead, by hand-made
//! cuts about the spindle (our own fixtures; no vendor material).

use super::*;
use crate::cl::Move;
use crate::geometry::Point3;

/// A closed revolve of the meridian polygon `m`, 64 ways.
fn revolve(m: &[(f64, f64)]) -> Vec<Triangle> {
    let v = |j: usize, r: f64, z: f64| {
        let th = std::f64::consts::TAU * j as f64 / 64.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut f = Vec::new();
    for w in m.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..64 {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra > 1e-12 {
                f.push(Triangle::new(a1, a2, b2));
            }
            if rb > 1e-12 {
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

fn block(half: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    crate::geometry::cube(Point3::new(-half, -half, z0), Point3::new(half, half, z1)).facets.to_vec()
}

/// A bar r10 from Z-20 to Z20.
fn bar() -> Vec<Triangle> {
    revolve(&[(0.0, -20.0), (10.0, -20.0), (10.0, 20.0), (0.0, 20.0)])
}

/// The cup of the issue: skin r30, bore r20 to Z-20, rim at Z0.
fn cup() -> Vec<Triangle> {
    revolve(&[(0.0, -40.0), (30.0, -40.0), (30.0, 0.0), (20.0, 0.0), (20.0, -20.0), (0.0, -20.0)])
}

fn feed(a: (f64, f64), b: (f64, f64)) -> Move {
    let p = |(r, z): (f64, f64)| Point3::new(r, 0.0, z);
    Move::new(MoveKind::Feed, p(a), p(b), Some(100.0))
}

const NOSE: f64 = 0.8;

fn turned(faces: bool, moves: Vec<Move>) -> TurnedAhead {
    TurnedAhead { nose: NOSE, band: 0.0, faces, edge: 0.0, moves }
}

/// One Facing pass from `from` to `to` (radii) that leaves the end at `z`.
fn face(from: f64, to: f64, z: f64) -> TurnedAhead {
    turned(true, vec![feed((from, z + NOSE), (to, z + NOSE))])
}

fn over(part: &[Triangle], stock: Option<&[Triangle]>, turned: &[TurnedAhead], drills: &[DrillAhead], r: f64) -> Option<f64> {
    top_over(&Standing { part, stock, drills, turned, margin: 0.01 }, r)
}

fn near(a: Option<f64>, b: f64) -> bool {
    a.is_some_and(|a| (a - b).abs() < 1e-6)
}

#[test]
fn stock_over_r_stands_at_any_radius_and_r_on_the_top_is_clear() {
    let (bar, cup) = (bar(), cup());
    assert!(near(over(&cup, Some(&cup), &[], &[], -18.0), 0.0), "the rim");
    assert!(near(over(&cup, None, &[], &[], -18.0), 0.0), "no stock: the part is it");
    assert_eq!(over(&cup, Some(&cup), &[], &[], 0.0), None, "R on the rim");
    assert_eq!(over(&bar, Some(&bar), &[], &[], 20.0), None);
    assert!(near(over(&bar, Some(&bar), &[], &[], 19.99), 20.0));
    // A bore in the stock only does not hide the part, nor the reverse.
    let long = revolve(&[(0.0, -20.0), (12.0, -20.0), (12.0, 22.0), (0.0, 22.0)]);
    assert!(near(over(&bar, Some(&long), &[], &[], 21.0), 22.0));
    assert!(near(over(&long, Some(&bar), &[], &[], 21.0), 22.0));
}

/// R on the inner face of a stock whose collar the passes ahead took off:
/// the face under R is not over it. A collar with one pass less stands.
#[test]
fn r_on_a_face_that_stood_inside_a_turned_off_collar_is_clear() {
    let part = bar();
    let raw = revolve(&[(0.0, -20.0), (15.0, -20.0), (15.0, 22.0), (10.5, 22.0), (10.5, 20.0), (0.0, 20.0)]);
    let passes = |to: usize| [turned(false, (0..=to).map(|k| 15.0 - 0.5 * k as f64).map(|r| feed((r + NOSE, 23.0), (r + NOSE, -10.0))).collect())];
    assert_eq!(over(&part, Some(&raw), &passes(9), &[], 20.0), None);
    assert!(over(&part, Some(&raw), &passes(7), &[], 20.0).is_some(), "a ring from r10.5 to r11.5 stands");
    assert!(over(&part, Some(&raw), &passes(9), &[], 19.99).is_some(), "the end itself is over a lower R");
}

/// One outside ride takes a collar deeper than its nose with its cutting
/// edge, where it goes by and as far out as the edge is long.
#[test]
fn one_outside_ride_takes_the_collar_that_its_edge_reaches() {
    let part = bar();
    let raw = |r: f64| revolve(&[(0.0, -20.0), (r, -20.0), (r, 25.0), (12.0, 25.0), (12.0, 20.0), (0.0, 20.0)]);
    let ride = |edge: f64, from: f64| [TurnedAhead { edge, ..turned(false, vec![feed((10.8, from), (10.8, -10.0))]) }];
    assert_eq!(over(&part, Some(&raw(15.0)), &ride(8.0, 25.85), &[], 21.0), None);
    assert!(near(over(&part, Some(&raw(15.0)), &ride(0.0, 25.85), &[], 21.0), 25.0), "a tool that states no edge");
    assert!(near(over(&part, Some(&raw(19.0)), &ride(8.0, 25.85), &[], 21.0), 25.0), "a ring out of the edge's reach stands");
    assert!(near(over(&part, Some(&raw(15.0)), &ride(8.0, 23.0), &[], 21.0), 25.0), "the ride starts under the rim");
    let lead = [TurnedAhead { edge: 8.0, ..turned(false, vec![feed((16.0, 22.0), (10.8, 22.0))]) }];
    assert!(near(over(&part, Some(&raw(15.0)), &lead, &[], 21.0), 25.0), "a radial lead takes its own kerf");
}

/// One bite 5 mm deep, far over two noses: what is over a full face came
/// off. A box stock comes off only when the pass reaches its corner.
#[test]
fn a_full_facing_credits_what_was_over_it_and_a_short_one_does_not() {
    let part = bar();
    let round = revolve(&[(0.0, -20.0), (12.0, -20.0), (12.0, 25.0), (0.0, 25.0)]);
    let square = block(12.0, -20.0, 25.0);
    assert_eq!(over(&part, Some(&round), &[face(13.0, 0.0, 20.0)], &[], 21.0), None);
    assert_eq!(over(&part, Some(&square), &[face(18.0, 0.0, 20.0)], &[], 21.0), None);
    assert!(near(over(&part, Some(&square), &[face(13.0, 0.0, 20.0)], &[], 21.0), 25.0), "the corners stand to r 16.97");
    assert!(near(over(&part, Some(&round), &[face(13.0, 3.0, 20.0)], &[], 21.0), 25.0), "a pip stands at the axis");
    assert!(near(over(&part, Some(&round), &[face(10.0, 0.0, 20.0)], &[], 21.0), 25.0), "a ring stands at the skin");
    // The faced end itself is over a lower R.
    let low = over(&part, Some(&round), &[face(13.0, 0.0, 20.0)], &[], 19.5).expect("the faced end stands over R");
    assert!((low - 20.0).abs() < 0.06, "{low}");
}

/// The same cut by a kind that is not a Facing, and by a blade, takes its
/// own kerf only.
#[test]
fn a_cut_to_the_axis_that_is_no_facing_does_not_credit_the_end_over_it() {
    let part = bar();
    let round = revolve(&[(0.0, -20.0), (12.0, -20.0), (12.0, 25.0), (0.0, 25.0)]);
    let cut = vec![feed((13.0, 20.8), (0.0, 20.8))];
    assert!(near(over(&part, Some(&round), &[turned(false, cut.clone())], &[], 21.0), 25.0));
    let blade = TurnedAhead { nose: 0.0, band: 1.5, faces: true, edge: 0.0, moves: cut };
    assert!(near(over(&part, Some(&round), &[blade], &[], 21.0), 25.0));
}

/// The passes of a boring bar along the axis, from r20 out: through the
/// skin the rim is gone, short of it a ring stands.
#[test]
fn a_rim_that_is_bored_away_is_gone_and_a_ring_of_it_stands() {
    let cup = cup();
    let bored = |to: f64| {
        let n = ((to - 20.0) / 1.0).ceil() as usize;
        let moves = (0..=n).map(|k| 20.0 + (to - 20.0) * k as f64 / n as f64).map(|r| feed((r - NOSE, 2.0), (r - NOSE, -19.0))).collect();
        turned(false, moves)
    };
    assert_eq!(over(&cup, Some(&cup), &[bored(30.5)], &[], -18.0), None);
    assert!(near(over(&cup, Some(&cup), &[bored(28.0)], &[], -18.0), 0.0));
    assert!(near(over(&cup, Some(&cup), &[bored(29.9)], &[], -18.0), 0.0), "a wall of 0.1 mm is a wall");
}

/// Face, OD rough, centre drill: each is credited for itself, on either
/// side of the axis.
#[test]
fn an_od_rough_and_a_centre_drill_ahead_do_not_undo_the_facing() {
    let part = bar();
    let round = revolve(&[(0.0, -20.0), (12.0, -20.0), (12.0, 22.0), (0.0, 22.0)]);
    let ahead = [face(13.0, 0.0, 20.0), turned(false, vec![feed((-11.8, 23.0), (-11.8, -10.0))])];
    let centre = [DrillAhead { radius: 1.5, cone: Some(0.6), moves: vec![feed((0.0, 21.0), (0.0, 17.0))] }];
    assert_eq!(over(&part, Some(&round), &ahead, &centre, 21.0), None);
    assert!(near(over(&part, Some(&round), &ahead[1..], &centre, 21.0), 22.0), "with no Facing the core stands");
}

/// A pilot credits its hole and its point's cone, no more.
#[test]
fn a_wide_pilot_takes_a_thin_boss_and_a_narrow_one_leaves_it() {
    let boss = revolve(&[(0.0, -20.0), (10.0, -20.0), (10.0, 0.0), (3.0, 0.0), (3.0, 5.0), (0.0, 5.0)]);
    let drill = |radius: f64| [DrillAhead { radius, cone: Some(0.6), moves: vec![feed((0.0, 8.0), (0.0, -10.0))] }];
    assert_eq!(over(&boss, None, &[], &drill(3.2), 1.0), None);
    assert!(near(over(&boss, None, &[], &drill(2.0), 1.0), 5.0));
}

#[test]
fn a_body_that_cannot_be_read_stands_whole() {
    let mut torn = bar();
    torn.push(Triangle::new(Point3::new(f64::NAN, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0)));
    assert!(near(over(&bar(), Some(&torn), &[face(13.0, 0.0, 10.0)], &[], 15.0), 20.0));
    // A flat strip has no axis of revolution: no credit, the raw top stands.
    let flat = vec![Triangle::new(Point3::new(0.0, 0.0, 0.0), Point3::new(5.0, 0.0, 0.0), Point3::new(0.0, 0.0, 9.0))];
    assert!(near(over(&flat, None, &[face(13.0, 0.0, 1.0)], &[], 2.0), 9.0));
    assert_eq!(over(&flat, None, &[], &[], 9.0), None);
    assert!(over(&bar(), None, &[], &[], f64::NAN).is_some(), "an R that is no number is never clear");
}

/// The swept capsule at a station: on a slope, on the flat and past its end.
#[test]
fn the_radii_of_a_kerf_are_its_capsule() {
    let k = |p, q| Kerf { p, q, reach: 1.0, edge: 0.0, faces: false };
    let is = |a: Option<(f64, f64)>, b: (f64, f64)| a.is_some_and(|a| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
    assert!(is(k((0.0, 2.0), (0.0, 8.0)).radii(0.0), (1.0, 9.0)), "radial, at its centre line");
    assert!(is(k((0.0, 5.0), (10.0, 5.0)).radii(5.0), (4.0, 6.0)), "axial, between its ends");
    let half = std::f64::consts::SQRT_2;
    assert!(is(k((0.0, 0.0), (10.0, 10.0)).radii(5.0), (5.0 - half, 5.0 + half)), "a slope of 45 degrees");
    assert!(is(k((0.0, -3.0), (0.0, 8.0)).radii(0.0), (0.0, 9.0)), "over the axis");
    assert!(is(k((0.0, -8.0), (0.0, -3.0)).radii(0.0), (2.0, 9.0)), "on the far side");
    assert_eq!(k((0.0, 2.0), (0.0, 8.0)).radii(1.5), None);
}
