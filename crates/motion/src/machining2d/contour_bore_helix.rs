//! The bore side's helix placement and earlier-band orbit crossing
//! check (split out of `contour_bore.rs` at the 400-line seam, #8810).
//!
//! Provenance: standard helical entry interpolation per public G-code
//! manuals and machining handbooks; the legality is the pocket ladders'
//! own (`entry::disc_clears`, `entry::dive_room`). No vendor material
//! consulted.

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath, lattice};
use crate::entry::{disc_clears, dive_room, helix_closed};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::helix_turns;

use super::arc_cross::{moves_cross_prior, seg_crosses_prior};
use super::arcs::ARC_FIT_TOL;
use super::contour::ContourParams;
use super::contour_arc_lane::stock_ceiling;
use super::contour_avoid_stock::{Opened, stock_planes};
use super::contour_bore::{BoreStep, dist};
use super::contour_entry::Engage;
use super::contour_new_column::{Orbit, helix_with_link};
use super::descent::Lvl;
use super::descent_pass_room::links_to;

/// The bore side's helix from `from` (M11.3): the orbit placed to close
/// ON the lead-in's start where a center a radius off it has the room, else
/// on the first cut a little along it, else on an earlier band's orbit that
/// still fits (#7158), else the floor's widest room with a link; radii down
/// to the minimum. A site that crosses a feed of an earlier band is passed
/// over ([`orbit_crosses_prior`]). `None` (nothing posted) where none fits.
///
/// The site never depends on the level's own Z: a lower level starts at the
/// plane above (`BoreStep::opened`), which is open only under the orbit that
/// the level above flew. So each level of a band must take the same site.
#[allow(clippy::too_many_arguments)]
pub(super) fn helix_onto(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lvl: &Lvl,
    along: &[Point2],
    pitch_of: &dyn Fn(f64) -> f64,
    leg: Point2,
    from: f64,
) -> Option<(Point2, Option<Point2>)> {
    let Engage { p, center, prior, ring_spans, ring, .. } = *eng;
    let a = &p.links.approach;
    let BoreStep { e2, z, prev_z, .. } = *s;
    // #9118: if this ring already opened a helix column on the level above,
    // reuse that exact orbit first so a lower level never leaves its opened
    // column into uncut stock, even when the level above moved to a
    // replacement site or a smaller radius — provided the link to the current
    // `e2` is still direct and within one stepdown (an avoid item can move
    // `e2` to the far side of the pocket on a lower level, #8529).
    if s.opened
        && let Some((d, c)) = ring_orbit(b.moves(), ring_spans, ring, prev_z)
        && let r = dist(d, c)
        && r > 0.0
        && disc_clears(center, c, r + 1e-3)
        && ((d.x == e2.x && d.y == e2.y) || links_to(lvl, d, e2))
        && let Some((turns, pitch)) = helix_schedule(b.moves(), prior, p, d, c, r, from, z, pitch_of)
    {
        let (trial, n0, link) = simulate_helix(b, eng, s, lvl, leg, from, d, c, turns, pitch);
        if cand_feeds_within_step(trial.moves(), n0, p) {
            return Some(commit_trial(b, trial, p, r, d, link));
        }
    }
    // #9118: moves already emitted by other rings of the current band.
    // Excluding the current ring's own moves keeps a lower level's first
    // helix (e.g. after a Ramp entry) from reacting to its own earlier moves.
    let other: Vec<Move> = ring_spans
        .iter()
        .filter(|&&(ri, _)| ri != ring)
        .flat_map(|(_, span)| b.moves().get(span.clone()).unwrap_or_default().iter().copied())
        .collect();
    let top = (p.entry_top() + a.plunge_height.max(0.0)).min(p.clearance_z);
    // Keep the first radius's `prior`-clear site as the fallback if no
    // proved-safe replacement exists at any radius.
    let mut fallback: Option<(f64, Point2, Point2, f64, f64)> = None;
    for r in a.helix_radii(p.helix_radius) {
        if helix_turns(from - z, r, pitch_of(r)).is_none() {
            continue;
        }
        let sites = radius_sites(center, e2, along, prior, r);
        let Some(&first) = sites.first() else {
            continue;
        };
        let main_site = if prior.is_empty() {
            first
        } else {
            sites.iter().copied().find(|&(d, c)| !orbit_crosses_prior(d, c, top, p.bottom_z, prior)).unwrap_or(first)
        };
        let is_first_radius = fallback.is_none();
        if is_first_radius
            && let Some((turns, pitch)) = helix_schedule(b.moves(), prior, p, main_site.0, main_site.1, r, from, z, pitch_of)
        {
            if other.is_empty() {
                return Some(emit_helix(b, eng, s, lvl, leg, from, main_site.0, main_site.1, r, turns, pitch));
            }
            let (trial, n0, link) = simulate_helix(b, eng, s, lvl, leg, from, main_site.0, main_site.1, turns, pitch);
            // Leave main's chosen site alone unless its actual emitted moves
            // truly cross another ring's moves at the same depth (verify's law).
            if !moves_truly_cross(&trial.moves()[n0..], &other, p.tolerance.max(1e-4)) {
                return Some(commit_trial(b, trial, p, r, main_site.0, link));
            }
            fallback = Some((r, main_site.0, main_site.1, turns, pitch));
        }
        // Main's site crossed another ring at overlapping Z: search for a
        // replacement site whose full entry (helix + direct link to `e2`) is
        // proved free of crossings, plunges, and over-stepdown flat feeds.
        for (d, c) in sites {
            if is_first_radius && (d, c) == main_site {
                continue;
            }
            if !prior.is_empty() && orbit_crosses_prior(d, c, top, p.bottom_z, prior) {
                continue;
            }
            if (d.x != e2.x || d.y != e2.y) && !links_to(lvl, d, e2) {
                continue;
            }
            let Some((turns, pitch)) = helix_schedule(b.moves(), prior, p, d, c, r, from, z, pitch_of) else {
                continue;
            };
            let (trial, n0, link) = simulate_helix(b, eng, s, lvl, leg, from, d, c, turns, pitch);
            let cand = &trial.moves()[n0..];
            if cand.iter().any(|m| m.kind == MoveKind::Plunge) {
                continue;
            }
            if moves_cross_prior(cand, prior) || moves_cross_prior(cand, b.moves()) {
                continue;
            }
            if !cand_feeds_within_step(trial.moves(), n0, p) {
                continue;
            }
            return Some(commit_trial(b, trial, p, r, d, link));
        }
    }
    let (r, d, c, turns, pitch) = fallback?;
    Some(emit_helix(b, eng, s, lvl, leg, from, d, c, r, turns, pitch))
}

