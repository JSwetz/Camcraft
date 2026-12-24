//! 2D Contour of inside walls (and outside, #7775) on the path kernel (#7774): the level ladder,
//! the passes that earlier operations cut as the recipe's `cleared` input,
//! `contour_recipe` for each level, and the arcs as moves. Provenance: our
//! own design record `docs/decisions/7774-v2-contour.md`; the offset and
//! dilation-erosion of polygon geometry (Minkowski operations, de Berg et
//! al., Computational Geometry, ch. 13); G0/G1/G2/G3 of RS-274 / ISO 6983.

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use camcraft_pathkernel::boundary::corner_places;
use camcraft_pathkernel::finish::{FINISH_SWEPT_NOT_CUT, FINISH_UNCLEARED};
use camcraft_pathkernel::fit::{FitArc, FitPart};
use camcraft_pathkernel::recipe_contour::{ContourCleared, ContourEntry, ContourLeads, ContourPlan, ContourRecipe, contour_recipe};
use camcraft_pathkernel::{Bounds, MaterialSide, PlannerEngine, Selection, ToolShape, Verdict, WorkPlane, region};

use super::contour_params::{ContourParams, Lead, Side};
use super::face::GenError;
use super::kernel_region::selection_of_area;

/// The text that leads each refusal that names a feature.
pub const V2_CONTOUR: &str = "V2 contour";
/// Refusal reason: no earlier pass shows the wall cleared.
pub const V2_NOT_ROUGHED: &str = "V2 contour needs the wall roughed first";
/// How the user gets the old planner back, at the end of each refusal.
const V2_OFF: &str = "(turn DEBUGGING V2 PATHS off for the old planner)";

/// The cutting moves of one earlier operation with a flat tool of this
/// tool's diameter, already raised to the column that it surely removed,
/// and the stock that it keeps on the walls.
#[derive(Clone, Debug)]
pub struct WallPass {
    pub moves: Vec<Move>,
    pub leave: f64,
}

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_CONTOUR} {what} {V2_OFF}"))
}

/// The lead of the lap, or the refusal of each parameter that the V2 path
/// planner does not honour. Each field is named, so a new field does not
/// compile until its author decides.
fn supported(cp: &ContourParams) -> Result<comp::LapLead, GenError> {
    let ContourParams {
        tool_diameter: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb,
        side,
        lead,
        tolerance: _,
        tab_count: _,
        tab_width: _,
        tab_height: _,
        entry,
        helix_radius: _,
        blend_turns,
        blend_radius: _,
        links,
        picks,
        stock_footprint: _,
        stock_solid,
    } = cp;
    if stock_solid.is_some() {
        return Err(refuse("does not plan the stock start of a whole-model contour yet"));
    }
    // #7775: an outside contour (Auto means Outside here) laps the part
    // walls; the V2 span of the control's compensation is proved inside only.
    if *side != Side::Inside && super::contour_comp::wanted(cp) {
        return Err(refuse("does not plan cutter compensation on an outside contour yet: choose In computer"));
    }
    if !*climb {
        return Err(refuse("does not plan conventional milling yet"));
    }
    // #8183: the kernel entry stage plans a ramp or a helix in cleared
    // material (`entry::asked`); no stage proves an arc ramp yet.
    if *entry == Entry3D::Arc {
        return Err(refuse(&format!("does not plan an arc entry yet: {}", entry::NO_ARC)));
    }
    if *blend_turns {
        return Err(refuse("does not plan turning-point blends yet"));
    }
    if !picks.start.is_empty() {
        return Err(refuse("does not plan a picked start point yet"));
    }
    if !picks.exit.is_empty() {
        return Err(refuse("does not plan a picked exit point yet"));
    }
    if !picks.tabs.is_empty() {
        return Err(refuse("does not plan stated tab positions yet: use the tab count"));
    }
    links::supported(links)?;
    // #7779: under In control and Wear, the Perpendicular lead, by the
    // door of the old planner's compensation.
    if let Some(length) = comp::line_lead(cp)? {
        return Ok(comp::LapLead::Line(length));
    }
    // #8182: the finish stage proves each lead shape (a straight lead of
    // length 0 is no lead, as the old planner reads it).
    Ok(match *lead {
        Lead::Arc { radius } => comp::LapLead::Arc(radius),
        Lead::Tangential { radius } => comp::LapLead::Half(radius),
        Lead::Perpendicular { length } if length > 0.0 => comp::LapLead::Line(length),
        Lead::Linear { length } if length > 0.0 => comp::LapLead::Along(length),
        Lead::None | Lead::Perpendicular { .. } | Lead::Linear { .. } => comp::LapLead::Plunge,
    })
}

