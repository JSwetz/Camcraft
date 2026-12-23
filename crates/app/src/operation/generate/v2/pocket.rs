//! 2D Pocket under the V2 path planner (#7786): the job's inputs for
//! `machining2d::pocket_v2`, built from the operation's parameters and the
//! job values that `generate` resolved, each option that the V2 planner
//! does not honour refused by name, and the mark that holds the post.
//! Provenance: our own design record `docs/decisions/7786-v2-pocket.md`.

use crate::cl::Toolpath;
use crate::geo2d::Region;
use crate::links::Links;
use crate::machining2d::{self, CornerRelief, GenError, PassStart, PocketParams, PocketStrategy, V2_POCKET};
use crate::operation::OpParams;
use crate::operation::material::req_z;
use crate::operation::planner_choice::V2_EXPERIMENTAL;

use super::contour::{Job, common_refusal};

/// The parameters of the operation, with the values that the job resolved
/// (`d`, `links` and the four `heights`: clearance, retract, top, bottom),
/// and its options outside [`PocketParams`], as an operation alone gives
/// them: the values of the job in [`Extras`] are at "not set". Each field
/// is named here: it is read or refused, never dropped.
fn of_params(params: &OpParams, d: f64, links: Links, heights: (f64, Option<f64>, f64, f64)) -> Result<(PocketParams, Extras<'_>), GenError> {
    let OpParams::Pocket {
        floor_stock,
        stepover,
        stock_to_leave,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown,
        feed,
        plunge_feed,
        climb,
        strategy,
        entry,
        helix_radius,
        links: _,
        optimal_load,
        blend_turns,
        blend_radius,
        rest,
        corner_relief,
        tilt,
        pass_start,
        picks,
    } = params
    else {
        return Err(GenError::Invalid("the V2 2D Pocket planner was called for a different operation kind".to_string()));
    };
    let (clearance_z, retract_z, top_z, bottom_z) = heights;
    let stock_top = links.approach.stock_top;
    let pp = PocketParams {
        links,
        tool_diameter: d,
        stepover: *stepover,
        stock_to_leave: *stock_to_leave,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown: *stepdown,
        feed: *feed,
        plunge_feed: *plunge_feed,
        climb: *climb,
        strategy: *strategy,
        entry: *entry,
        helix_radius: *helix_radius,
        optimal_load: *optimal_load,
        blend_turns: *blend_turns,
        blend_radius: *blend_radius,
    };
    let extras = Extras {
        floor_stock: *floor_stock,
        tilted: tilt.is_some(),
        yawed: false,
        sketch: false,
        boundary: false,
        avoid: false,
        flat_end_mill: true,
        rest: rest.is_some(),
        pass_start: *pass_start,
        picks: *picks != Default::default(),
        corner_relief,
        stock_top,
    };
    Ok((pp, extras))
}

/// True when V2 refuses no setting of this 2D Pocket by itself (#7786), so
/// a V2 path of it can exist: the stamp (#8181) reads it. A refused setting
/// keeps the v1 path current under V2, as for a kind that V2 does not plan.
pub(in crate::operation) fn settings_planned(params: &OpParams) -> bool {
    let OpParams::Pocket { mut links, .. } = *params else { return false };
    links.approach.stock_top = None; // a value of the job, not a setting
    of_params(params, 1.0, links, (0.0, None, 0.0, 0.0))
        .is_ok_and(|(p, e)| check(&p, &e).is_ok() && machining2d::pocket_v2_settings(&p, e.corner_relief))
}

/// The walls and the V2 path of one 2D Pocket job. `region` gives the
/// walls; it runs after each refusal of the kind, so that no region control
/// runs for a job that V2 refuses (#7797 review).
pub(in crate::operation::generate) fn plan_job(
    params: &OpParams,
    job: Job,
    region: impl FnOnce() -> Result<Region, GenError>,
) -> Result<(Region, Toolpath), GenError> {
    if matches!(params, OpParams::Pocket { strategy: PocketStrategy::Adaptive, .. }) {
        return Err(GenError::Invalid(crate::operation::POCKET_ADAPTIVE_RETIRED.into()));
    }
    let heights = (job.hl.clearance, job.hl.retract, req_z(job.hl.top, "Top of Part Z")?, req_z(job.hl.bottom, "Bottom of Part Z")?);
    let (pp, own) = of_params(params, job.d, job.links, heights)?;
    let extras = Extras {
        tilted: own.tilted || job.framed,
        yawed: job.yaw.is_some(),
        sketch: job.sketch,
        boundary: job.boundary,
        avoid: job.avoid,
        flat_end_mill: job.flat_end_mill,
        ..own
    };
    check(&pp, &extras)?;
    let walls = region()?;
    let path = plan(&pp, &walls, &extras)?;
    Ok((walls, path))
}

/// The options of the operation that live outside [`PocketParams`].
struct Extras<'a> {
    pub floor_stock: f64,
    pub tilted: bool,
    pub yawed: bool,
    pub sketch: bool,
    pub boundary: bool,
    pub avoid: bool,
    pub flat_end_mill: bool,
    pub rest: bool,
    pub pass_start: PassStart,
    pub picks: bool,
    pub corner_relief: &'a CornerRelief,
    /// The top of the job's stock, in the frame of the parameters.
    pub stock_top: Option<f64>,
}

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_POCKET} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// Each option of the job that V2 does not plan, refused by name.
fn check(p: &PocketParams, e: &Extras<'_>) -> Result<(), GenError> {
    if e.yawed {
        return Err(refuse("does not plan a rotated WCS yet"));
    }
    if let Some(what) = common_refusal(e.floor_stock, e.tilted, e.sketch, e.boundary, e.avoid, e.flat_end_mill) {
        return Err(refuse(what));
    }
    if e.rest {
        return Err(refuse("does not plan rest machining yet"));
    }
    if e.pass_start != PassStart::Auto {
        return Err(refuse("does not plan a pass start side yet: set it to Auto"));
    }
    if e.picks {
        return Err(refuse("does not plan start or exit picks yet"));
    }
    // Stock over the first level is material that the ladder does not plan:
    // it is never assumed cleared.
    if e.stock_top.is_some_and(|s| s > p.top_z + 1e-6) {
        return Err(refuse("does not plan stock above Top of Part yet: raise Top of Part to the stock top"));
    }
    Ok(())
}

/// The V2 path of one job over `walls`, after [`check`].
fn plan(p: &PocketParams, walls: &Region, e: &Extras<'_>) -> Result<Toolpath, GenError> {
    let mut path = machining2d::pocket_v2(p, walls, e.corner_relief)?;
    path.notes.push(format!(
        "{V2_EXPERIMENTAL} the path kernel planned this 2D Pocket; it can be shown and simulated, and it cannot be posted"
    ));
    Ok(path)
}
