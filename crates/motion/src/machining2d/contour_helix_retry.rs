//! Band-level crossing retry and stock-depth acceptance for 2D Contour
//! helix entries (#9118), split out of `contour_bore_helix.rs` for the
//! 400-line seam.
//!
//! Provenance: clean-room swept-disc engagement checks over `contour_avoid_stock`
//! and `verify::crossed_pairs`; no vendor material consulted.

use std::cell::Cell;

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;

use crate::machining2d::arc_cross::moves_cross_prior;
use crate::machining2d::arcs::ARC_FIT_TOL;
use crate::machining2d::contour::{ContourParams, PreparedBand, Side};
use crate::machining2d::contour_arc_lane::stock_ceiling;
use crate::machining2d::contour_avoid_stock::{Opened, standing_sound};
use crate::machining2d::face::GenError;

const CHORD: f64 = 0.005;
const SLOPED_STOCK_ERODE: f64 = 0.05;
const FLAT_STOCK_ERODE: f64 = 0.10;
/// Deterministic work budget for one band-level helix retry (#9118),
/// counted in primitive stock-check steps (never wall-clock time). When
/// exhausted, the retry is aborted and `main`'s path and hold stay.
const RETRY_WORK_BUDGET: usize = 30_000_000;

thread_local! {
    static RETRY_BUDGET: Cell<Option<usize>> = const { Cell::new(None) };
}

struct BudgetScope(Option<usize>);

impl BudgetScope {
    fn enter(steps: usize) -> Self {
        Self(RETRY_BUDGET.with(|b| b.replace(Some(steps))))
    }
}

impl Drop for BudgetScope {
    fn drop(&mut self) {
        RETRY_BUDGET.with(|b| b.set(self.0));
    }
}

pub(super) fn budget_exhausted() -> bool {
    RETRY_BUDGET.with(|b| b.get() == Some(0))
}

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

/// Emit one band with `main` site selection first; if `main` has a crossing on
/// a multi-ring inside helix band, retry once from a snapshot and accept only
/// when [`accept_band_retry`] proves the retry clean (#9118).
pub(in crate::machining2d) fn run_with_helix_retry<S: Clone>(
    b: &mut PathBuilder,
    band: &PreparedBand,
    p: &ContourParams,
    state: &mut S,
    mut emit: impl FnMut(&mut PathBuilder, &mut S, bool) -> Result<(), GenError>,
) -> Result<(), GenError> {
    let band_start = b.moves_len();
    let snap = may_helix_cross(band.loops.len(), p).then(|| (b.clone(), state.clone()));
    emit(b, state, false)?;
    if let Some((mut tb, mut ts)) = snap
        && band_has_crossing(&b.moves()[band_start..])
    {
        let _budget = BudgetScope::enter(RETRY_WORK_BUDGET);
        if emit(&mut tb, &mut ts, true).is_ok()
            && !budget_exhausted()
            && accept_band_retry(&band.prior, &b.moves()[band_start..], &tb.moves()[band_start..], p)
        {
            *b = tb;
            *state = ts;
        }
    }
    Ok(())
}

/// Accept a retried band only when it has zero crossed pairs (within itself
/// and against `prior`), introduces no extra plunges, has no rapid into
/// standing stock, and keeps every cut (flat, sloped, arc, and plunge)
/// within one stepdown (#9118).
pub(super) fn accept_band_retry(prior: &[Move], main_band: &[Move], retry_band: &[Move], p: &ContourParams) -> bool {
    if band_has_crossing(retry_band) || (!prior.is_empty() && moves_cross_prior(retry_band, prior)) {
        return false;
    }
    let plunges = |ms: &[Move]| ms.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    if plunges(retry_band) > plunges(main_band) {
        return false;
    }
    cand_safe_in_stock(prior, retry_band, p)
}

/// Does every flat feed in `cand` cut at most one stepdown?
pub(super) fn cand_flat_feeds_within_step(prior_moves: &[Move], cand: &[Move], p: &ContourParams) -> bool {
    cand_stock_ok(prior_moves, cand, p, false)
}

/// Are all candidate moves safe in stock: no rapid into uncut stock,
/// and every cut (flat feed, sloped feed, arc, and plunge) cuts at most
/// one stepdown?
pub(super) fn cand_safe_in_stock(prior_moves: &[Move], cand: &[Move], p: &ContourParams) -> bool {
    cand_stock_ok(prior_moves, cand, p, true)
}

#[cfg(test)]
pub(super) fn accept_band_retry_with_budget(
    prior: &[Move],
    main_band: &[Move],
    retry_band: &[Move],
    p: &ContourParams,
    budget: usize,
) -> bool {
    let _budget = BudgetScope::enter(budget);
    accept_band_retry(prior, main_band, retry_band, p)
}

