//! The user's start and exit points on the flat Circular (#3325, the
//! Circular slice of #1448). A pick is a wish read as a ray from the
//! circle's centre: it never moves a ring and never replaces a check.
//!
//! - **Start:** the first ring of the pass order starts on the start ray.
//!   Each next ring starts on the opposite ray, as the tangent links
//!   between rings need (#5872).
//! - **Exit:** the last ring starts and ends on the exit ray, so it cuts
//!   one turn and no part of it two times. With an exit alone the whole
//!   ring plan turns until its last ring stands on that ray. With both
//!   points the last ring of the last level is seated on the exit ray, and
//!   the link to it turns on to that ray (`circular_turn`). A circle of one
//!   ring closes its turn on the start ray, and the tool then crosses the
//!   cleared middle to the exit ray.
//! - **Judged here:** [`reach`] reads each path that has an exit point with
//!   the verifier's own crossing law. Where two feeds cross, it asks for the
//!   second way: the last ring is entered from a lift, and one ring alone is
//!   left along a bow inside it. Where that crosses too (a lead-out over the
//!   ring beside the last one), the exit point is refused by name. A job that
//!   is refused without the exit point too keeps its own reason.
//!
//! A ray is seated on the cutter-centre disk's own vertex grid (512 steps
//! of a turn), so every ring vertex stays a vertex of the disk that
//! certifies the dives and links. What a pick cannot keep is refused by
//! name: a point that is not finite, one at the centre (no direction), one
//! outside the circle, and any pick on a vault Circular (its rings are cut
//! one by one; a pick there is a later slice). No pick is the old path,
//! byte for byte.
//!
//! Provenance: first principles - polar angle about a centre and the arc of
//! a circle; the chosen entry and exit position is the common vocabulary of
//! published CAM practice. No vendor material consulted.

use std::f64::consts::PI;

use crate::cl::Toolpath;
use crate::geo2d::Point2;
use crate::ring_zig::MIN_ARC_CHORD;
use crate::verify::verify_crossed_pairs;

use super::super::arcs::{ARC_FIT_TOL, Seg};
use super::super::Lead;
use super::super::face::GenError;
use super::circular_turn::LIFT_INTO_STOCK;
use super::{CircularParams, RING_MAX_CHORDS, ring_chords, ring_loop, ring_walk};

/// The note of a pick whose Z the Circular does not read.
pub const CIRCULAR_PICK_Z_UNREAD: &str =
    "start / exit point: the Circular reads the X and Y of a pick as a ray from the circle's centre, so the pick's Z is not read";

/// Room for a pick that stands on the circle's rim or its centre (mm).
const EDGE: f64 = 1e-6;

/// The user's picks of one Circular, in the operation's XY.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CircularPicks {
    pub start: Option<Point2>,
    pub exit: Option<Point2>,
    /// A pick stated a Z, which this kind does not read.
    pub z_unread: bool,
}

impl CircularPicks {
    /// No pick of either role.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.exit.is_none()
    }
}

/// The picks as steps of the disk's vertex grid.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Seat {
    start: Option<usize>,
    exit: Option<usize>,
    /// The second way to the exit ray: enter the exit ring from a lift, not
    /// by a link in the plane; leave a ring that is alone along a bow.
    pub second: bool,
}

/// The rings of the flat walk, and the last ring's variant that ends on
/// the exit ray (`None` when no exit pick changes the last ring).
pub(super) struct Rings {
    pub passes: Vec<Vec<Point2>>,
    pub runs: Vec<Vec<Seg>>,
    exit: Option<(Vec<Point2>, Vec<Seg>)>,
}

impl Rings {
    /// Is there a last-level variant?
    pub fn has_exit(&self) -> bool {
        self.exit.is_some()
    }

    /// The passes and runs of one level: the exit variant on the last one.
    pub fn level(&self, last_level: bool) -> (Vec<Vec<Point2>>, Vec<Vec<Seg>>) {
        let (mut passes, mut runs) = (self.passes.clone(), self.runs.clone());
        if let (true, Some((poly, segs)), Some(pass), Some(run)) = (last_level, &self.exit, passes.last_mut(), runs.last_mut()) {
            *pass = poly.clone();
            *run = segs.clone();
        }
        (passes, runs)
    }
}

/// Seat the picks, or refuse them by name.
///
/// # Errors
/// A pick on a vault Circular, a point that is not finite, at the centre,
/// or outside the circle.
pub(super) fn plan(p: &CircularParams, picks: &CircularPicks) -> Result<Seat, GenError> {
    if picks.is_empty() {
        return Ok(Seat::default());
    }
    if p.vault {
        return Err(GenError::Invalid(
            "Circular: a start or exit point is not taken on a vault Circular yet - its rings are cut one by one; clear it on this operation".into(),
        ));
    }
    let one = |q: Option<Point2>, word: &str| q.map(|q| seat_of(p, q, word)).transpose();
    Ok(Seat { start: one(picks.start, "start")?, exit: one(picks.exit, "exit")?, ..Seat::default() })
}

