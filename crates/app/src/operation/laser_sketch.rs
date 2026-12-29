//! #4081, #9574: the contours of a Laser Profile on a placed DXF profile - the
//! whole profile, its picked layers or its picked chains - through the
//! placement, as world XY rings and open runs. The kerf side of each ring comes
//! from the nesting of the rings in the generator (no solid model).
//!
//! The generator sees only the rings that are cut. So a picked ring is refused
//! when the drawing reads it as a different side than the picks do: a hole
//! without the outline round it would be cut as a part. A laser has no side for
//! each chain, so the text says what to pick or to repair.
//!
//! Provenance: original CamCraft code over our own sketch chains and
//! placement; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::ContourRole;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::sketch_chains::LoopRole;
use crate::machining2d::{AutoSide, GenError};
use crate::sheet::{nest, Voice};

use super::contour_sketch_pick::{transform_chain_pts, visit_src_chains};
use super::dxf_outline::{refuse_broken_outline, AutoSides, Cut};
use super::selection::SelectionGeometry;
use super::{OpParams, SrcRef};

/// The chord tolerance that a chain's arcs are sampled at, in mm.
const CHORD: f64 = 0.005;

/// True when `params` is a Laser Profile and `src` names at least one DXF profile.
#[must_use]
pub(super) fn is_sketch_laser(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    matches!(params, OpParams::LaserProfile(_)) && !crate::sketch_model::source_profiles(world, src).is_empty()
}

/// Every chain that `src` takes of its DXF profiles, placed: closed rings, and
/// open runs. Ask [`is_sketch_laser`] first: when `src` names no DXF profile, a
/// solid's silhouette or its picks are cut instead.
pub(super) fn resolve(world: &World, src: &SrcRef) -> Result<SelectionGeometry, GenError> {
    refuse_broken_outline(world, src, Cut::Laser)?;
    let picked = matches!(src, SrcRef::Selection(_));
    let mut loops: Vec<Loop> = Vec::new();
    // The label of each picked ring, and its role in the whole drawing.
    let mut roles: Vec<(String, LoopRole)> = Vec::new();
    let mut runs: Vec<Vec<Point2>> = Vec::new();
    let mut sides = AutoSides::default();
    visit_src_chains(world, src, |name, pose, chain, label| {
        let Some(pose) = pose else {
            return Err(GenError::Invalid(format!("DXF profile '{name}' has no stock to lie on - set up stock first")));
        };
        let mut pts = transform_chain_pts(pose, &chain.sample(CHORD))?;
        if !chain.is_closed() {
            runs.push(pts);
            return Ok(());
        }
        if picked && let Some(nesting) = chain.nesting() {
            let role = match (nesting, sides.unsure(world, name, chain.id())) {
                (Ok(n), None) => Ok(n.role),
                (Ok(_), Some(why)) => Err(why),
                (Err(e), _) => Err(e.to_string()),
            };
            let role = role.map_err(|why| {
                GenError::Invalid(format!(
                    "laser profile: {label}: cannot determine inside vs outside automatically ({why}) - repair the outline in \
                     the drawing. A laser profile has no side for one chain"
                ))
            })?;
            roles.push((label.clone(), role));
        }
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        let ring = Loop::new(pts)
            .map_err(|e| GenError::Invalid(format!("laser profile: {label} of DXF profile '{name}' is not a cuttable ring: {e}")))?;
        loops.push(ring);
        Ok(())
    })?;
    if picked {
        if loops.is_empty() && runs.is_empty() {
            return Err(GenError::Empty("the DXF profile selection contains no cuttable closed or open chains".into()));
        }
        same_sides(&loops, &roles)?;
    }
    Ok((loops, runs, AutoSide::Undecided("a laser profile reads the side from the nesting of its rings".into())))
}

/// Refuse a ring that the generator would cut on a different side than the
/// whole drawing says. It asks the generator's own reading of the rings.
fn same_sides(loops: &[Loop], roles: &[(String, LoopRole)]) -> Result<(), GenError> {
    let read = nest::contours(loops, &[], &Region::empty(), Voice::LASER)?;
    for (ring, (label, role)) in read.iter().zip(roles) {
        let why = match (role, ring.role) {
            (LoopRole::Outer, ContourRole::Inner) => "an outline in the drawing, but the picks make it a hole",
            (LoopRole::Hole, ContourRole::Outer) => "a hole in the drawing, but the picks make it an outline",
            _ => continue,
        };
        return Err(GenError::Invalid(format!(
            "laser profile: {label} is {why}, so the kerf would stand on the wrong side of it. Pick also each closed outline that \
             stands round it, or take the whole profile"
        )));
    }
    Ok(())
}

/// The region that the rings of `src` bound, for the preview; `None` when it has none.
pub(super) fn region(world: &World, src: &SrcRef) -> Option<Region> {
    let (loops, ..) = resolve(world, src).ok()?;
    if loops.is_empty() {
        return None;
    }
    Region::new(loops).ok()
}

/// The notes and the early refusal for the Geometry tab (`selection_memo`).
pub(super) fn account(world: &World, src: &SrcRef) -> (Vec<String>, Option<String>) {
    match resolve(world, src) {
        Ok((loops, runs, _)) => (vec![format!("DXF sketch laser: {} closed contour(s), {} open run(s)", loops.len(), runs.len())], None),
        Err(GenError::Invalid(why) | GenError::Empty(why)) => (Vec::new(), Some(why)),
        Err(other) => (Vec::new(), Some(other.to_string())),
    }
}