/// The recipe's output, or its refusal by name. An incomplete plan is
/// refused: no lap is cut in part.
fn done(v: Verdict<ContourPlan>) -> Result<ContourPlan, GenError> {
    match v {
        Verdict::Done { out, fallbacks, .. } if fallbacks.is_empty() => Ok(out),
        Verdict::Done { .. } | Verdict::Incomplete { .. } => Err(refuse("could plan only part of the contour, or only by a fallback")),
        Verdict::Refused(r) => Err(refuse(&format!("is refused: {r}"))),
    }
}

fn geometry<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T, GenError> {
    r.map_err(|e| refuse(&format!("is refused: {e}")))
}

/// The plan of one level at `z`: `cleared` comes from the earlier passes,
/// whose cutter-centre paths at the level it returns with the plan.
fn level(cp: &ContourParams, selection: &Selection, job: ContourJob<'_>, lead: comp::LapLead, (z, asked): (f64, Option<&entry::Asked>)) -> Result<(ContourPlan, Vec<Vec<Point2>>), GenError> {
    let ContourJob { walls, stock, passes } = job;
    let inside = cp.side == Side::Inside;
    let on_side = |q: Point2| if inside { walls.contains(q) } else { !walls.contains(q) && stock.is_some_and(|s| s.contains(q)) };
    let (cuts, leave) = cuts_at(passes, &on_side, z);
    if cuts.is_empty() {
        let side = if inside { "inside the walls" } else { "round the walls inside the stock" };
        return Err(GenError::Invalid(format!(
            "{V2_NOT_ROUGHED}: no earlier operation of this setup with a flat end mill of {:.3} mm cuts {side} at Z{z:.3} or below {V2_OFF}",
            cp.tool_diameter
        )));
    }
    if leave + SAME < cp.stock_to_leave {
        return Err(GenError::Invalid(format!(
            "{V2_CONTOUR}: an earlier pass already left {leave:.3} mm on the wall at Z{z:.3}, less than the requested {:.3} mm stock to leave (turn DEBUGGING V2 PATHS off for the old planner)",
            cp.stock_to_leave
        )));
    }
    let cut_leave = (leave - cp.stock_to_leave).max(0.0);
    let r = cp.tool_diameter * 0.5;
    // Each point of `swept` has its whole tool disc inside the discs of the
    // cuts: the discs together, then shrunk by the radius.
    let swept = geometry(Region::sweep(&cuts, r).and_then(|u| u.offset(-r)))?;
    let tool = geometry(ToolShape::disc(r, 0.0, false, cp.top_z - cp.bottom_z + r))?;
    let bounds = geometry(Bounds::new(stock.cloned(), Region::empty(), cp.top_z, cp.bottom_z))?;
    let plane = geometry(WorkPlane::setup_xy(0.0))?;
    let side = if inside { MaterialSide::Inside } else { MaterialSide::Outside };
    // The corner places of the clearing region at this leave (#7776): each
    // sharp convex vertex the finish lap must reach, with its exact round of
    // `leave`, the rounding an earlier pass may have left on the corner.
    let clearing = geometry(region(selection, side, &bounds, plane, tool, leave))?;
    // #7775: an outside lap never runs on the stock outline, so a corner of
    // the outline is no place of the finish; only the part walls' corners are.
    let stock_edge = clearing.planar().map_or(&[][..], |p| p.stock_edge());
    let on_stock = |v: Point2| stock_edge.iter().any(|l| l.points().iter().any(|q| (q.x - v.x).hypot(q.y - v.y) <= cp.tolerance));
    let places: Vec<_> = geometry(corner_places(&clearing, leave, cp.tolerance))?.into_iter().filter(|c| !on_stock(c.vertex())).collect();
    let recipe = ContourRecipe {
        engine: PlannerEngine::New,
        selection,
        bounds: &bounds,
        plane,
        tool,
        side,
        leave: cut_leave,
        wall_leave: cp.stock_to_leave,
        tol: cp.tolerance,
        cleared: ContourCleared { cuts: &cuts, swept: &swept, places: &places },
        leads: ContourLeads {
            lead_in: geometry(lead.lead_in())?,
            out_radius: lead.size(),
            lift: 0.0,
            overlap: if tabs::is_tabbed(cp, z) { 0.0 } else { cp.links.approach.overlap },
        },
        entry: asked.map(|a| ContourEntry { stage: a.stage, choice: &a.choice }),
    };
    match contour_recipe(&recipe) {
        Ok(v) => entry::verdict(v, z).and_then(done).map(|p| (p, cuts)),
        Err(e) => {
            let head = if [FINISH_UNCLEARED, FINISH_SWEPT_NOT_CUT].contains(&e.reason()) { V2_NOT_ROUGHED } else { V2_CONTOUR };
            Err(GenError::Invalid(format!("{head}: at Z{z:.3}, {} {V2_OFF}", e.text())))
        }
    }
}

