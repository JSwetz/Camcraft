//! Holding tabs on the V2 2D Contour (#7778): below `bottom_z + tab_height`
//! each lap is split into keeps around `tab_count` evenly spaced bridges of
//! width `tab_width` (tool-centre window at least `tab_width + D`, grown until
//! the Euclidean bridge holds), keeping the kernel-proved lead in at the seam
//! and lead out at the end, and riding over each tab at `tab_top + TAB_RIDE_LIFT`
//! along the ring that the tab-top level already cleared (#7117). Provenance:
//! our own design record `docs/decisions/7778-v2-contour-stock-tabs-finish.md`
//! and `docs/decisions/7117-contour-tab-ride.md`.

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use camcraft_pathkernel::finish::FinishLap;
use camcraft_pathkernel::recipe_contour::ContourArcs;

use super::super::arcs::{fit_arcs_sided, push_segs};
use super::super::contour_params::ContourParams;
use super::super::contour_tab_ride::TAB_RIDE_LIFT;
use super::super::ring::{Ring, tab_window};
use super::super::tab_bridge::{SLACK, poly_dist};
use super::{GenError, arcs, refuse};

/// Height tolerance matching `ContourParams::ring_levels`.
const Z_TOL: f64 = 1e-6;
/// Growth rounds before a tab bridge that cannot fit holds the lap.
const ROUNDS: usize = 64;

/// True when `z` lies strictly below the tab top of a tabbed contour.
pub(super) fn is_tabbed(cp: &ContourParams, z: f64) -> bool {
    cp.tab_count > 0 && cp.tab_height > Z_TOL && z < cp.bottom_z + cp.tab_height - Z_TOL
}

/// The fitted tab windows `(from, to)` along a lap ring, or a note explaining
/// why the lap stays uncut below the tab top so the part stays held.
pub(super) enum TabWindows {
    Cut(Vec<(f64, f64)>),
    Held(String),
}

/// Fits `cp.tab_count` evenly spaced tab windows on `ring`, keeping the seam
/// (`0.0` / `ring.len`) strictly outside every window so the kernel-proved
/// leads stay intact, and growing any window whose Euclidean bridge is under
/// `tab_width + D`.
pub(super) fn fit_windows(ring: &Ring, cp: &ContourParams) -> TabWindows {
    let l = ring.len;
    let n = cp.tab_count as usize;
    let need = tab_window(cp.tab_width, cp.tool_diameter);
    let top = cp.bottom_z + cp.tab_height;
    let held = |why: &str| {
        TabWindows::Held(format!(
            "tabs: {why}; the lap stays uncut under Z{top:.3} so the part stays held"
        ))
    };
    if n == 0 || !(l > 0.0 && l.is_finite()) || !(need > 0.0 && need.is_finite()) {
        return held("the lap or tab width is not a valid length");
    }
    if (n as f64) * need >= l {
        return held("the tab windows fill the lap");
    }
    let spacing = l / n as f64;
    let hw = need * 0.5;
    let mut windows: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let c = (i as f64 + 0.5) * spacing;
            (c - hw, c + hw)
        })
        .collect();
    for _ in 0..ROUNDS {
        // Keep the seam strictly outside every tab window and keep adjacent
        // windows disjoint so every keep has positive length.
        if windows.first().is_none_or(|w| w.0 <= Z_TOL)
            || windows.last().is_none_or(|w| w.1 >= l - Z_TOL)
            || windows.windows(2).any(|pair| pair[0].1 + Z_TOL >= pair[1].0)
        {
            return held("the grown tab windows fill the lap");
        }
        let mut grew = false;
        for i in 0..n {
            let (a, b) = windows[i];
            let prev_start = if i == 0 { 0.0 } else { windows[i - 1].1 };
            let next_end = if i + 1 < n { windows[i + 1].0 } else { l };
            let before = ring.arc_between((a - need).max(prev_start), a);
            let after = ring.arc_between(b, (b + need).min(next_end));
            let gap = poly_dist(&before, &after);
            if gap.is_nan() || gap < need - SLACK {
                let deficit = if gap.is_nan() { need * 0.1 } else { (need - gap).max(need * 0.01) };
                windows[i].0 -= deficit * 0.5;
                windows[i].1 += deficit * 0.5;
                grew = true;
            }
        }
        if !grew {
            return TabWindows::Cut(windows);
        }
    }
    held("the tab bridge did not converge within the growth limit")
}

/// Ring and tab windows `(from, to)` fitted for one tabbed lap.
pub(super) type TabFit = (Ring, Vec<(f64, f64)>);

