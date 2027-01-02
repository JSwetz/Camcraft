//! The tangent link between two rings of a flat Circular that start on any
//! two rays (#3325). The plain link (#5872) is a half circle, and it joins
//! opposite rays only. A start point and an exit point together can ask for
//! any two rays. This link leaves the first ring along its tangent, turns
//! the way of the cut, and lands on the next ring along its tangent at the
//! asked ray.
//!
//! Two arcs do it. The first is tangent to the first ring at its start, the
//! second is tangent to the next ring at its start, and the two are tangent
//! where they meet. Between concentric rings each of these circles lies
//! between the two rings, and one lies inside the other, so no two of them
//! cross. A link of more than one turn rides a circle half way between the
//! rings in the middle, so that its own turns stand apart. Such a link
//! crosses the asked ray one time before it lands. A lead-out from the outer
//! ring comes in along that ray, so the circle then stands half way between
//! the inner ring and the end of the lead-out.
//!
//! Provenance: our own construction over elementary circle tangency; no
//! vendor material consulted.

use std::f64::consts::{FRAC_PI_6, PI, TAU};

use crate::cl::PathBuilder;
use crate::geo2d::Point2;
use crate::plunge_law;
use crate::ring_zig::MIN_ARC_CHORD;

use super::super::levels::Motion;
use super::circular_flat::{CircularDisk, ExitLink};

/// The least gap of the two rings (mm). The link's arcs stand a quarter of
/// the gap apart at the least, which must stay over the verifier's 0.01 mm
/// chord tolerance: nearer circles read as one.
const MIN_GAP: f64 = 0.05;

/// The rounding of a gap read from two points (mm): a stepover of `MIN_GAP`
/// exactly has one answer on each ray.
const ROUND: f64 = 1e-9;

/// Rays this near (radians) are opposite: the plain half circle joins them.
const OPPOSITE: f64 = 1e-4;

/// The note of a lift to the ring of the exit ray that ends in a plunge into
/// stock: `circular_picks::reach` does not take that path.
pub(super) const LIFT_INTO_STOCK: &str = "exit point: the lift to the last ring would plunge into uncut stock";

/// Say [`LIFT_INTO_STOCK`] where the lift that stands in for a link to `e`
/// goes straight down into stock. Inside first, that ring is the finished
/// wall: no part of the cutter goes down in stock there. Outside first it is
/// an inner ring: a turn link that fails goes down there by the entry law, as
/// a plain link does, and the second way asks for a cleared core.
pub(super) fn note_plunge(b: &mut PathBuilder, disk: &CircularDisk, m: &Motion, e: Point2, z: f64) {
    if !m.over_stock(e) {
        return;
    }
    let centre = m.links.approach.center_cutting;
    let core = plunge_law::into_solid(b, e, z, m.top_z, m.tool_r());
    // Another tool enters a solid core by a helix or a ramp, or is refused.
    let down = if disk.inside_out {
        (centre || !core) && plunge_law::disc_into_solid(b, e, z, m.top_z, m.tool_r())
    } else {
        centre && core && disk.exit == ExitLink::Lift
    };
    if down {
        b.note_once(LIFT_INTO_STOCK);
    }
}

/// One arc of a link: its centre and its end. It turns the way of the cut.
pub(super) type Turn = (Point2, Point2);

/// The ray angle of `q` about `c`, and its distance.
fn polar(c: Point2, q: Point2) -> (f64, f64) {
    ((q.y - c.y).atan2(q.x - c.x), (q.x - c.x).hypot(q.y - c.y))
}

/// Do `at` and `e` stand on opposite rays of `c`?
pub(super) fn opposite(c: Point2, at: Point2, e: Point2) -> bool {
    let turn = (polar(c, e).0 - polar(c, at).0).rem_euclid(TAU);
    (turn - PI).abs() <= OPPOSITE
}