pub(super) fn arcs(b: &mut PathBuilder, run: &[FitArc], z: f64, feed: f64) {
    for a in run {
        let (to, c) = (a.to(), a.centre());
        b.push_arc(MoveKind::Feed, Point3::new(to.x, to.y, z + a.end_depth()), Some(feed), c, a.ccw());
    }
}

/// The moves of one lap of fit parts (#7776): each arc part as its G2/G3,
/// each line part as one G1 to its end point. The lap points are flat (the
/// recipe flattens them), so a line part sits at `z`.
pub(super) fn parts(b: &mut PathBuilder, run: &[FitPart], z: f64, feed: f64) {
    for p in run {
        match *p {
            FitPart::Arc(a) => {
                let (to, c) = (a.to(), a.centre());
                b.push_arc(MoveKind::Feed, Point3::new(to.x, to.y, z + a.end_depth()), Some(feed), c, a.ccw());
            }
            FitPart::Line(_, to) => b.push(MoveKind::Feed, Point3::new(to.x, to.y, z), Some(feed)),
        }
    }
}

/// What one V2 contour cuts round: the picked `walls`, the stock outline
/// (needed by an outside contour, #7775) and the `passes` that cleared
/// the material beside the walls.
#[derive(Clone, Copy)]
pub struct ContourJob<'a> {
    pub walls: &'a Region,
    pub stock: Option<&'a Region>,
    pub passes: &'a [WallPass],
}

