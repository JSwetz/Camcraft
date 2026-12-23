//! 2D Contour under the V2 path planner (#7774): the job's inputs for
//! `machining2d::contour_v2`, built from the operation's parameters and the
//! job values that `generate` resolved, each option that the V2 planner does
//! not honour refused by name, and the mark that holds the post.
//! Provenance: our own design record `docs/decisions/7774-v2-contour.md`.

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Region};
use crate::links::Links;
use crate::machining2d::{self, ContourFinish, ContourParams, GenError, Side, V2_CONTOUR, WallPass};
use crate::operation::OpParams;
use crate::operation::heights::ResolvedHeights;
use crate::operation::material::req_z;
use crate::operation::planner_choice::V2_EXPERIMENTAL;
use crate::operation::selection::SelectionGeometry;

/// The job values that each V2 kind reads, resolved once in `generate`.
pub(in crate::operation::generate) struct Job {
    /// The tool diameter.
    pub d: f64,
    pub hl: ResolvedHeights,
    pub links: Links,
    /// A 3+2 frame is set for the job.
    pub framed: bool,
    /// The rotated WCS of the job (#7781): the walls are already in its
    /// frame, and the wall passes are carried into it here.
    pub yaw: Option<crate::operation::wcs_yaw::WcsYaw>,
    pub sketch: bool,
    pub boundary: bool,
    pub avoid: bool,
    pub flat_end_mill: bool,
}

/// The walls and the V2 path of one 2D Contour job. `selection` and
/// `passes` are the picked walls and the wall passes that `generate` resolved.
pub(in crate::operation::generate) fn plan_job(
    params: &OpParams,
    job: Job,
    selection: Option<Result<SelectionGeometry, GenError>>,
    passes: &[WallPass],
) -> Result<(Region, Toolpath), GenError> {
    let OpParams::Contour {
        // Folded into `job.hl.bottom` by `heights::resolve_params_with` (`floor_stock::offset`).
        floor_stock: _,
        stock_to_leave,
        stepdown,
        feed,
        plunge_feed,
        climb,
        side,
        lead,
        tolerance,
        tab_count,
        tab_width,
        tab_height,
        entry,
        helix_radius,
        blend_turns,
        blend_radius,
        picks,
        finish,
        finish_feed,
        tilt,
        chain_overrides,
        ..
    } = params
    else {
        return Err(GenError::Invalid("the V2 2D Contour planner was called for a different operation kind".to_string()));
    };
    let cp = ContourParams {
        tool_diameter: job.d,
        stock_to_leave: *stock_to_leave,
        clearance_z: job.hl.clearance,
        retract_z: req_z(job.hl.retract, "Retract Z")?,
        top_z: req_z(job.hl.top, "Top of Part Z")?,
        bottom_z: req_z(job.hl.bottom, "Bottom of Part Z")?,
        stepdown: *stepdown,
        feed: *feed,
        plunge_feed: *plunge_feed,
        climb: *climb,
        side: *side,
        lead: *lead,
        tolerance: *tolerance,
        tab_count: *tab_count,
        tab_width: *tab_width,
        tab_height: *tab_height,
        entry: *entry,
        helix_radius: *helix_radius,
        blend_turns: *blend_turns,
        blend_radius: *blend_radius,
        links: job.links,
        picks: picks.clone(),
        stock_footprint: None,
        stock_solid: None,
    };
    // #7781: the cached passes are in the setup frame; the walls are in the
    // frame of the rotated WCS, so the passes go there the same way.
    let turned: Vec<WallPass>;
    let passes = match job.yaw {
        Some(yw) => {
            turned = passes.iter().map(|p| WallPass { moves: yw.enter_moves(&p.moves), leave: p.leave }).collect();
            &turned[..]
        }
        None => passes,
    };
    let extras = Extras {
        tilted: tilt.is_some() || job.framed,
        finish: *finish,
        finish_feed: *finish_feed,
        chain_overrides: chain_overrides.len(),
        sketch: job.sketch,
        boundary: job.boundary,
        avoid: job.avoid,
        flat_end_mill: job.flat_end_mill,
        selection,
        passes,
    };
    plan(cp, extras)
}

/// The options of the operation that live outside [`ContourParams`].
struct Extras<'a> {
    pub tilted: bool,
    pub finish: Option<ContourFinish>,
    pub finish_feed: Option<f64>,
    pub chain_overrides: usize,
    pub sketch: bool,
    pub boundary: bool,
    pub avoid: bool,
    pub flat_end_mill: bool,
    pub selection: Option<Result<SelectionGeometry, GenError>>,
    pub passes: &'a [WallPass],
}