fn record_move(opened: &mut Opened, m: &Move, budget: &mut usize) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    opened.read_slice(std::slice::from_ref(m));
    if m.kind != MoveKind::Rapid && (m.to.z - m.from.z).abs() > 1e-9 {
        for (a, b) in m.segments3(CHORD) {
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            let low = if b.z <= a.z { b } else { a };
            let pt = Point3::new(low.x, low.y, low.z);
            opened.read_slice(&[Move::new(MoveKind::Plunge, pt, pt, None)]);
        }
    }
    true
}

fn sloped_segment_exceeds(
    opened: &Opened,
    top: f64,
    limit_z_diff: f64,
    tool_r: f64,
    a: Point3,
    b: Point3,
    budget: &mut usize,
) -> bool {
    let step_xy = (tool_r * 0.25).max(0.25);
    let len = (b.x - a.x).hypot(b.y - a.y);
    let n_z = ((b.z - a.z).abs() / 0.005).ceil();
    let n = (len / step_xy).ceil().max(n_z).clamp(1.0, 256.0) as usize;
    let lerp = |t: f64| Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
    for k in 1..=n {
        if *budget == 0 {
            return true;
        }
        *budget -= 1;
        let q0 = lerp((k - 1) as f64 / n as f64);
        let q1 = lerp(k as f64 / n as f64);
        let z = q0.z.min(q1.z);
        if z < top - limit_z_diff - 1e-6 {
            let seg = [Point2::new(q0.x, q0.y), Point2::new(q1.x, q1.y)];
            if standing_sound(opened, top, z + limit_z_diff + 1e-6, tool_r, &[&seg], SLOPED_STOCK_ERODE, budget)
                > z + limit_z_diff + 1e-6
            {
                return true;
            }
        }
    }
    false
}

fn cand_stock_ok(prior_moves: &[Move], cand: &[Move], p: &ContourParams, check_all_cuts: bool) -> bool {
    let active = RETRY_BUDGET.with(Cell::get);
    let mut budget = active.unwrap_or(RETRY_WORK_BUDGET);
    let ok = cand_stock_ok_budgeted(prior_moves, cand, p, check_all_cuts, &mut budget);
    if active.is_some() {
        RETRY_BUDGET.with(|b| b.set(Some(budget)));
    }
    ok && budget > 0
}

fn cand_stock_ok_budgeted(
    prior_moves: &[Move],
    cand: &[Move],
    p: &ContourParams,
    check_all_cuts: bool,
    budget: &mut usize,
) -> bool {
    if *budget == 0 {
        return false;
    }
    let top = stock_ceiling(p);
    let tool_r = p.tool_diameter * 0.5;
    let mut opened = Opened::default();
    for m in prior_moves {
        if !record_move(&mut opened, m, budget) {
            return false;
        }
    }
    for m in cand {
        match m.kind {
            MoveKind::Rapid => {
                if check_all_cuts && m.to.z <= m.from.z + 1e-9 && m.to.z < top - 1e-6 {
                    for (a, b) in m.segments3(CHORD) {
                        if sloped_segment_exceeds(&opened, top, 0.0, tool_r, a, b, budget) {
                            return false;
                        }
                    }
                }
            }
            MoveKind::Feed => {
                if (m.from.z - m.to.z).abs() <= 1e-9 {
                    if m.to.z < top - p.stepdown - 1e-6 {
                        let segs = m.segments3(CHORD);
                        let mut pts = Vec::with_capacity(segs.len() + 1);
                        if let Some((a, _)) = segs.first() {
                            pts.push(Point2::new(a.x, a.y));
                        }
                        pts.extend(segs.iter().map(|(_, b)| Point2::new(b.x, b.y)));
                        let low = m.to.z + p.stepdown + 1e-6;
                        if standing_sound(&opened, top, low, tool_r, &[&pts], FLAT_STOCK_ERODE, budget) > low {
                            return false;
                        }
                    }
                } else if check_all_cuts && m.from.z.min(m.to.z) < top - p.stepdown - 1e-6 {
                    for (a, b) in m.segments3(CHORD) {
                        if sloped_segment_exceeds(&opened, top, p.stepdown, tool_r, a, b, budget) {
                            return false;
                        }
                    }
                }
                if !record_move(&mut opened, m, budget) {
                    return false;
                }
            }
            MoveKind::Plunge => {
                if check_all_cuts && m.to.z < top - p.stepdown - 1e-6 {
                    let q = Point2::new(m.to.x, m.to.y);
                    let cut_top = standing_sound(&opened, top, m.to.z + p.stepdown + 1e-6, tool_r, &[&[q, q]], SLOPED_STOCK_ERODE, budget).min(m.from.z);
                    if cut_top - m.to.z > p.stepdown + 1e-6 || *budget == 0 {
                        return false;
                    }
                }
                if !record_move(&mut opened, m, budget) {
                    return false;
                }
            }
        }
    }
    true
}