/// The arcs from `at` on one ring about `c` to `e` on the next, turning
/// `ccw`, in order. The link turns half a turn at the least: a shorter one
/// would bend more than the plain link does. `None` where no such link can
/// be posted: the rings are too near each other, or an arc is too short.
/// `lead` is the length of a lead-out from `e` toward `c` (0: none).
pub(super) fn arcs(c: Point2, at: Point2, e: Point2, ccw: bool, lead: f64) -> Option<Vec<Turn>> {
    let ((a0, r1), (a1, r2)) = (polar(c, at), polar(c, e));
    let (gap, sgn) = (r2 - r1, if ccw { 1.0 } else { -1.0 });
    if !gap.is_finite() || gap.abs() < MIN_GAP - ROUND {
        return None;
    }
    let mut turn = (sgn * (a1 - a0)).rem_euclid(TAU);
    if turn < PI {
        turn += TAU;
    }
    // Up to a little over one turn the two arcs meet. Past that their turns
    // near each other, and the circle in the middle keeps them apart.
    let hold = if turn > TAU + FRAC_PI_6 { turn - TAU } else { 0.0 };
    let (u, v) = ((a0.cos(), a0.sin()), (a1.cos(), a1.sin()));
    // The circles about centres that stand `s1` and `s2` off `c`, tangent to
    // the first ring at `at` and to the next one at `e`.
    let centres = |s1: f64, s2: f64| (Point2::new(c.x - s1 * u.0, c.y - s1 * u.1), Point2::new(c.x + s2 * v.0, c.y + s2 * v.1));
    let out = if hold > 0.0 {
        // The room between the inner ring and the end of a lead-out; one that
        // leaves no room is left to the crossing law.
        let room = if gap - lead >= MIN_GAP - ROUND { gap - lead } else { gap };
        let mid = r1 + 0.5 * room;
        // Each is a half circle from its ring to the circle `mid`.
        let (first, second) = centres(0.5 * (mid - r1), 0.5 * (r2 - mid));
        vec![
            (first, Point2::new(c.x - mid * u.0, c.y - mid * u.1)),
            (c, Point2::new(c.x - mid * v.0, c.y - mid * v.1)),
            (second, e),
        ]
    } else {
        // Both centres stand `shift` off `c`. The circles are tangent where
        // |shift (u + v)| = |2 shift - gap|, which gives this shift.
        let shift = gap / (2.0 * (1.0 - (0.5 * turn).cos()));
        let (first, second) = centres(shift, shift);
        let (dx, dy) = (second.x - first.x, second.y - first.y);
        let apart = dx.hypot(dy);
        if apart <= 1e-9 {
            return None;
        }
        // The smaller circle lies inside: they touch on the line of the
        // centres, on the side of the smaller one.
        let k = (r1 + shift) / apart * if 2.0 * shift > gap { 1.0 } else { -1.0 };
        vec![(first, Point2::new(first.x + k * dx, first.y + k * dy)), (second, e)]
    };
    let mut from = at;
    for &(_, to) in &out {
        let chord = (to.x - from.x).hypot(to.y - from.y);
        if !(chord.is_finite() && chord >= MIN_ARC_CHORD) {
            return None;
        }
        from = to;
    }
    Some(out)
}

/// The signed sweep of an arc about `o` from `from` to `to`.
fn sweep(o: Point2, from: Point2, to: Point2, ccw: bool) -> f64 {
    let d = polar(o, to).0 - polar(o, from).0;
    if ccw { d.rem_euclid(TAU) } else { -(-d).rem_euclid(TAU) }
}

/// The length of a link from `at`.
pub(super) fn length(at: Point2, arcs: &[Turn], ccw: bool) -> f64 {
    let (mut from, mut sum) = (at, 0.0);
    for &(o, to) in arcs {
        sum += polar(o, from).1 * sweep(o, from, to, ccw).abs();
        from = to;
    }
    sum
}