/// Candidate `(start, center)` sites at radius `r`: on `e2`, along the pass,
/// on earlier bands' orbits (#7158), and in the floor's widest room.
fn radius_sites(
    center: &crate::geo2d::Region,
    e2: Point2,
    along: &[Point2],
    prior: &[Move],
    r: f64,
) -> Vec<(Point2, Point2)> {
    let at_e = std::iter::once(e2).chain(along.iter().copied()).flat_map(|q| {
        (0..8).filter_map(move |k| {
            let (sn, cs) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
            let c = Point2::new(lattice(q.x + r * cs), lattice(q.y + r * sn));
            disc_clears(center, c, r + 1e-3).then_some((q, c))
        })
    });
    // #7158: an earlier band's own orbit, where it still fits: the
    // same circle descends through the column that band cleared.
    let earlier = earlier_orbits(prior, r).into_iter().filter(|&(_, c)| disc_clears(center, c, r + 1e-3));
    let room = std::iter::once_with(|| {
        dive_room(center, r + 1e-3).map(|c| {
            let d = Point2::new(c.x - r, c.y);
            (d, Point2::new(lattice(d.x + r), lattice(d.y)))
        })
    })
    .flatten();
    at_e.chain(earlier).chain(room).collect()
}

/// Turns and pitch for a helix at `(d, c)` of radius `r`, applying the #9163
/// steep-floor cap when an earlier turn over `z` dropped faster than `own`.
#[allow(clippy::too_many_arguments)]
fn helix_schedule(
    done: &[Move],
    prior: &[Move],
    p: &ContourParams,
    d: Point2,
    c: Point2,
    r: f64,
    from: f64,
    z: f64,
    pitch_of: &dyn Fn(f64) -> f64,
) -> Option<(f64, f64)> {
    let t = helix_turns(from - z, r, pitch_of(r))?;
    // #9163: turns are a whole number, so the real drop of one turn is
    // not the same on each level. Over the floor of a turn that drops
    // `up`, the last turn of a helix that drops `own` cuts up to
    // `stepdown + up - own`, and never more than `own` (its first turn
    // cuts no deeper). That is over one stepdown only where
    // `up > own > stepdown`; a turn of one stepdown is safe there.
    let own = (from - z) / t;
    let steep = own > p.stepdown + 1e-6 && floor_drop(done, prior, d, c, z).is_some_and(|up| up > own + 1e-6);
    let pitch = if steep { p.stepdown } else { pitch_of(r) };
    let turns = if steep { helix_turns(from - z, r, pitch)? } else { t };
    Some((turns, pitch))
}

