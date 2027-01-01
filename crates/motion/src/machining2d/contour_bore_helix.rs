//! The bore side's helix placement and earlier-band orbit crossing
//! check (split out of `contour_bore.rs` at the 400-line seam, #8810).
//!
//! Provenance: standard helical entry interpolation per public G-code
//! manuals and machining handbooks; the legality is the pocket ladders'
//! own (`entry::disc_clears`, `entry::dive_room`). No vendor material
//! consulted.

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath, lattice};
use crate::entry::{Entry3D, disc_clears, dive_room, helix_closed};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::helix_turns;

use super::arc_cross::{moves_cross_prior, seg_crosses_prior};
use super::arcs::ARC_FIT_TOL;
use super::contour::{ContourParams, Side};
use super::contour_arc_lane::stock_ceiling;
use super::contour_avoid_stock::{Opened, standing, stock_planes};
use super::contour_bore::{BoreStep, dist};
use super::contour_entry::Engage;
use super::contour_new_column::{Orbit, helix_with_link, helix_with_link_over};
use super::descent::Lvl;
use super::descent_pass_room::links_to;

/// Does this band have multiple inside rings and a helix entry or transition
/// where two rings' helix orbits could cross (#9118)?
pub(super) fn may_helix_cross(band_loops: usize, p: &ContourParams) -> bool {
    p.side == Side::Inside
        && band_loops > 1
        && (p.entry == Entry3D::Helix || p.links.transition == Some(Entry3D::Helix))
}

/// Does the band slice `moves` have at least one crossed feed pair?
pub(super) fn band_has_crossing(moves: &[Move]) -> bool {
    !crate::verify::crossed_pairs(&Toolpath::new(moves.to_vec()), ARC_FIT_TOL).is_empty()
}

/// Accept a retried band only when it has zero crossed pairs (within itself
/// and against `prior`), introduces no extra plunges, and keeps downward
/// rapids and flat feeds no worse in stock than `main_band`.
pub(super) fn accept_band_retry(prior: &[Move], main_band: &[Move], retry_band: &[Move], p: &ContourParams) -> bool {
    if band_has_crossing(retry_band) || (!prior.is_empty() && moves_cross_prior(retry_band, prior)) {
        return false;
    }
    let plunges = |ms: &[Move]| ms.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    if plunges(retry_band) > plunges(main_band) {
        return false;
    }
    cand_safe_in_stock(prior, retry_band, p) || !cand_safe_in_stock(prior, main_band, p)
}

