//! 2D Contour under the V2 path planner (#7774, #7780): the job's inputs
//! for `machining2d::contour_v2_avoid`, built from the operation's
//! parameters and the job values that `generate` resolved, closed inside
//! DXF sketch walls, closed-region Boundary settings and 'Do not touch'
//! protection, each option that the V2 planner does not honour refused by
//! name, and the mark that holds the post.
//! Provenance: our own design records `docs/decisions/7774-v2-contour.md`
//! and `docs/decisions/7780-v2-contour-sources-boundaries.md`.

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Region};
use crate::links::Links;
use crate::machining2d::{self, ContourParams, GenError, Side, V2_CONTOUR, WallPass};
use crate::operation::contour_sketch::{SketchContourPlan, validate_plan};
use crate::operation::heights::ResolvedHeights;
use crate::operation::material::req_z;
use crate::operation::planner_choice::V2_EXPERIMENTAL;
use crate::operation::selection::SelectionGeometry;
use crate::operation::{AreaCtx, OpParams, apply_area_controls, contour_limit};
use crate::verify::AvoidSpec;

/// The job values that a V2 2D Contour reads, resolved once in `generate`.
pub(in crate::operation::generate) struct Job<'a> {
    /// The tool diameter.
    pub d: f64,
    pub hl: ResolvedHeights,
    pub links: Links,
    /// A 3+2 frame is set for the job.
    pub framed: bool,
    /// The rotated WCS of the job (#7781): the walls are already in its
    /// frame, and the wall passes are carried into it here.
    pub yaw: Option<crate::operation::wcs_yaw::WcsYaw>,
    /// The resolved DXF sketch plan, already in the job frame (#7780).
    pub sketch: Option<Result<SketchContourPlan, GenError>>,
    /// The resolved Boundary controls, already in the job frame (#7780).
    pub area: Option<AreaCtx>,
    /// The resolved 'Do not touch' items, already in the job frame (#7780).
    pub avoid: Option<&'a AvoidSpec>,
    pub flat_end_mill: bool,
}

/// The walls and the V2 path of one 2D Contour job. `selection` and
/// `passes` are the picked walls and the wall passes that `generate` resolved.
pub(in crate::operation::generate) fn plan_job(
    params: &OpParams,
    job: Job<'_>,
    selection: Option<Result<SelectionGeometry, GenError>>,
    passes: &[WallPass],
) -> Result<(Region, Toolpath), GenError> {
    let OpParams::Contour {
        floor_stock,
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
        floor_stock: *floor_stock,
        tilted: tilt.is_some() || job.framed,
        finish: finish.is_some() || finish_feed.is_some(),
        chain_overrides: chain_overrides.len(),
        sketch: job.sketch,
        area: job.area,
        avoid: job.avoid,
        flat_end_mill: job.flat_end_mill,
        selection,
        passes,
    };
    plan(cp, extras)
}

/// The options of the operation that live outside [`ContourParams`].
struct Extras<'a> {
    pub floor_stock: f64,
    pub tilted: bool,
    pub finish: bool,
    pub chain_overrides: usize,
    pub sketch: Option<Result<SketchContourPlan, GenError>>,
    pub area: Option<AreaCtx>,
    pub avoid: Option<&'a AvoidSpec>,
    pub flat_end_mill: bool,
    pub selection: Option<Result<SelectionGeometry, GenError>>,
    pub passes: &'a [WallPass],
}

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_CONTOUR} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// Resolve the closed inside wall region from a DXF sketch plan (#7780).
fn sketch_walls(plan: SketchContourPlan, cp: &ContourParams) -> Result<(Region, Vec<String>), GenError> {
    let comp = cp.links.approach.compensation;
    validate_plan(&plan, comp.in_control(), comp.label())?;
    if plan.items.iter().any(|i| !i.closed) {
        return Err(refuse("does not plan open chains yet: the kernel finish stage plans closed walls only"));
    }
    if plan.region_loops.is_empty() {
        return Err(refuse("needs a closed wall"));
    }
    if plan.items.iter().any(|i| i.eff_side != Some(Side::Inside)) {
        return Err(refuse("cuts the inside of walls only: an outside contour is not planned yet"));
    }
    if plan.items.iter().any(|i| !i.eff_climb) {
        return Err(refuse("does not plan conventional milling yet"));
    }
    for (i, a) in plan.region_loops.iter().enumerate() {
        for b in &plan.region_loops[i + 1..] {
            if !Region::new(vec![a.clone()])?.intersect(&Region::new(vec![b.clone()])?)?.is_empty() {
                return Err(refuse("does not plan sketch chains that nest or overlap yet: one region would cut the inner chain on its outside"));
            }
        }
    }
    Ok((Region::new(plan.region_loops)?, plan.notes))
}

/// The resolved inputs ready for `contour_v2_avoid`.
struct Resolved<'a> {
    region: Region,
    notes: Vec<String>,
    passes: &'a [WallPass],
    avoid: Option<&'a AvoidSpec>,
}