/// Plan the path by `run`, and hold an exit point to the verifier's law (a)
/// before the post does: no two feeds cross at one depth.
///
/// # Errors
/// The planner's refusals, and an exit point that the path cannot reach.
pub(super) fn reach(
    p: &CircularParams,
    picks: &CircularPicks,
    seat: &Seat,
    run: impl Fn(&Seat) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    let first = run(seat);
    let Some(q) = picks.exit else { return first };
    // The law the post is held by, at the tolerance the verifier reads it.
    let clear = |t: &Toolpath| verify_crossed_pairs(t, ARC_FIT_TOL).is_empty();
    // A lift that ends in a plunge into the stock, on the finished wall, is no
    // way to the exit point.
    let plunges = |t: &Toolpath| t.notes.iter().any(|n| n == LIFT_INTO_STOCK);
    if matches!(&first, Ok(t) if clear(t) && !plunges(t)) || matches!(first, Err(GenError::Cancelled)) {
        return first;
    }
    // An exit alone turns the whole ring plan: it has no second way.
    if seat.start.is_some()
        && let Ok(t) = run(&Seat { second: true, ..*seat })
        && clear(&t)
        && !plunges(&t)
    {
        return Ok(t);
    }
    // A job that is refused without the exit point too is not its fault, and
    // clearing it helps only where the start point stands alone.
    let help = match run(&Seat { exit: None, ..*seat }) {
        Err(why) => return Err(why),
        Ok(t) if clear(&t) => "or clear the exit point",
        Ok(_) => "or clear the exit point and the start point",
    };
    let named = |why: &str| {
        GenError::Invalid(format!("Circular: the exit point ({:.3}, {:.3}) cannot be reached - {why}, {help}", q.x, q.y))
    };
    Err(match first {
        Ok(t) if clear(&t) => named(
            "no link in the plane to the last ring clears the cuts of this level, and a lift would plunge \
             into uncut stock on the wall; move the exit point",
        )
        .with_ghost(&t),
        Ok(t) => named(crossing_words(p)).with_ghost(&t),
        Err(why) => named(&format!("{why}; move the exit point")),
    })
}

/// What crosses on the way to the exit point, and what to change. A lead-out
/// is named only where one is set.
fn crossing_words(p: &CircularParams) -> &'static str {
    match p.links.approach.lead_out {
        Some(Lead::Perpendicular { length }) if length >= p.stepover => {
            "the way to it, or the lead-out from it, crosses a feed move at the same depth; \
             move the exit point, make the lead-out shorter than the stepover"
        }
        Some(Lead::Perpendicular { .. }) => {
            "the way to it, or the lead-out from it, crosses a feed move at the same depth; \
             move the exit point, make the lead-out shorter"
        }
        _ => "the way to it crosses a feed move at the same depth; move the exit point",
    }
}

/// Steps of the vertex grid in one turn, and one step as an angle.
const GRID: usize = RING_MAX_CHORDS;
const STEP: f64 = 2.0 * PI / GRID as f64;

fn seat_of(p: &CircularParams, q: Point2, word: &str) -> Result<usize, GenError> {
    if !(q.x.is_finite() && q.y.is_finite()) {
        return Err(GenError::Invalid(format!("Circular: the {word} point is not a finite point - clear it or set it again")));
    }
    let (dx, dy) = (q.x - p.center.x, q.y - p.center.y);
    let rho = dx.hypot(dy);
    if rho <= EDGE {
        return Err(GenError::Invalid(format!(
            "Circular: the {word} point is at the circle's centre and has no direction - move it off the centre"
        )));
    }
    if rho > p.radius + EDGE {
        return Err(GenError::Invalid(format!(
            "Circular: the {word} point ({:.3}, {:.3}) lies outside the circle of radius {:.3} - move it inside",
            q.x, q.y, p.radius
        )));
    }
    let steps = (dy.atan2(dx) / STEP).round();
    // `steps` is within +-GRID/2: the cast cannot overflow.
    Ok((steps as i64).rem_euclid(GRID as i64) as usize)
}

/// The point of the ring `rho` at `steps` grid steps from +X.
fn on_ring(center: Point2, rho: f64, steps: f64) -> Point2 {
    let t = steps * STEP;
    Point2::new(center.x + rho * t.cos(), center.y + rho * t.sin())
}

/// The ring polygon of [`ring_loop`], starting `at` grid steps from +X.
fn ring_loop_at(center: Point2, rho: f64, climb: bool, at: usize) -> Vec<Point2> {
    let n = ring_chords(rho, ARC_FIT_TOL);
    let sgn = if climb { 1.0 } else { -1.0 };
    let mut pts: Vec<Point2> = (0..n)
        .map(|j| {
            let t = at as f64 * STEP + sgn * 2.0 * PI * j as f64 / n as f64;
            Point2::new(center.x + rho * t.cos(), center.y + rho * t.sin())
        })
        .collect();
    if let Some(&s) = pts.first() {
        pts.push(s);
    }
    pts
}