/// Points along a link from `at`, `step` apart at the most, its joints with
/// them.
pub(super) fn samples(at: Point2, arcs: &[Turn], ccw: bool, step: f64) -> Vec<Point2> {
    let mut out = vec![at];
    let mut from = at;
    for &(o, to) in arcs {
        let ((a, r), s) = (polar(o, from), sweep(o, from, to, ccw));
        let n = (r * s.abs() / step.max(1e-3)).ceil().clamp(16.0, 4096.0);
        out.extend((1..n as usize).map(|k| {
            let t = a + s * k as f64 / n;
            Point2::new(o.x + r * t.cos(), o.y + r * t.sin())
        }));
        out.push(to);
        from = to;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each link is tangent at its ends and at its joints, turns half a turn
    /// at the least, and stays between the two rings.
    #[test]
    fn a_link_to_any_ray_is_tangent_and_stays_between_the_rings() {
        let c = Point2::new(2.0, -1.0);
        let on = |deg: f64, r: f64| {
            let t = deg.to_radians();
            Point2::new(c.x + r * t.cos(), c.y + r * t.sin())
        };
        let mut links = 0;
        for (r1, r2, lead) in [(5.0, 7.0, 0.0), (5.0, 7.0, 1.5), (3.0, 1.0, 0.0), (1.2, 0.2, 0.0), (40.0, 40.4, 0.0)] {
            for ccw in [true, false] {
                for k in 0..360 {
                    let (at, e) = (on(33.0, r1), on(33.0 + f64::from(k), r2));
                    if opposite(c, at, e) {
                        assert_eq!(k, 180);
                        continue;
                    }
                    let Some(link) = arcs(c, at, e, ccw, lead) else { panic!("no link {r1} {r2} {k}") };
                    links += 1;
                    // The way of travel at `q` on the circle about `o`.
                    let way = |o: Point2, q: Point2| {
                        let (x, y) = (q.x - o.x, q.y - o.y);
                        let l = x.hypot(y) * if ccw { 1.0 } else { -1.0 };
                        (-y / l, x / l)
                    };
                    let (mut from, mut along, mut sum) = (at, way(c, at), 0.0);
                    for &(o, to) in &link {
                        let w = way(o, from);
                        assert!((w.0 - along.0).hypot(w.1 - along.1) < 1e-6, "{r1} {r2} {k} {ccw}: a corner at {from:?}");
                        let ((t0, r), (t1, r_end)) = (polar(o, from), polar(o, to));
                        assert!((r - r_end).abs() < 1e-9, "{r1} {r2} {k}: not one circle: {r} {r_end}");
                        let sweep = (if ccw { t1 - t0 } else { t0 - t1 }).rem_euclid(TAU);
                        for i in 0..=64 {
                            let t = t0 + if ccw { 1.0 } else { -1.0 } * sweep * f64::from(i) / 64.0;
                            let rho = polar(c, Point2::new(o.x + r * t.cos(), o.y + r * t.sin())).1;
                            assert!(rho >= r1.min(r2) - 1e-9 && rho <= r1.max(r2) + 1e-9, "{r1} {r2} {k}: leaves the band at {rho}");
                        }
                        sum += sweep;
                        (from, along) = (to, way(o, to));
                    }
                    let end = way(c, e);
                    assert!((end.0 - along.0).hypot(end.1 - along.1) < 1e-6, "{r1} {r2} {k}: a corner on the ring");
                    // The link turns by the angle between the rays, half a turn at the least.
                    let ask = f64::from(if ccw { k } else { (360 - k) % 360 }).to_radians();
                    let ask = if ask < PI { ask + TAU } else { ask };
                    assert!((sum - ask).abs() < 1e-6, "{r1} {r2} {k} {ccw}: turns {sum}, not {ask}");
                }
            }
        }
        assert_eq!(links, 5 * 2 * 359);
    }

    /// Rings too near each other, and points that are not finite, have no
    /// link: the caller lifts. Rings as near as the limit have one on each ray.
    #[test]
    fn rings_too_near_have_no_link() {
        let c = Point2::new(0.0, 0.0);
        let at = Point2::new(5.0, 0.0);
        assert!(arcs(c, at, Point2::new(0.0, 5.01), true, 0.0).is_none());
        assert!(arcs(c, at, Point2::new(f64::NAN, 7.0), true, 0.0).is_none());
        for k in (1..512).filter(|k| *k != 256) {
            let t = TAU * f64::from(k) / 512.0;
            let e = Point2::new((5.0 + MIN_GAP) * t.cos(), (5.0 + MIN_GAP) * t.sin());
            assert!(arcs(c, at, e, true, 0.0).is_some(), "ray {k}");
        }
    }
}