/// Fits tab windows for `lap`, refusing an unclosed lap by name, recording
/// any held note once in `held_notes`, and returning `None` when the lap must
/// stay uncut below the tab top.
pub(super) fn fit_lap(
    lap: &FinishLap,
    cp: &ContourParams,
    held_notes: &mut Vec<String>,
) -> Result<Option<TabFit>, GenError> {
    let pts = lap.lap();
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else {
        return Err(refuse("cannot plan tabs on an unclosed lap"));
    };
    if pts.len() < 2 || (first.x - last.x).hypot(first.y - last.y) > Z_TOL {
        return Err(refuse("cannot plan tabs on an unclosed lap"));
    }
    let ring = Ring::new(pts.to_vec());
    match fit_windows(&ring, cp) {
        TabWindows::Cut(windows) => Ok(Some((ring, windows))),
        TabWindows::Held(note) => {
            if !held_notes.contains(&note) {
                held_notes.push(note);
            }
            Ok(None)
        }
    }
}

/// Emits one tabbed lap: the kernel-proved lead in, each keep arc-fitted at
/// `z`, a ride over each tab at `tab_top + TAB_RIDE_LIFT` (or a retract hop
/// when the tab is as tall as the cut), and the kernel-proved lead out.
/// Returns the cut polylines (excluding tab bridges) for link proofs.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_lap(
    b: &mut PathBuilder,
    cp: &ContourParams,
    lap: &FinishLap,
    run: &ContourArcs,
    ring: &Ring,
    windows: &[(f64, f64)],
    z: f64,
    levels: &[f64],
) -> Vec<Vec<Point2>> {
    let tab_top = cp.bottom_z + cp.tab_height;
    let whole_top = levels.iter().any(|&lz| (lz - tab_top).abs() <= Z_TOL);
    let ride_z = (tab_top + TAB_RIDE_LIFT).min(cp.retract_z);
    let can_ride = whole_top && tab_top >= z - Z_TOL && ride_z <= cp.retract_z + Z_TOL;

    let lf = cp.links.approach.lead_feed(cp.feed);
    let mut cut_runs: Vec<Vec<Point2>> = Vec::with_capacity(windows.len() + 3);
    if !run.lead_in.is_empty() {
        arcs(b, &run.lead_in, z, lf);
    } else if let Some(seam) = lap.lead_in().last() {
        let to = Point3::new(seam.x, seam.y, z);
        if (to.x - b.at().x).hypot(to.y - b.at().y) > 0.0 || to.z != b.at().z {
            b.push(MoveKind::Feed, to, Some(lf));
        }
    }
    if lap.lead_in().len() > 1 {
        cut_runs.push(lap.lead_in().to_vec());
    }

    let n = windows.len();
    for i in 0..=n {
        let from = if i == 0 { 0.0 } else { windows[i - 1].1 };
        let to = if i < n { windows[i].0 } else { ring.len };
        let poly = ring.arc_between(from, to);
        if poly.len() >= 2 {
            let segs = fit_arcs_sided(&poly, cp.tolerance, Some(!lap.island()));
            push_segs(b, &segs, z, cp.feed);
            cut_runs.push(poly);
        }
        if i < n {
            let (ta, tb) = windows[i];
            let cur = b.at();
            let next_pt = ring.at(tb);
            if can_ride {
                b.push(MoveKind::Feed, Point3::new(cur.x, cur.y, ride_z), Some(cp.feed));
                let over = ring.arc_between(ta, tb);
                let over_segs = fit_arcs_sided(&over, cp.tolerance, Some(!lap.island()));
                push_segs(b, &over_segs, ride_z, cp.feed);
                b.push(MoveKind::Feed, Point3::new(next_pt.x, next_pt.y, ride_z), Some(cp.feed));
            } else {
                b.push(MoveKind::Feed, Point3::new(cur.x, cur.y, cp.retract_z), Some(cp.feed));
                b.push(MoveKind::Rapid, Point3::new(next_pt.x, next_pt.y, cp.retract_z), None);
            }
            b.push(MoveKind::Plunge, Point3::new(next_pt.x, next_pt.y, z), Some(cp.plunge_feed));
        }
    }

    if !run.lead_out.is_empty() {
        arcs(b, &run.lead_out, z, lf);
    } else if let Some(&(out, lift)) = lap.lead_out().last() {
        let to = Point3::new(out.x, out.y, z + lift);
        if (to.x - b.at().x).hypot(to.y - b.at().y) > 0.0 || to.z != b.at().z {
            b.push(MoveKind::Feed, to, Some(lf));
        }
    }
    let out_xy: Vec<Point2> = lap.lead_out().iter().map(|q| q.0).collect();
    if out_xy.len() > 1 {
        cut_runs.push(out_xy);
    }
    cut_runs
}