/// The job settings that no V2 kind honours yet (#7786): the text of the
/// first one set, after the operation's lead.
pub(super) fn common_refusal(
    floor_stock: f64,
    tilted: bool,
    sketch: bool,
    boundary: bool,
    avoid: bool,
    flat_end_mill: bool,
) -> Option<&'static str> {
    [
        (floor_stock != 0.0, "does not plan floor stock yet: set it to 0"),
        (tilted, "does not plan a 3+2 tilt yet"),
        (sketch, "does not plan a DXF sketch source yet"),
        (boundary, "does not plan Boundary settings (an open boundary too) yet"),
        (avoid, "does not plan 'Do not touch' items yet"),
        (!flat_end_mill, "plans a flat end mill only"),
    ]
    .into_iter()
    .find_map(|(yes, what)| yes.then_some(what))
}

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_CONTOUR} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

struct Walls<'a> {
    region: Region,
    passes: &'a [WallPass],
    finish: Option<ContourFinish>,
    finish_feed: Option<f64>,
}

/// The walls of the job: picked closed rings, cut on their inside.
fn walls(e: Extras<'_>, side: Side) -> Result<Walls<'_>, GenError> {
    if e.tilted {
        return Err(refuse("does not plan a 3+2 tilt yet: a tilted job plans a whole model, and V2 plans picked walls only"));
    }
    // The tilt is refused above with the Contour's own text, and floor_stock
    // is already folded into `job.hl.bottom`.
    if let Some(what) = common_refusal(0.0, false, e.sketch, e.boundary, e.avoid, e.flat_end_mill) {
        return Err(refuse(what));
    }
    if e.chain_overrides > 0 {
        return Err(refuse("does not plan per-chain overrides yet"));
    }
    let Some(selection) = e.selection else {
        return Err(refuse("plans picked closed walls only, not a whole model or the stock"));
    };
    let (loops, runs, auto): (Vec<Loop>, _, _) = selection?;
    if !runs.is_empty() {
        return Err(refuse("does not plan open chains yet"));
    }
    if loops.is_empty() {
        return Err(refuse("needs a picked closed wall"));
    }
    let inside = match side {
        Side::Inside => true,
        Side::Outside => false,
        Side::Auto => auto == machining2d::AutoSide::Inside,
    };
    if !inside {
        return Err(refuse("cuts the inside of walls only: an outside contour is not planned yet"));
    }
    Ok(Walls { region: Region::new(loops)?, passes: e.passes, finish: e.finish, finish_feed: e.finish_feed })
}

/// The walls and the V2 path of one job.
fn plan(cp: ContourParams, extras: Extras<'_>) -> Result<(Region, crate::cl::Toolpath), GenError> {
    let w = walls(extras, cp.side)?;
    let cp = ContourParams { side: Side::Inside, ..cp };
    let mut path = match w.finish {
        Some(f) => machining2d::contour_v2_finish(&cp, &w.region, w.passes, &f, w.finish_feed)?,
        None => {
            if let Some(why) = machining2d::finish_feed_refusal(w.finish_feed) {
                return Err(GenError::Invalid(why));
            }
            machining2d::contour_v2(&cp, &w.region, w.passes)?
        }
    };
    path.notes.push(format!(
        "{V2_EXPERIMENTAL} the path kernel planned this 2D Contour; it can be shown and simulated, and it cannot be posted"
    ));
    Ok((w.region, path))
}

#[cfg(test)]
mod tests {
    use super::{Extras, Side, walls};
    use crate::geo2d::Point2;
    use crate::machining2d::AutoSide;

    fn none() -> Extras<'static> {
        Extras {
            tilted: false,
            finish: None,
            finish_feed: None,
            chain_overrides: 0,
            sketch: false,
            boundary: false,
            avoid: false,
            flat_end_mill: true,
            selection: Some(Ok((Vec::new(), Vec::new(), AutoSide::Inside))),
            passes: &[],
        }
    }

    /// #7785: each option of the operation that V2 does not honour is
    /// refused by name, never dropped.
    #[test]
    fn each_app_option_that_v2_does_not_honour_is_refused_by_name() {
        let open = vec![vec![Point2::new(0.0, 0.0), Point2::new(5.0, 0.0)]];
        let cases: Vec<(Extras<'static>, &str)> = vec![
            (Extras { tilted: true, ..none() }, "3+2 tilt"),
            (Extras { chain_overrides: 1, ..none() }, "per-chain overrides"),
            (Extras { sketch: true, ..none() }, "DXF sketch"),
            (Extras { boundary: true, ..none() }, "Boundary settings"),
            (Extras { avoid: true, ..none() }, "'Do not touch'"),
            (Extras { flat_end_mill: false, ..none() }, "flat end mill only"),
            (Extras { selection: None, ..none() }, "not a whole model"),
            (Extras { selection: Some(Ok((Vec::new(), open, AutoSide::Inside))), ..none() }, "open chains"),
            (none(), "needs a picked closed wall"),
        ];
        for (e, what) in cases {
            let Err(err) = walls(e, Side::Inside) else { panic!("{what}: not refused") };
            let text = err.to_string();
            assert!(text.contains(what) && text.contains("DEBUGGING V2 PATHS"), "{what}: {text}");
        }
    }
}