fn pick_main_site(sites: &[(Point2, Point2)], top: f64, bottom: f64, prior: &[Move]) -> Option<(Point2, Point2)> {
    let &first = sites.first()?;
    if prior.is_empty() {
        return Some(first);
    }
    Some(sites.iter().copied().find(|&(d, c)| !orbit_crosses_prior(d, c, top, bottom, prior)).unwrap_or(first))
}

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
    let stock_top = stock_ceiling(p);
    // #9118: if this ring already opened a helix column on the level above
    // during a crossing-triggered retry, reuse that exact orbit first so a
    // lower level never leaves its opened column into uncut stock — provided
    // the link to `e2` is direct and every flat feed stays within one stepdown.
    if !ring_spans.is_empty()
        && s.opened
        && let Some((d, c)) = ring_orbit(b.moves(), ring_spans, ring, prev_z)
        && let r = dist(d, c)
        && r > 0.0
        && disc_clears(center, c, r + 1e-3)
        && ((d.x == e2.x && d.y == e2.y) || links_to(lvl, d, e2))
        && let Some((turns, pitch)) = helix_schedule(b.moves(), prior, p, d, c, r, from, z, pitch_of)
    {
        let cand = simulate_helix(b, eng, s, lvl, leg, from, d, c, turns, pitch);
        if cand_flat_feeds_within_step(b.moves(), &cand, p) {
            return Some(emit_helix(b, eng, s, lvl, leg, from, d, c, r, turns, pitch));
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
    // #9118: a level that starts below the stock top must never jump to an
    // unopened replacement site (rapids would enter uncut stock and helices
    // would cut deeper than one stepdown). Check this once before the radius
    // loop so no radius ever searches for an unopened replacement.
    let below_stock = s.opened || from < stock_top - 1e-6;
    let top = (p.entry_top() + a.plunge_height.max(0.0)).min(p.clearance_z);
    if other.is_empty() || below_stock {
        for r in a.helix_radii(p.helix_radius) {
            if helix_turns(from - z, r, pitch_of(r)).is_none() {
                continue;
            }
            let sites = radius_sites(center, e2, along, prior, r);
            let Some((d, c)) = pick_main_site(&sites, top, p.bottom_z, prior) else {
                continue;
            };
            if let Some((turns, pitch)) = helix_schedule(b.moves(), prior, p, d, c, r, from, z, pitch_of) {
                return Some(emit_helix(b, eng, s, lvl, leg, from, d, c, r, turns, pitch));
            }
        }
        return None;
    }
    // Keep the first radius's `prior`-clear site as the fallback if no
    // proved-safe replacement exists at any radius.
    let mut fallback: Option<(f64, Point2, Point2, f64, f64)> = None;
    for r in a.helix_radii(p.helix_radius) {
        if helix_turns(from - z, r, pitch_of(r)).is_none() {
            continue;
        }
        let sites = radius_sites(center, e2, along, prior, r);
        let Some(main_site) = pick_main_site(&sites, top, p.bottom_z, prior) else {
            continue;
        };
        let is_first_radius = fallback.is_none();
        if is_first_radius
            && let Some((turns, pitch)) = helix_schedule(b.moves(), prior, p, main_site.0, main_site.1, r, from, z, pitch_of)
        {
            if !orbit_crosses_prior(main_site.0, main_site.1, top, p.bottom_z, &other) {
                return Some(emit_helix(b, eng, s, lvl, leg, from, main_site.0, main_site.1, r, turns, pitch));
            }
            fallback = Some((r, main_site.0, main_site.1, turns, pitch));
        }
        // Main's site crossed another ring at overlapping Z on a top/fresh
        // level: search for a replacement site whose full-band orbit is clear
        // of `other` and whose simulated entry (rapid + helix + direct link to
        // `e2`) is proved free of crossings, plunges, and deep/stock cuts.
        for (d, c) in sites {
            if is_first_radius && (d, c) == main_site {
                continue;
            }
            if (d.x != e2.x || d.y != e2.y)
                && (p.lead != super::contour::Lead::None || !links_to(lvl, d, e2))
            {
                continue;
            }
            if !prior.is_empty() && orbit_crosses_prior(d, c, top, p.bottom_z, prior) {
                continue;
            }
            if orbit_crosses_prior(d, c, top, p.bottom_z, &other) {
                continue;
            }
            let Some((turns, pitch)) = helix_schedule(b.moves(), prior, p, d, c, r, from, z, pitch_of) else {
                continue;
            };
            let cand = simulate_helix(b, eng, s, lvl, leg, from, d, c, turns, pitch);
            if cand.iter().any(|m| m.kind == MoveKind::Plunge) {
                continue;
            }
            if moves_cross_prior(&cand, prior) || moves_cross_prior(&cand, b.moves()) {
                continue;
            }
            if !cand_safe_in_stock(b.moves(), &cand, p) {
                continue;
            }
            return Some(emit_helix(b, eng, s, lvl, leg, from, d, c, r, turns, pitch));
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

/// Simulate only the candidate's own moves in a fresh `PathBuilder` without
/// cloning `b`'s prior moves.
#[allow(clippy::too_many_arguments)]
fn simulate_helix(
    b: &PathBuilder, eng: &Engage, s: &BoreStep, lvl: &Lvl, leg: Point2,
    from: f64, d: Point2, c: Point2, turns: f64, pitch: f64,
) -> Vec<Move> {
    let mut trial = PathBuilder::new(b.at());
    if leg.x != d.x || leg.y != d.y {
        trial.push(MoveKind::Rapid, Point3::new(d.x, d.y, s.tz), None);
    }
    trial.push(MoveKind::Rapid, Point3::new(d.x, d.y, from), None);
    let _ = helix_with_link_over(&mut trial, b.moves(), eng, s, lvl, &Orbit { start: d, center: c, from, turns, pitch });
    trial.finish().moves
}

#[allow(clippy::too_many_arguments)]
fn emit_helix(
    b: &mut PathBuilder, eng: &Engage, s: &BoreStep, lvl: &Lvl, leg: Point2,
    from: f64, d: Point2, c: Point2, r: f64, turns: f64, pitch: f64,
) -> (Point2, Option<Point2>) {
    if leg.x != d.x || leg.y != d.y {
        b.push(MoveKind::Rapid, Point3::new(d.x, d.y, s.tz), None);
    }
    if r + 1e-3 < eng.p.helix_radius {
        b.note_once(&format!("entry: the helix fits only under its radius - flown at {r:.3} mm, within the minimum radius"));
    }
    b.push(MoveKind::Rapid, Point3::new(d.x, d.y, from), None);
    (d, helix_with_link(b, eng, s, lvl, &Orbit { start: d, center: c, from, turns, pitch }))
}

/// Does every flat feed in `cand` cut at most one stepdown?
fn cand_flat_feeds_within_step(prior_moves: &[Move], cand: &[Move], p: &ContourParams) -> bool {
    cand_stock_ok(prior_moves, cand, p, false)
}

/// Are all candidate moves safe in stock: no downward rapid into uncut stock,
/// and every flat feed cuts at most one stepdown?
fn cand_safe_in_stock(prior_moves: &[Move], cand: &[Move], p: &ContourParams) -> bool {
    cand_stock_ok(prior_moves, cand, p, true)
}

fn cand_stock_ok(prior_moves: &[Move], cand: &[Move], p: &ContourParams, check_rapids: bool) -> bool {
    let top = stock_ceiling(p);
    let tool_r = p.tool_diameter * 0.5;
    let mut opened = Opened::default();
    opened.read_slice(prior_moves);
    for m in cand {
        match m.kind {
            MoveKind::Rapid => {
                if check_rapids && m.to.z < m.from.z - 1e-9 && m.to.z < top - 1e-6 {
                    let seg = [Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y)];
                    if standing(&opened, top, m.to.z + 1e-6, tool_r, &[&seg]) > m.to.z + 1e-6 {
                        return false;
                    }
                }
            }
            MoveKind::Feed => {
                if (m.from.z - m.to.z).abs() <= 1e-9 && m.to.z < top - p.stepdown - 1e-6 {
                    let seg = [Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y)];
                    if stock_planes(&opened, top, p.stepdown, tool_r, &[&seg], m.to.z).len() > 1 {
                        return false;
                    }
                }
                opened.read_slice(std::slice::from_ref(m));
            }
            MoveKind::Plunge => {
                opened.read_slice(std::slice::from_ref(m));
            }
        }
    }
    true
}

/// The `(start, center)` of the helix that `ring` itself landed at `prev_z`
/// (#9118), so a lower level stays on the exact orbit that opened its column.
fn ring_orbit(done: &[Move], ring_spans: &[(usize, std::ops::Range<usize>)], ring: usize, prev_z: f64) -> Option<(Point2, Point2)> {
    let tail_start = ring_spans.last().map_or(0, |(_, sp)| sp.end);
    let find_in = |slice: &[Move]| {
        slice.iter().rev().find_map(|m| {
            let arc = m.arc.as_ref().filter(|_| m.kind == MoveKind::Feed && m.to.z < m.from.z && (m.to.z - prev_z).abs() <= 1e-6)?;
            Some((Point2::new(m.to.x, m.to.y), Point2::new(arc.center.x, arc.center.y)))
        })
    };
    if let Some(hit) = done.get(tail_start..).and_then(find_in) {
        return Some(hit);
    }
    ring_spans.iter().rev().filter(|&&(ri, _)| ri == ring).find_map(|(_, span)| done.get(span.clone()).and_then(find_in))
}

/// The drop of one turn of the last helix that landed over `z` on the orbit
/// about `c` through `d` (#9163): the slope of the floor that the next helix
/// on this orbit meets. `None` where no level above flew the orbit.
pub(super) fn floor_drop(done: &[Move], prior: &[Move], d: Point2, c: Point2, z: f64) -> Option<f64> {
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
