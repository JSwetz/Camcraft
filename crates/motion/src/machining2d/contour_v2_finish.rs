//! Radial finish sequence of the V2 2D Contour (#7778): rough band,
//! finishing bands and spring passes, each planned with `contour_v2` at its
//! own radial allowance (`finish_schedule`), carrying every finished band's
//! cuts into the next band's cleared passes so each band is proved against
//! what the bands before it removed. Provenance: our own design record
//! `docs/decisions/7778-v2-contour-stock-tabs-finish.md` and `contour_finish.rs`.

use crate::cl::Toolpath;

use super::super::contour_finish::{
    BandKind, ContourFinish, append_band, finish_feed_refusal, finish_schedule, in_band,
};
use super::super::contour_params::ContourParams;
use super::super::face::GenError;
use super::{ContourJob, WallPass, contour_v2};

/// Plans the radial finish sequence (`finish`) of a V2 2D Contour on `job`
/// after `job.passes` cleared the cavity or outer band. The rough band cuts at
/// `cp.feed`, the finishing and spring bands at `finish_feed.unwrap_or(cp.feed)`,
/// rising to `cp.clearance_z` between bands. Each band appends its moves as a
/// cleared [`WallPass`] at its own radial allowance for the bands that follow.
pub fn contour_v2_finish(
    cp: &ContourParams,
    job: ContourJob<'_>,
    finish: &ContourFinish,
    finish_feed: Option<f64>,
) -> Result<Toolpath, GenError> {
    cp.validate()?;
    if let Some(why) = finish_feed_refusal(finish_feed) {
        return Err(GenError::Invalid(why));
    }
    if cp.links.approach.compensation.in_control() {
        let name = cp.links.approach.compensation.label();
        return Err(GenError::Invalid(format!(
            "the finish sequence cuts picked closed rings, picked open runs or a whole-model source, not {name} compensation - choose In computer; turn the finish sequence off"
        )));
    }
    if cp.tab_count > 0 {
        return Err(GenError::Invalid(
            "the finish sequence cuts picked closed rings, picked open runs or a whole-model source, not tabs - set the tab count to 0; turn the finish sequence off"
                .into(),
        ));
    }
    let bands = finish_schedule(cp.stock_to_leave, finish)?;
    let levels = cp.levels()?.len();
    if let Some(why) = finish.work_refusal(levels) {
        return Err(GenError::Invalid(why));
    }
    let count = bands.len();
    let mut prior: Vec<WallPass> = job.passes.to_vec();
    let mut path = Toolpath::new(Vec::new());
    let mut last_band: Option<(f64, f64, Toolpath)> = None;
    for (k, band) in bands.iter().enumerate() {
        crate::cancel::check_inner()?;
        let mut bp = cp.clone();
        bp.stock_to_leave = band.leave;
        if band.kind != BandKind::Rough {
            bp.feed = finish_feed.unwrap_or(cp.feed);
        }
        // A spring pass (or zero-allowance repeat at the exact same leave)
        // replays the already-proved trajectory, cloning as-is when planned at
        // the same feed or updating only flat cut/lead feeds while preserving
        // `plunge_feed` on Z-changing descent moves.
        let next = if let Some((prev_leave, prev_feed, prev_path)) = &last_band
            && (band.leave - *prev_leave).abs() <= 1e-9
        {
            if (bp.feed - *prev_feed).abs() <= 1e-9 {
                prev_path.clone()
            } else {
                let prev_lf = bp.links.approach.lead_feed(*prev_feed);
                let new_lf = bp.links.approach.lead_feed(bp.feed);
                let mut replay = prev_path.clone();
                for m in &mut replay.moves {
                    if m.kind == crate::cl::MoveKind::Feed && (m.to.z - m.from.z).abs() <= 1e-9 {
                        if m.feed.is_some_and(|f| (f - *prev_feed).abs() <= 1e-9) {
                            m.feed = Some(bp.feed);
                        } else if m.feed.is_some_and(|f| (f - prev_lf).abs() <= 1e-9) {
                            m.feed = Some(new_lf);
                        }
                    }
                }
                replay
            }
        } else {
            let planned = contour_v2(&bp, ContourJob { walls: job.walls, stock: job.stock, passes: &prior })
                .map_err(|e| in_band(e, k + 1, count, band).after_moves(&path.moves))?;
            prior.push(WallPass { moves: planned.moves.clone(), leave: band.leave });
            last_band = Some((band.leave, bp.feed, planned.clone()));
            planned
        };
        append_band(&mut path, next, cp.clearance_z);
    }
    Ok(path)
}