#[allow(clippy::too_many_arguments)]
fn simulate_helix(
    b: &PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lvl: &Lvl,
    leg: Point2,
    from: f64,
    d: Point2,
    c: Point2,
    turns: f64,
    pitch: f64,
) -> (PathBuilder, usize, Option<Point2>) {
    let mut trial = b.clone();
    let n0 = trial.moves_len();
    if leg.x != d.x || leg.y != d.y {
        trial.push(MoveKind::Rapid, Point3::new(d.x, d.y, s.tz), None);
    }
    trial.push(MoveKind::Rapid, Point3::new(d.x, d.y, from), None);
    let link = helix_with_link(&mut trial, eng, s, lvl, &Orbit { start: d, center: c, from, turns, pitch });
    (trial, n0, link)
}

fn commit_trial(
    b: &mut PathBuilder,
    mut trial: PathBuilder,
    p: &ContourParams,
    r: f64,
    d: Point2,
    link: Option<Point2>,
) -> (Point2, Option<Point2>) {
    if r < p.helix_radius {
        trial.note_once(&format!("entry: the helix fits only under its radius - flown at {r:.3} mm, within the minimum radius"));
    }
    *b = trial;
    (d, link)
}

#[allow(clippy::too_many_arguments)]
fn emit_helix(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lvl: &Lvl,
    leg: Point2,
    from: f64,
    d: Point2,
    c: Point2,
    r: f64,
    turns: f64,
    pitch: f64,
) -> (Point2, Option<Point2>) {
    if leg.x != d.x || leg.y != d.y {
        b.push(MoveKind::Rapid, Point3::new(d.x, d.y, s.tz), None);
    }
    if r < eng.p.helix_radius {
        b.note_once(&format!("entry: the helix fits only under its radius - flown at {r:.3} mm, within the minimum radius"));
    }
    b.push(MoveKind::Rapid, Point3::new(d.x, d.y, from), None);
    (d, helix_with_link(b, eng, s, lvl, &Orbit { start: d, center: c, from, turns, pitch }))
}

/// Does any Feed move in `cand` truly cross any Feed move in `other` under
/// `verify::crossed_pairs` (including exact Z separation at XY meeting points)?
fn moves_truly_cross(cand: &[Move], other: &[Move], tol: f64) -> bool {
    if cand.is_empty() || other.is_empty() || !moves_cross_prior(cand, other) {
        return false;
    }
    let split = other.len();
    let mut moves = Vec::with_capacity(split + cand.len());
    moves.extend_from_slice(other);
    moves.extend_from_slice(cand);
    let path = Toolpath { moves, ..Toolpath::default() };
    crate::verify::crossed_pairs(&path, tol).into_iter().any(|[i, j]| i < split && j >= split)
}

