//! 2D Contour of inside walls on the path kernel (#7774): the level ladder,
//! the passes that earlier operations cut as the recipe's `cleared` input,
//! `contour_recipe` for each level, and the arcs as moves. Provenance: our
//! own design record `docs/decisions/7774-v2-contour.md`; the offset and
//! dilation-erosion of polygon geometry (Minkowski operations, de Berg et
//! al., Computational Geometry, ch. 13); G0/G1/G2/G3 of RS-274 / ISO 6983.

use camcraft_sim::verify::AvoidSpec;

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::links::Links;
use camcraft_pathkernel::boundary::corner_places;
use camcraft_pathkernel::finish::{FINISH_SWEPT_NOT_CUT, FINISH_UNCLEARED, LeadIn, LeadKind};
use camcraft_pathkernel::fit::{FitArc, FitPart};
use camcraft_pathkernel::recipe_contour::{ContourCleared, ContourLeads, ContourPlan, ContourRecipe, contour_recipe};
use camcraft_pathkernel::{Bounds, MaterialSide, PlannerEngine, Selection, ToolShape, Verdict, WorkPlane, region};

use super::contour_params::{ContourParams, Lead, Side};
use super::face::GenError;
use super::kernel_region::selection_of_area;

/// The text that leads each refusal that names a feature.
pub const V2_CONTOUR: &str = "V2 contour";
/// Refusal reason: no earlier pass shows the wall cleared.
pub const V2_NOT_ROUGHED: &str = "V2 contour needs the wall roughed first";
/// How far (mm) a flattened arc of an earlier pass may sit from its circle.
const FLAT_TOL: f64 = 0.0005;
/// Two heights or radii this near are one (mm).
const SAME: f64 = 1e-6;

