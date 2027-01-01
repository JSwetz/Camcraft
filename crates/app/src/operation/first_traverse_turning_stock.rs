//! #10155: the first rapid of a lathe's axial drill against the stock that is still there - the shop rule that a rapid never enters uncut material (machine-tool handbooks), read about the spindle as a body of revolution; our own design, no vendor material consulted.
//!
//! A turning post opens that drill with one block, `G00 X0. Z<R>`, from a
//! place that the program does not state. The premise (decision #10155):
//! the tool stands outside the stock's radius and not lower than R. Then
//! each such line stays at or over R, and for each piece of stock over R
//! some start has a line through it. So the law asks for no start: stock or
//! part that still stands over R, at any radius, is refused.
//!
//! What still stands is the revolved part and stock, less what the turning
//! and the drilling ahead surely removed. A body that cannot be read about
//! the spindle gets no credit: all of it stands.

use flecs_ecs::prelude::World;

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::rest::{DrillAhead, TurnedAhead};
use crate::turning::profile::Frame;
use crate::verify::Warning;

use super::fidelity_law::tightened_strict;
use super::material::{Material, GOUGE_TOL, Z_TOL};
use super::turning_credit::{pilots, Pilot};
use super::turning_outline::Revolved;
use super::turning_rapids::{kerf_of, SignedMeridian};

/// The stations read are at most this far apart (mm), and at most
/// [`MAX_STATIONS`] on a long bar.
const STEP: f64 = 0.05;
const MAX_STATIONS: f64 = 4000.0;
/// A ring thinner than the margin and this (mm) is a chord of the outline,
/// not a wall: the outline is read that much wider than the body.
const SKIN: f64 = 0.01;

/// What the first rapid of an axial drill is judged against.
pub(super) struct Standing<'a> {
    pub part: &'a [Triangle],
    /// The setup's stock; `None` reads the part as the stock.
    pub stock: Option<&'a [Triangle]>,
    pub drills: &'a [DrillAhead],
    pub turned: &'a [TurnedAhead],
    /// The gouge tolerance, tightened by a coarse model's excess.
    pub margin: f64,
}

/// Refuse the first rapid of `path` when stock or part that still stands is
/// over its R plane. The caller asks `first_traverse_turning::answers` first.
pub(super) fn judge(path: &Toolpath, cx: &Standing, warns: &mut Vec<Warning>) {
    let Some(first) = path.moves.first() else { return };
    let r = path.cycles.first().map_or(first.to.z, |c| c.r_z);
    if let Some(top) = top_over(cx, r) {
        warns.push(Warning::FirstTraverseLow { at: 0, height_mm: r, top_mm: top, fixture: false, tilted: false, lathe: true });
    }
}

/// [`judge`] at the post: the stock of now, less the program ahead of now.
pub(super) fn judge_live(
    world: &World,
    op_name: &str,
    setup: Option<&str>,
    path: &Toolpath,
    (part, stock): (&Material, Option<&[Triangle]>),
    warns: &mut Vec<Warning>,
) {
    let (drills, turned) = (crate::rest::drills_ahead(world, op_name, setup), crate::rest::turned_ahead(world, op_name, setup));
    let margin = tightened_strict(GOUGE_TOL, part.excess);
    judge(path, &Standing { part: &part.facets, stock, drills: &drills, turned: &turned, margin }, warns);
}