/// The rings `0..=last` in the order of `Pass starts at`, seated by `seat`.
pub(super) fn rings(p: &CircularParams, rc: f64, last: usize, seat: &Seat) -> Rings {
    let rhos: Vec<f64> = (0..=last)
        .map(|index| rc - p.stepover * if p.pass_start == super::PassStart::Inside { last - index } else { index } as f64)
        .filter(|&rho| rho > 0.0)
        .collect();
    // #5872: consecutive rings start on opposite rays. An exit alone seats
    // the first ring so that the last one stands on the exit ray; on the
    // planner's own rays it is the plan with no pick.
    let turned = seat.exit.map(|e| (e + if rhos.len().is_multiple_of(2) { GRID / 2 } else { 0 }) % GRID);
    let start = seat.start.or(turned.filter(|&s| s != 0));
    let (mut passes, mut runs): (Vec<Vec<Point2>>, Vec<Vec<Seg>>) = (Vec::new(), Vec::new());
    let mut at = 0;
    for &rho in &rhos {
        let odd = !passes.len().is_multiple_of(2);
        at = (start.unwrap_or(0) + if odd { GRID / 2 } else { 0 }) % GRID;
        let ring = match start {
            Some(_) => ring_loop_at(p.center, rho, p.climb, at),
            None => ring_loop(p.center, rho, p.climb, if odd { ring_chords(rho, ARC_FIT_TOL) / 2 } else { 0 }, ARC_FIT_TOL),
        };
        runs.push(ring_walk(p.center, &ring, p.climb));
        passes.push(ring);
    }
    let exit = match (seat.exit, rhos.last()) {
        (Some(e), Some(&rho)) if e != at && rhos.len() == 1 => across(p, rho, at, e, seat.second),
        (Some(e), Some(&rho)) if e != at => {
            let ring = ring_loop_at(p.center, rho, p.climb, e);
            let run = ring_walk(p.center, &ring, p.climb);
            Some((ring, run))
        }
        _ => None,
    };
    Rings { passes, runs, exit }
}

/// The only ring of a circle, from grid step `u` round to `u`, then straight
/// over the middle to the exit ray `e`. One ring leaves no core (the reach
/// law: the stepover is within the cutter radius), so the middle is cleared.
/// The ring's arcs break at `e`, so the line ends on a point of the cut.
///
/// `second`: a helix entry can stand between the line and a ray that the cut
/// reaches in its second half turn. The tool then goes the way of the cut,
/// on a bow: a circle through both points that stands a quarter of the
/// radius inside the ring half way. To the opposite ray the bow is the first
/// way: the line there goes through the centre and through the end of that
/// helix, and the last bit of a number would decide if the two cross.
///
/// `None`: the ring ends where it starts. The exit ray is nearer to the start
/// than the shortest arc that posts (0.01 mm), or the whole ring is so small.
fn across(p: &CircularParams, rho: f64, u: usize, e: usize, second: bool) -> Option<(Vec<Point2>, Vec<Seg>)> {
    let mut poly = ring_loop_at(p.center, rho, p.climb, u);
    let d = if p.climb { (e + GRID - u) % GRID } else { (u + GRID - e) % GRID };
    let sgn = if p.climb { 1.0 } else { -1.0 };
    let at = |steps: f64| on_ring(p.center, rho, u as f64 + sgn * steps);
    let (end, home) = (on_ring(p.center, rho, e as f64), poly.first().copied()?);
    if rho < MIN_ARC_CHORD || (end.x - home.x).hypot(end.y - home.y) < MIN_ARC_CHORD {
        return None;
    }
    let bow = if 2 * d == GRID { !second } else { second && 2 * d > GRID };
    let (d, turn) = (d as f64, GRID as f64);
    let stops = if d > 0.5 * turn { [at(0.5 * d), end, home] } else { [end, at(0.5 * (d + turn)), home] };
    let mut segs: Vec<Seg> = stops.into_iter().map(|to| Seg::Arc { center: p.center, ccw: p.climb, to }).collect();
    if bow {
        // The circle about a centre `shift` along the middle ray that holds
        // both ring points and the middle point. The cosine is zero or
        // negative here, so the divisor is not near zero.
        let inset = 0.25 * rho;
        let shift = -inset * (2.0 * rho - inset) / (2.0 * (rho - inset - rho * (0.5 * d * STEP).cos()));
        let way = u as f64 + sgn * 0.5 * d;
        let (center, mid) = (on_ring(p.center, shift, way), on_ring(p.center, rho - inset, way));
        segs.extend([mid, end].map(|to| Seg::Arc { center, ccw: p.climb, to }));
        poly.push(mid);
    } else {
        segs.push(Seg::Line(vec![end]));
    }
    poly.push(end);
    Some((poly, segs))
}