/// Does every flat feed emitted in `trial[n0..]` cut at most one stepdown?
fn cand_feeds_within_step(trial: &[Move], n0: usize, p: &ContourParams) -> bool {
    let top = stock_ceiling(p);
    let tool_r = p.tool_diameter * 0.5;
    let mut opened = Opened::default();
    for k in n0..trial.len() {
        let m = trial[k];
        if m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() <= 1e-9 && m.to.z < top - p.stepdown - 1e-6 {
            opened.read(&trial[..k]);
            let seg = [Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y)];
            if stock_planes(&opened, top, p.stepdown, tool_r, &[&seg], m.to.z).len() > 1 {
                return false;
            }
        }
    }
    true
}

/// The `(start, center)` of the helix that `ring` itself landed at `prev_z`
/// (#9118), so a lower level stays on the exact orbit that opened its column.
fn ring_orbit(done: &[Move], ring_spans: &[(usize, std::ops::Range<usize>)], ring: usize, prev_z: f64) -> Option<(Point2, Point2)> {
    ring_spans.iter().rev().filter(|&&(ri, _)| ri == ring).find_map(|(_, span)| {
        done.get(span.clone())?.iter().rev().find_map(|m| {
            let arc = m.arc.as_ref().filter(|_| m.kind == MoveKind::Feed && m.to.z < m.from.z && (m.to.z - prev_z).abs() <= 1e-6)?;
            Some((Point2::new(m.to.x, m.to.y), Point2::new(arc.center.x, arc.center.y)))
        })
    })
}

/// The drop of one turn of the last helix that landed over `z` on the orbit
/// about `c` through `d` (#9163): the slope of the floor that the next helix
/// on this orbit meets. `None` where no level above flew the orbit.
fn floor_drop(done: &[Move], prior: &[Move], d: Point2, c: Point2, z: f64) -> Option<f64> {
    let lands = |m: &&Move| {
        m.kind == MoveKind::Feed
            && m.to.z < m.from.z
            && m.to.z > z
            && dist(Point2::new(m.to.x, m.to.y), d) <= 1e-6
            && m.arc.as_ref().is_some_and(|a| dist(Point2::new(a.center.x, a.center.y), c) <= 1e-6)
    };
    let last = done.iter().chain(prior).filter(lands).min_by(|a, b| a.to.z.total_cmp(&b.to.z))?;
    // A turn is two arcs of one drop (`entry::helix_closed`).
    Some(2.0 * (last.from.z - last.to.z))
}

/// Does the circle about `c` through `d` cross a feed of `prior` at any
/// depth from `top` down to `bottom` (#7158)? Each chord is held over the
/// whole range, not over the turn that cuts it: the answer is the same for
/// each level of the band, and it never misses a crossing of one of them.
fn orbit_crosses_prior(d: Point2, c: Point2, top: f64, bottom: f64, prior: &[Move]) -> bool {
    let mut orbit = PathBuilder::new(Point3::new(d.x, d.y, top));
    helix_closed(&mut orbit, d, c, top, bottom, 1.0, 1.0, true);
    orbit.moves().iter().flat_map(|m| m.chords(ARC_FIT_TOL)).any(|(a0, a1)| seg_crosses_prior(a0, a1, top, bottom, prior))
}

/// The helix orbits of `prior` of radius `r` (#7158): `(start, center)`
/// of each descending arc, in move order, each start once. An orbit
/// flown again on its own circle and in its own sense crosses none of it.
fn earlier_orbits(prior: &[Move], r: f64) -> Vec<(Point2, Point2)> {
    let mut out: Vec<(Point2, Point2)> = Vec::new();
    for mv in prior {
        let Some(arc) = mv.arc.as_ref().filter(|_| mv.kind == MoveKind::Feed && mv.to.z < mv.from.z) else {
            continue;
        };
        let (d, c) = (Point2::new(mv.from.x, mv.from.y), Point2::new(arc.center.x, arc.center.y));
        if (dist(d, c) - r).abs() <= 1e-6 && !out.iter().any(|&(e, f)| e == d && f == c) {
            out.push((d, c));
        }
    }
    out
}

#[cfg(test)]
#[path = "contour_bore_helix_tests.rs"]
mod tests;