/// The highest Z over `r` at which the part or the stock still stands.
fn top_over(cx: &Standing, r: f64) -> Option<f64> {
    let bodies: Vec<&[Triangle]> = std::iter::once(cx.part).chain(cx.stock).filter(|b| !b.is_empty()).collect();
    let mut finite = r.is_finite();
    let mut raw = f64::NEG_INFINITY;
    for q in bodies.iter().flat_map(|b| b.iter()).flat_map(|t| [t.a, t.b, t.c]) {
        finite &= q.x.is_finite() && q.y.is_finite() && q.z.is_finite();
        raw = raw.max(q.z);
    }
    if !finite {
        return Some(raw.max(r));
    }
    if raw <= r + Z_TOL {
        return None;
    }
    // Unknown is stock: what cannot be read about the spindle stands.
    let Ok(frame) = Frame::about(cx.part) else { return Some(raw) };
    let Some(read) = bodies.iter().map(|b| Revolved::of(b, &frame)).collect::<Option<Vec<_>>>() else { return Some(raw) };
    let cuts = Cuts::of(cx, &frame);
    // Twice the tolerance: the hole is read `Z_TOL` to each side of a station,
    // and the solid under a face at R is not over R.
    let bottom = frame.station_of(r) + 2.0 * Z_TOL;
    let mut top = read.iter().flat_map(Revolved::knots).fold(f64::NEG_INFINITY, f64::max);
    if let Some(faced) = cuts.faced_off(&read) {
        top = top.min(faced);
    }
    stations(bottom, top, &read, &cuts).into_iter().find(|&s| read.iter().any(|b| cuts.stands(b, s))).map(|s| frame.height_of(s).max(r))
}

/// The stations to read from `top` down to `bottom`: at most [`STEP`]
/// apart, and each at which a body or a cut can change.
fn stations(bottom: f64, top: f64, read: &[Revolved], cuts: &Cuts) -> Vec<f64> {
    if bottom > top {
        return Vec::new();
    }
    let n = ((top - bottom) / STEP).ceil().clamp(1.0, MAX_STATIONS) as usize;
    let mut out: Vec<f64> = (0..=n).map(|k| bottom + (top - bottom) * k as f64 / n as f64).collect();
    out.extend(read.iter().flat_map(Revolved::knots));
    for k in &cuts.kerfs {
        let (lo, hi) = (k.p.0.min(k.q.0) - k.reach, k.p.0.max(k.q.0) + k.reach);
        out.extend([lo - Z_TOL, hi + Z_TOL]);
    }
    out.extend(cuts.pilots.iter().flat_map(|p| [p.lo - Z_TOL, p.hi + Z_TOL]));
    out.retain(|s| (bottom..=top).contains(s));
    out.sort_by(|a, b| b.total_cmp(a));
    out.dedup();
    out
}

/// A cutting move ahead: the segment `p`-`q` of its nose centre (station,
/// signed radius), credited out to `reach`.
struct Kerf {
    p: (f64, f64),
    q: (f64, f64),
    reach: f64,
    /// An outside ride's: at each station that the nose passes, its cutting
    /// edge takes this much out of the nose centre too.
    edge: f64,
    /// A Facing's: what it cuts from the skin to the axis comes off.
    faces: bool,
}

/// What the program ahead surely removed, about the spindle.
struct Cuts {
    kerfs: Vec<Kerf>,
    pilots: Vec<Pilot>,
    /// A thinner ring than this is not a wall ([`SKIN`]).
    slack: f64,
}

impl Cuts {
    fn of(cx: &Standing, frame: &Frame) -> Self {
        let margin = if cx.margin.is_finite() { cx.margin.max(0.0) } else { 0.0 };
        let mut kerfs = Vec::new();
        for a in cx.turned {
            let nose = if a.nose.is_finite() { a.nose.max(0.0) } else { 0.0 };
            // Each path has its own half plane for the sign of a radius.
            let own = Toolpath::new(a.moves.clone());
            let sm = SignedMeridian::of(frame, &own);
            kerfs.extend(
                own.moves
                    .iter()
                    .filter(|m| m.kind != MoveKind::Rapid)
                    .filter_map(|m| kerf_of(m, &sm, Z_TOL))
                    .filter(|(p, q)| [p.0, p.1, q.0, q.1].iter().all(|v| v.is_finite()))
                    .map(|(p, q)| Kerf { p, q, reach: nose + margin, edge: a.edge, faces: a.faces && nose > 0.0 }),
            );
        }
        let sm = SignedMeridian::of(frame, &Toolpath::new(Vec::new()));
        Self { kerfs, pilots: pilots(cx.drills, &sm), slack: margin + SKIN }
    }