/// The walls of the job: picked closed rings or closed inside DXF sketch
/// rings, shaped by any closed-region Boundary settings, cut on their inside.
fn walls<'a>(e: Extras<'a>, cp: &ContourParams) -> Result<Resolved<'a>, GenError> {
    let refused = [
        (e.floor_stock != 0.0, "does not plan floor stock yet: set it to 0"),
        (e.tilted, "does not plan a 3+2 tilt yet: a tilted job plans a whole model, and V2 plans picked walls only"),
        (e.finish, "does not plan the finish sequence yet"),
        (e.chain_overrides > 0, "does not plan per-chain overrides yet"),
        (!e.flat_end_mill, "plans a flat end mill only"),
    ];
    if let Some((_, what)) = refused.iter().find(|(yes, _)| *yes) {
        return Err(refuse(what));
    }
    if e.area.as_ref().is_some_and(|c| c.open.is_some()) {
        return Err(refuse(
            "does not plan an open boundary yet: an open boundary rides an open chain, and the kernel finish stage plans closed walls only",
        ));
    }
    let (mut region, mut notes) = if let Some(plan_res) = e.sketch {
        sketch_walls(plan_res?, cp)?
    } else if let Some(selection) = e.selection {
        let (loops, runs, auto): (Vec<Loop>, _, _) = selection?;
        if !runs.is_empty() {
            return Err(refuse("does not plan open chains yet: the kernel finish stage plans closed walls only"));
        }
        if loops.is_empty() {
            return Err(refuse("needs a picked closed wall"));
        }
        let inside = match cp.side {
            Side::Inside => true,
            Side::Outside => false,
            Side::Auto => auto == machining2d::AutoSide::Inside,
        };
        if !inside {
            return Err(refuse("cuts the inside of walls only: an outside contour is not planned yet"));
        }
        (Region::new(loops)?, Vec::new())
    } else {
        return Err(refuse(
            "plans picked closed walls or closed inside DXF sketch walls only, not a whole model or the stock: a whole model or stock source cuts its outer wall on the outside",
        ));
    };
    if let Some(mut ctx) = e.area {
        ctx.contour_side(true);
        let limit = contour_limit::limit_of(Some(&ctx))?;
        region = apply_area_controls(region, Some(&ctx))?;
        if limit.is_some() {
            let confined = contour_limit::confine(region, Vec::new(), limit.as_ref())?;
            if !confined.runs.is_empty() {
                return Err(refuse(
                    "does not plan open chains yet: the Limit boundary cut a ring open, and the kernel finish stage plans closed walls only",
                ));
            }
            if confined.rings.is_empty() {
                return Err(GenError::Empty("the Limit boundary leaves no closed ring to machine".into()));
            }
            region = confined.rings;
            if let Some(n) = confined.note {
                notes.push(n);
            }
        }
    }
    Ok(Resolved { region, notes, passes: e.passes, avoid: e.avoid })
}

/// The walls and the V2 path of one job.
fn plan(cp: ContourParams, extras: Extras<'_>) -> Result<(Region, Toolpath), GenError> {
    let Resolved { region, notes, passes, avoid } = walls(extras, &cp)?;
    let cp = ContourParams { side: Side::Inside, ..cp };
    let mut path = machining2d::contour_v2_avoid(&cp, &region, passes, avoid)?;
    for n in notes {
        if !path.notes.contains(&n) {
            path.notes.push(n);
        }
    }
    path.notes.push(format!(
        "{V2_EXPERIMENTAL} the path kernel planned this 2D Contour; it can be shown and simulated, and it cannot be posted"
    ));
    Ok((region, path))
}

#[cfg(test)]
mod tests {
    use super::{ContourParams, Extras, Side, walls};
    use crate::geo2d::Point2;
    use crate::links::Links;
    use crate::machining2d::{AutoSide, Lead};
    use crate::machining3d::Entry3D;

    fn cp() -> ContourParams {
        ContourParams {
            tool_diameter: 6.0,
            stock_to_leave: 0.0,
            clearance_z: 10.0,
            retract_z: 2.0,
            top_z: 0.0,
            bottom_z: -5.0,
            stepdown: 5.0,
            feed: 600.0,
            plunge_feed: 200.0,
            climb: true,
            side: Side::Inside,
            lead: Lead::Arc { radius: 3.0 },
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 5.0,
            tab_height: 1.0,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            links: Links::PLANAR,
            picks: Default::default(),
            stock_footprint: None,
            stock_solid: None,
        }
    }

    fn none() -> Extras<'static> {
        Extras {
            floor_stock: 0.0,
            tilted: false,
            finish: false,
            chain_overrides: 0,
            sketch: None,
            area: None,
            avoid: None,
            flat_end_mill: true,
            selection: Some(Ok((Vec::new(), Vec::new(), AutoSide::Inside))),
            passes: &[],
        }
    }

    /// #7785, #7780: each option of the operation that V2 does not honour is
    /// refused by name, never dropped.
    #[test]
    fn each_app_option_that_v2_does_not_honour_is_refused_by_name() {
        let open = vec![vec![Point2::new(0.0, 0.0), Point2::new(5.0, 0.0)]];
        let cases: Vec<(Extras<'static>, &str)> = vec![
            (Extras { floor_stock: 0.1, ..none() }, "floor stock"),
            (Extras { tilted: true, ..none() }, "3+2 tilt"),
            (Extras { finish: true, ..none() }, "finish sequence"),
            (Extras { chain_overrides: 1, ..none() }, "per-chain overrides"),
            (Extras { flat_end_mill: false, ..none() }, "flat end mill only"),
            (Extras { selection: None, ..none() }, "not a whole model"),
            (Extras { selection: Some(Ok((Vec::new(), open, AutoSide::Inside))), ..none() }, "open chains"),
            (none(), "needs a picked closed wall"),
        ];
        let p = cp();
        for (e, what) in cases {
            let Err(err) = walls(e, &p) else { panic!("{what}: not refused") };
            let text = err.to_string();
            assert!(text.contains(what) && text.contains("DEBUGGING V2 PATHS"), "{what}: {text}");
        }
    }
}