/// The cutting moves of one earlier operation with a flat tool of this
/// tool's diameter, already raised to the column that it surely removed,
/// and the stock that it keeps on the walls.
#[derive(Clone, Debug)]
pub struct WallPass {
    pub moves: Vec<Move>,
    pub leave: f64,
}

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_CONTOUR} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// The lead of the lap, or the refusal of each parameter that the V2 path
/// planner does not honour. Each field is named, so a new field does not
/// compile until its author decides.
fn supported(cp: &ContourParams) -> Result<comp::LapLead, GenError> {
    let ContourParams {
        tool_diameter: _,
        stock_to_leave,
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
        tab_count,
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
    if *side != Side::Inside {
        return Err(refuse("cuts the inside of walls only: an outside contour is not planned yet"));
    }
    if !*climb {
        return Err(refuse("does not plan conventional milling yet"));
    }
    if *stock_to_leave != 0.0 {
        return Err(refuse("does not plan stock to leave yet: set it to 0"));
    }
    if *tab_count != 0 {
        return Err(refuse("does not plan tabs yet"));
    }
    // #7777: the V2 contour enters by a plunge where the finish stage names
    // a point in cleared material; no entry stage proves a ramp, a helix or
    // an arc ramp on this path yet.
    let shaped = match entry {
        Entry3D::Plunge => None,
        Entry3D::Ramp => Some("a ramp"),
        Entry3D::Helix => Some("a helix"),
        Entry3D::Arc => Some("an arc"),
    };
    if let Some(shape) = shaped {
        return Err(refuse(&format!("does not plan {shape} entry yet: it enters by a plunge in cleared material")));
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
    supported_links(links)?;
    // #7779: under In control and Wear, the Perpendicular lead, by the
    // door of the old planner's compensation.
    if let Some(length) = comp::line_lead(cp)? {
        return Ok(comp::LapLead::Line(length));
    }
    // #7777: the finish stage proves the Arc lead (and an S lead, which no
    // operation field selects); the other shapes have no kernel law yet.
    let other = match lead {
        Lead::Arc { radius } => return Ok(comp::LapLead::Arc(*radius)),
        Lead::None => "no lead",
        Lead::Linear { .. } => "the Linear lead",
        Lead::Tangential { .. } => "the Tangential lead",
        Lead::Perpendicular { .. } => "the Perpendicular lead",
    };
    Err(refuse(&format!("plans the Arc lead only: {other} is not planned yet")))
}

fn supported_links(links: &Links) -> Result<(), GenError> {
    let Links { transition, ramp_angle: _, helix_pitch: _, level: _, pass: _, max_stay_down: _, approach } = links;
    // #7781: each level is entered by a plunge where the finish stage
    // names a point in cleared material; the Plunge transition is that.
    let shaped = match transition {
        None | Some(Entry3D::Plunge) => None,
        Some(Entry3D::Ramp) => Some("a ramp"),
        Some(Entry3D::Helix) => Some("a helix"),
        Some(Entry3D::Arc) => Some("an arc"),
    };
    if let Some(shape) = shaped {
        return Err(refuse(&format!("does not plan {shape} level transition yet: it enters each level by a plunge in cleared material")));
    }
    match approach::setting(approach) {
        Some(what) => Err(refuse(&format!("does not plan the Lead in / Lead out approach setting {what} yet"))),
        None => Ok(()),
    }
}

/// The points of an XY arc move, chords within [`FLAT_TOL`] of it.
fn flattened(m: &Move) -> Option<Vec<Point2>> {
    let (from, to) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
    let Some(arc) = m.arc.as_ref() else { return Some(vec![from, to]) };
    if !arc.plane.is_xy() {
        return None;
    }
    let c = arc.center;
    let r = (from.x - c.x).hypot(from.y - c.y);
    let a0 = (from.y - c.y).atan2(from.x - c.x);
    let a1 = (to.y - c.y).atan2(to.x - c.x);
    let tau = std::f64::consts::TAU;
    let mut sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
    if sweep == 0.0 {
        sweep = if arc.ccw { tau } else { -tau };
    }
    if !(r.is_finite() && r > FLAT_TOL && sweep.is_finite()) {
        return Some(vec![from, to]);
    }
    let step = 2.0 * (1.0 - FLAT_TOL / r).acos();
    let n = (sweep.abs() / step).ceil().clamp(1.0, 1e5) as usize;
    let mut out: Vec<Point2> = (0..n)
        .map(|k| {
            let a = a0 + sweep * (k as f64) / (n as f64);
            Point2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    out.push(to);
    Some(out)
}

/// The tool-centre cuts of `passes` inside `walls` at or below `z`, as
/// polylines in cut order, and the least leave of the passes that cut.
/// A rapid, a move above `z` or out of the walls, a tilted move and a
/// vertical-plane arc prove nothing and are left out.
fn cuts_at(passes: &[WallPass], walls: &Region, z: f64) -> (Vec<Vec<Point2>>, f64) {
    let mut cuts: Vec<Vec<Point2>> = Vec::new();
    let mut leave = f64::INFINITY;
    for pass in passes {
        let mut run: Vec<Point2> = Vec::new();
        for m in &pass.moves {
            let upright = m.axis.is_none_or(|[x, y, k]| x.abs() <= SAME && y.abs() <= SAME && k > 0.0);
            let pts = (m.kind != MoveKind::Rapid && upright && m.from.z <= z + SAME && m.to.z <= z + SAME)
                .then(|| flattened(m))
                .flatten()
                .filter(|p| p.iter().all(|q| walls.contains(*q)));
            let Some(mut pts) = pts else {
                flush(&mut cuts, &mut run);
                continue;
            };
            pts.dedup_by(|a, b| (a.x - b.x).hypot(a.y - b.y) <= SAME);
            if pts.len() < 2 {
                continue;
            }
            if run.last().zip(pts.first()).is_none_or(|(a, b)| (a.x - b.x).hypot(a.y - b.y) > SAME) {
                flush(&mut cuts, &mut run);
                run = pts;
            } else {
                run.extend(pts.into_iter().skip(1));
            }
            leave = leave.min(pass.leave);
        }
        flush(&mut cuts, &mut run);
    }
    (cuts, leave)
}

fn flush(cuts: &mut Vec<Vec<Point2>>, run: &mut Vec<Point2>) {
    if run.len() > 1 {
        cuts.push(std::mem::take(run));
    }
    run.clear();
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
fn level(
    cp: &ContourParams,
    selection: &Selection,
    walls: &Region,
    passes: &[WallPass],
    lead: comp::LapLead,
    z: f64,
) -> Result<(ContourPlan, Vec<Vec<Point2>>), GenError> {
    let (cuts, leave) = cuts_at(passes, walls, z);
    if cuts.is_empty() {
        return Err(GenError::Invalid(format!(
            "{V2_NOT_ROUGHED}: no earlier operation of this setup with a flat end mill of {:.3} mm cuts inside the walls at Z{z:.3} or below",
            cp.tool_diameter
        )));
    }
    let r = cp.tool_diameter * 0.5;
    // Each point of `swept` has its whole tool disc inside the discs of the
    // cuts: the discs together, then shrunk by the radius.
    let swept = geometry(Region::sweep(&cuts, r).and_then(|u| u.offset(-r)))?;
    let tool = geometry(ToolShape::disc(r, 0.0, false, cp.top_z - cp.bottom_z + r))?;
    let bounds = geometry(Bounds::new(None, Region::empty(), cp.top_z, cp.bottom_z))?;
    let plane = geometry(WorkPlane::setup_xy(0.0))?;
    // The corner places of the clearing region at this leave (#7776): each
    // sharp convex vertex the finish lap must reach, with its exact round of
    // `leave`, the rounding an earlier pass may have left on the corner.
    let clearing = geometry(region(selection, MaterialSide::Inside, &bounds, plane, tool, leave))?;
    let places = geometry(corner_places(&clearing, leave, cp.tolerance))?;
    let recipe = ContourRecipe {
        engine: PlannerEngine::New,
        selection,
        bounds: &bounds,
        plane,
        tool,
        side: MaterialSide::Inside,
        leave,
        tol: cp.tolerance,
        cleared: ContourCleared { cuts: &cuts, swept: &swept, places: &places },
        leads: ContourLeads {
            lead_in: geometry(match lead {
                comp::LapLead::Arc(r) => LeadIn::new(LeadKind::Arc, r, std::f64::consts::FRAC_PI_2),
                comp::LapLead::Line(l) => LeadIn::line(l),
            })?,
            out_radius: lead.size(),
            lift: 0.0,
            overlap: 0.0,
        },
    };
    match contour_recipe(&recipe) {
        Ok(v) => done(v).map(|p| (p, cuts)),
        Err(e) => {
            let head = if [FINISH_UNCLEARED, FINISH_SWEPT_NOT_CUT].contains(&e.reason()) { V2_NOT_ROUGHED } else { V2_CONTOUR };
            Err(GenError::Invalid(format!("{head}: at Z{z:.3}, {} (turn DEBUGGING V2 PATHS off for the old planner)", e.text())))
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

/// The V2 path of a 2D Contour of the inside of `walls` (the picked
/// cavity), after `passes` cleared it: for each level each lap with its
/// lead in and lead out, each entry a plunge in cleared material. The
/// links between the laps of a level and between levels are the pass and
/// the level link of `cp`, each proved (`links::link`, #7781).
pub fn contour_v2(cp: &ContourParams, walls: &Region, passes: &[WallPass]) -> Result<Toolpath, GenError> {
    contour_v2_avoid(cp, walls, passes, None)
}

/// [`contour_v2`] with optional "Do not touch" protection (#7780): keep-down
/// links lift when they would cross a protected item, rapid links elevate
/// over protected items, and independent full-tool 3D verification refuses
/// any remaining hit by item name.
pub fn contour_v2_avoid(
    cp: &ContourParams,
    walls: &Region,
    passes: &[WallPass],
    avoid: Option<&AvoidSpec>,
) -> Result<Toolpath, GenError> {
    cp.validate()?;
    let lead = supported(cp)?;
    let selection = geometry(selection_of_area(walls))?;
    let prog = super::contour_comp::programmed_region(walls, cp)?;
    let mut path: Option<PathBuilder> = None;
    // Where the last lap ended, and the paths that cleared its level.
    let mut last: Option<links::End> = None;
    for z in cp.levels()? {
        crate::cancel::check_inner()?;
        let (plan, mut cleared) = level(cp, &selection, walls, passes, lead, z)?;
        for (k, (lap, run)) in plan.finish.laps.iter().zip(&plan.arcs).enumerate() {
            // The plunge is proved only at a point in the cleared area.
            let Some(start) = lap.plunge() else {
                return Err(GenError::Invalid(format!("{V2_NOT_ROUGHED}: the lead in at Z{z:.3} does not start in cleared material")));
            };
            let b = match (path.as_mut(), last.take()) {
                (Some(b), Some(end)) => {
                    let kind = if k == 0 { cp.links.level } else { cp.links.pass };
                    links::link(b, cp, kind, &end, start, z, avoid);
                    b
                }
                _ => {
                    let b = path.get_or_insert_with(|| PathBuilder::new(Point3::new(start.x, start.y, cp.clearance_z)));
                    b.push(MoveKind::Rapid, Point3::new(start.x, start.y, cp.retract_z), None);
                    b.push(MoveKind::Plunge, Point3::new(start.x, start.y, z), Some(cp.plunge_feed));
                    b
                }
            };
            match &prog {
                Some(prog) => comp::span(b, lap, run, z, cp, prog)?,
                None => {
                    arcs(b, &run.lead_in, z, cp.feed);
                    parts(b, &run.lap, z, cp.feed);
                    arcs(b, &run.lead_out, z, cp.feed);
                }
            }
            cleared.push(lap.lead_in().iter().chain(lap.lap()).copied().chain(lap.lead_out().iter().map(|q| q.0)).collect());
            last = Some(links::End { at: b.at(), cleared: cleared.clone() });
        }
    }
    let mut path = path.ok_or_else(|| GenError::Empty("the contour has no lap".into()))?;
    let end = path.at();
    path.push(MoveKind::Rapid, Point3::new(end.x, end.y, cp.clearance_z), None);
    let path = path.finish();
    match avoid {
        Some(spec) => avoid::finalize(path, spec),
        None => Ok(path),
    }
}

#[path = "contour_v2_approach.rs"]
mod approach;
#[path = "contour_v2_avoid.rs"]
mod avoid;
#[path = "contour_v2_comp.rs"]
mod comp;
#[path = "contour_v2_links.rs"]
mod links;
#[cfg(test)]
#[path = "contour_v2_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "contour_v2_avoid_tests.rs"]
mod avoid_tests;