/// The V2 path of a 2D Contour of the inside of the picked `walls` (or their
/// outside, #7775), after `passes` cleared it: each lap of each level with its
/// leads, each entry proved in cleared material (#8183). The links between the
/// laps and the levels are those of `cp`, each proved (`links::link`, #7781).
pub fn contour_v2(cp: &ContourParams, job: ContourJob<'_>) -> Result<Toolpath, GenError> {
    cp.validate()?;
    let lead = supported(cp)?;
    let selection = geometry(selection_of_area(job.walls))?;
    let prog = super::contour_comp::programmed_region(job.walls, cp)?;
    let lf = cp.links.approach.lead_feed(cp.feed);
    let mut path: Option<PathBuilder> = None;
    let mut held_notes: Vec<String> = Vec::new();
    // Where the last lap ended, and the paths that cleared its level.
    let mut last: Option<links::End> = None;
    let levels = cp.ring_levels()?;
    let mut above = cp.entry_top();
    for (n, &z) in levels.iter().enumerate() {
        crate::cancel::check_inner()?;
        let asked = entry::asked(cp, n == 0, std::mem::replace(&mut above, z), z)?;
        let (plan, mut cleared) = level(cp, &selection, job, lead, (z, asked.as_ref()))?;
        let tabbed = tabs::is_tabbed(cp, z);
        for (k, (lap, run)) in plan.finish.laps.iter().zip(&plan.arcs).enumerate() {
            // The plunge is proved only at a point in the cleared area.
            let Some(start) = lap.plunge() else {
                if matches!(lead, comp::LapLead::Along(_) | comp::LapLead::Plunge) {
                    // #8182: these start on the wall, in the leave.
                    let name = lead.name();
                    return Err(refuse(&format!("cannot enter by {name} at Z{z:.3}: it starts on the wall, where the clearing left the leave, not in cleared material; choose the Perpendicular, Arc or Tangential lead")));
                }
                return Err(GenError::Invalid(format!("{V2_NOT_ROUGHED}: the lead in at Z{z:.3} does not start in cleared material {V2_OFF}")));
            };
            let tab_fit = if tabbed {
                match tabs::fit_lap(lap, cp, &mut held_notes)? {
                    Some(fit) => Some(fit),
                    None => continue,
                }
            } else {
                None
            };
            let b = match (path.as_mut(), last.take(), plan.entry.as_ref().filter(|_| k == 0)) {
                (Some(b), end, Some(e)) => entry::enter(b, end, cp, e, z)?,
                (None, _, Some(e)) => entry::enter(path.get_or_insert_with(|| PathBuilder::new(Point3::new(start.x, start.y, cp.clearance_z))), None, cp, e, z)?,
                (Some(b), Some(end), None) => {
                    let kind = if k == 0 { cp.links.level } else { cp.links.pass };
                    links::link(b, cp, kind, &end, start, z);
                    b
                }
                _ => {
                    let b = path.get_or_insert_with(|| PathBuilder::new(Point3::new(start.x, start.y, cp.clearance_z)));
                    b.push(MoveKind::Rapid, Point3::new(start.x, start.y, cp.retract_z), None);
                    b.push(MoveKind::Plunge, Point3::new(start.x, start.y, z), Some(cp.plunge_feed));
                    b
                }
            };
            if let Some((ring, windows)) = tab_fit {
                cleared.extend(tabs::emit_lap(b, cp, lap, run, &ring, &windows, z, &levels));
            } else {
                match &prog {
                    Some(prog) => comp::span(b, lap, run, z, cp, prog)?,
                    None if matches!(lead, comp::LapLead::Line(_) | comp::LapLead::Along(_) | comp::LapLead::Plunge) => comp::lines(b, lap, run, z, (cp.feed, lf))?,
                    None => {
                        arcs(b, &run.lead_in, z, lf);
                        parts(b, &run.lap, z, cp.feed);
                        arcs(b, &run.lead_out, z, lf);
                    }
                }
                cleared.push(lap.lead_in().iter().chain(lap.lap()).copied().chain(lap.lead_out().iter().map(|q| q.0)).collect());
            }
            last = Some(links::End { at: b.at(), cleared: cleared.clone() });
        }
    }
    let Some(mut path) = path else {
        if held_notes.is_empty() {
            return Err(GenError::Empty("the contour has no lap".into()));
        }
        return Ok(Toolpath { notes: held_notes, ..Toolpath::new(Vec::new()) });
    };
    held_notes.into_iter().for_each(|n| path.note(n));
    let end = path.at();
    path.push(MoveKind::Rapid, Point3::new(end.x, end.y, cp.clearance_z), None);
    Ok(path.finish())
}

#[path = "contour_v2_approach.rs"]
mod approach;

#[path = "contour_v2_comp.rs"]
mod comp;

#[path = "contour_v2_cleared.rs"]
mod cleared;
use cleared::{SAME, cuts_at};
#[cfg(test)]
use cleared::flattened;

#[path = "contour_v2_finish.rs"]
mod finish;
pub use finish::contour_v2_finish;

#[path = "contour_v2_entry.rs"]
mod entry;

#[path = "contour_v2_links.rs"]
mod links;

#[path = "contour_v2_tabs.rs"]
mod tabs;

#[cfg(test)]
#[path = "contour_v2_entry_tests.rs"]
mod entry_tests;

#[cfg(test)]
#[path = "contour_v2_lead_tests.rs"]
mod lead_tests;

#[cfg(test)]
#[path = "contour_v2_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "contour_v2_stock_tests.rs"]
mod stock_tests;

#[cfg(test)]
#[path = "contour_v2_stock_outside_tests.rs"]
mod stock_outside_tests;