    /// The lowest station at which a Facing leaves nothing of any body from
    /// the axis to the skin: what is over it has come off with the chips,
    /// however deep the bite was. A parting blade gives no such credit
    /// (decision #10155).
    fn faced_off(&self, read: &[Revolved]) -> Option<f64> {
        let mut at: Vec<f64> = self.kerfs.iter().filter(|k| k.faces).flat_map(|k| [k.p.0, k.q.0]).collect();
        at.sort_by(f64::total_cmp);
        at.dedup();
        at.into_iter().find(|&s| read.iter().any(|b| b.skin(s) > 0.0) && !read.iter().any(|b| self.stands(b, s)))
    }

    /// Whether some of `body` still stands at station `s`.
    fn stands(&self, body: &Revolved, s: f64) -> bool {
        let skin = body.skin(s);
        if skin <= self.slack {
            return false;
        }
        let mut gone: Vec<(f64, f64)> = self.kerfs.iter().filter_map(|k| k.radii(s)).collect();
        gone.extend(self.pilots.iter().map(|p| (0.0, p.radius(s))).filter(|g| g.1 > 0.0));
        gone.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The hole's ray parity is the dear reading: only where the skin's
        // own disc has something left.
        left(0.0, skin, &gone, self.slack) && {
            let hole = body.annulus(s).0;
            hole < skin && left(hole, skin, &gone, self.slack)
        }
    }
}

/// Whether more than `slack` of `lo..hi` is in one piece outside `gone`
/// (ascending by its lower end).
fn left(lo: f64, hi: f64, gone: &[(f64, f64)], slack: f64) -> bool {
    let mut at = lo;
    for &(a, b) in gone {
        if a.min(hi) - at > slack {
            return true;
        }
        at = at.max(b);
    }
    hi - at > slack
}

impl Kerf {
    /// The radii that the nose disc takes at station `s` on its way: the
    /// swept capsule is convex, so they are one interval, from the discs at
    /// the ends and the two sides between them. The spindle turns, so the
    /// far side of the axis counts as the near one.
    fn radii(&self, s: f64) -> Option<(f64, f64)> {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut take = |v: f64| (lo, hi) = (lo.min(v), hi.max(v));
        for c in [self.p, self.q] {
            let d = self.reach * self.reach - (s - c.0) * (s - c.0);
            if d >= 0.0 {
                take(c.1 - d.sqrt());
                take(c.1 + d.sqrt());
            }
        }
        let (ds, dr) = (self.q.0 - self.p.0, self.q.1 - self.p.1);
        let len = ds.hypot(dr);
        if len > 0.0 && ds != 0.0 {
            for side in [-self.reach, self.reach] {
                // The side runs parallel to the segment, `reach` off it.
                let (s0, r0) = (self.p.0 - dr / len * side, self.p.1 + ds / len * side);
                let t = (s - s0) / ds;
                if (0.0..=1.0).contains(&t) {
                    take(r0 + dr * t);
                }
            }
        }
        let nose = (lo <= hi).then(|| if lo <= 0.0 && hi >= 0.0 { (0.0, hi.max(-lo)) } else { (lo.abs().min(hi.abs()), lo.abs().max(hi.abs())) });
        // Only where the nose goes by, never in the round of its ends, and
        // only on a way along the spindle: a radial lead has no such edge.
        let t = (s - self.p.0) / ds;
        match nose {
            Some((a, b)) if self.edge > 0.0 && ds != 0.0 && (0.0..=1.0).contains(&t) => Some((a, b.max((self.p.1 + dr * t).abs() + self.edge))),
            other => other,
        }
    }
}

#[cfg(test)]
#[path = "first_traverse_turning_stock_tests.rs"]
mod tests;
