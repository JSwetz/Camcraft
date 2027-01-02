//! The pose of the replay between two moves (#5013): the machine's turn, not a
//! straight line between two sets of canonical letters.
//!
//! The letters [A, B] of a direction are not unique: [180 - A, B + 180] is the
//! same one, and near the poles (the tool along Y) B can read anything. Two
//! poses that lie a few degrees apart can so have letters half a turn apart,
//! and a line between those swings the tool the long way round.
//!
//! - **A machine with the A and B pair** turns the words that the post writes
//!   ([`super::Seg::rot`], #4500). The replay draws the pose of those words at
//!   each instant, a long turn too where the program has one.
//! - **No machine, or a lone A table,** whose program takes the short way
//!   ([`posts_a_turn_short`]): the letters of a pose are the ones nearest to the
//!   letters held before it ([`near`]).
//! - **Any other machine** ([`turns_canonical`]), such as a B without an A: the
//!   canonical letters. The post writes them as they come, so B -177 to B 178 is a
//!   turn of 355 degrees in the program, and the replay must show it.
//!
//! For the picture and the time of a turn only. No check and no stock removal
//! reads a pose here: they read the path.
//!
//! Provenance: our own pose law (`cl::pose`) and tilt chain (`cl::tilt_chain`).

use super::Seg;
use crate::cl::tilt_chain::{chain_axis, posts_a_turn_short};
use crate::cl::{angles_to_axis, axis_to_angles, normalize_axis, Move, MoveKind};
use serde_json::Value;

const UP: [f64; 3] = [0.0, 0.0, 1.0];
/// B is free where cos A is this small: the tool stands along Y.
const POLE: f64 = 1e-6;

/// The canonical letters that `m` commands, or `held` where it commands none. A
/// rapid that states no lean keeps the pose; a cut that states none is upright.
pub(super) fn commanded(m: &Move, held: [f64; 3]) -> [f64; 3] {
    match m.axis.and_then(normalize_axis) {
        Some(axis) if m.is_finite() => axis_to_angles(axis),
        None if m.is_finite() && m.kind != MoveKind::Rapid => [0.0; 3],
        _ => held,
    }
}

/// Does the replay turn the canonical letters on a machine with these rotaries?
pub(super) fn turns_canonical(rotaries: &Value) -> bool {
    rotaries.as_array().is_some_and(|r| !r.is_empty()) && !posts_a_turn_short(rotaries)
}

/// The letters to turn to for the pose `next`, from the letters `shown` of the
/// pose `held`.
pub(super) fn turned(canonical: bool, held: [f64; 3], shown: [f64; 3], next: [f64; 3]) -> [f64; 3] {
    match canonical {
        true => next,
        false if next == held => shown,
        false => near(shown, next),
    }
}

/// The letters of the pose `next` that lie nearest to `held`: `next` itself or its
/// twin, each letter by whole turns.
fn near(held: [f64; 3], next: [f64; 3]) -> [f64; 3] {
    let turned = |k: usize, v: f64| v + 360.0 * ((held[k] - v) / 360.0).round();
    let [a, b, c] = next;
    let pole = a.to_radians().cos().abs() < POLE;
    let reach = |[a, b]: [f64; 2]| [turned(0, a), if pole { held[1] } else { turned(1, b) }, c];
    let far = |to: &[f64; 3]| (to[0] - held[0]).abs() + (to[1] - held[1]).abs();
    let (own, twin) = (reach([a, b]), reach([180.0 - a, b + 180.0]));
    if far(&twin) < far(&own) { twin } else { own }
}

/// The tool axis at the fraction `g` of the turn of `s`, on a machine with
/// the tilt pair (`a_outer`: is A its outer factor?) or without it (`None`).
pub(super) fn seg_axis(s: &Seg, a_outer: Option<bool>, g: f64) -> [f64; 3] {
    let at = |from: [f64; 3], to: [f64; 3]| if from == to { to } else { [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * g) };
    // An end is the pose of the path; the words have three places.
    let words = s.rot.filter(|_| g > 0.0 && g < 1.0);
    match (words, a_outer) {
        (Some((from, to)), Some(true)) if to[2] == 0.0 => {
            let [a, b, _] = at(from, to);
            normalize_axis(chain_axis([a, b]))
        }
        (Some((from, to)), Some(_)) => angles_to_axis(at(from, to)),
        _ => angles_to_axis(at(s.abc.0, s.abc.1)),
    }
    .unwrap_or(UP)
}

#[cfg(test)]
#[path = "sim_pose_tests.rs"]
mod tests;
