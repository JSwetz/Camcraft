//! Soft-jaw room and drop helpers for `InsertAccessory` (`UnderStockInVise`,
//! #9500). When soft jaws stand in a built-in vise, parallels fit between the
//! soft jaws' clamping faces instead of the bare vise jaws, and the soft jaws
//! drop with the vise in the same undoable command.
//!
//! Provenance: our own geometry over `vise_grip` and `seat_check_soft` rules.

use flecs_ecs::prelude::World;

use crate::accessory::{Accessory, ParallelsFit};
use crate::commands::{CommandError, MoveFixture};
use crate::fixture;
use crate::geometry::{Aabb, Point3, quat_conjugate, quat_rotate_point};
use crate::held_stock::{Held, Plan, Range, TOL, boxed};
use crate::model;
use crate::schema::Location;
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};

/// One soft jaw standing between the jaws of the target vise, in vise-local
/// coordinates (`along`, `across`, `z`).
pub(super) struct ViseSoftJaw {
    pub(super) name: String,
    pub(super) at: Location,
    pub(super) thickness: f64,
    pub(super) along: Range,
    pub(super) across: Range,
    pub(super) z: Range,
    /// On the side of the vise frame's `+y` (fixed jaw on a standard vise).
    pub(super) fixed_side: bool,
}

/// The room across the vise's jaws available for parallels, and the soft jaw
/// names (if any) that bound each side.
struct Room<'a> {
    lo: f64,
    hi: f64,
    lo_soft: Option<&'a str>,
    hi_soft: Option<&'a str>,
}

/// Do two ranges overlap by more than the seat-check contact tolerance?
fn meet(a: Range, b: Range) -> bool {
    a.1.min(b.1) - a.0.max(b.0) > TOL
}

/// All soft jaws in `setup` that stand between the jaws of `vp` at `pose`.
/// Uses the same geometric predicate as `seat_check_soft::in_the_jaws` and
/// `Soft::steel_box`, generalized to any rigid vise pose.
pub(super) fn in_vise(world: &World, setup: Option<&str>, pose: &Location, vp: &ViseParams) -> Vec<ViseSoftJaw> {
    let (own_lo, own_hi) = vise_grip::jaws(vp);
    let mid_jaws = 0.5 * (own_lo + own_hi);
    let inv = quat_conjugate(pose.rot);
    let mut out = Vec::new();
    for (name, entity) in fixture::tagged(world, setup) {
        let Some(def) = fixture::def_of(world, &entity) else { continue };
        let Some(Accessory::SoftJaw { width, height, thickness, .. }) = def.accessory else { continue };
        let at = model::transform_of(world, &entity).unwrap_or_default();
        let [along, across, z] = steel_box(pose, inv, &at, width, height, thickness);
        if !(along.0.is_finite() && across.0.is_finite() && z.0.is_finite()) {
            continue;
        }
        let mid_along = 0.5 * (along.0 + along.1);
        let mid_across = 0.5 * (across.0 + across.1);
        let inside = mid_across > own_lo && mid_across < own_hi && mid_along.abs() < 0.5 * (vp.width + width);
        let level = z.0 < vp.jaw_height && z.1 > 0.0;
        if inside && level {
            out.push(ViseSoftJaw { name, at, thickness, along, across, z, fixed_side: mid_across > mid_jaws });
        }
    }
    out
}

/// The `[along, across, z]` bounds of a soft jaw block in the vise's frame.
fn steel_box(pose: &Location, inv: [f64; 4], at: &Location, width: f64, height: f64, thickness: f64) -> [Range; 3] {
    let half = 0.5 * width;
    let mut out = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for k in 0..8 {
        let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
        let corner = Point3::new(pick(1, -half, half), pick(2, 0.0, thickness), pick(4, 0.0, height));
        let d = quat_rotate_point(at.rot, corner);
        let world_pt = Point3::new(at.pos.x + d.x, at.pos.y + d.y, at.pos.z + d.z);
        let local = quat_rotate_point(inv, world_pt - pose.pos);
        for (r, v) in out.iter_mut().zip([local.x, local.y, local.z]) {
            *r = (r.0.min(v), r.1.max(v));
        }
    }
    out
}

/// The jaw top height above the vise floor used for `above`: on each side, the
/// tallest soft jaw on that side (or the vise's own jaw if no soft jaw stands
/// on that side), taking the lower of the two sides so both sides still grip
/// the stock after the drop.
fn effective_jaw_height(vp: &ViseParams, soft: &[ViseSoftJaw]) -> f64 {
    let side_top = |fixed: bool| {
        soft.iter()
            .filter(|j| j.fixed_side == fixed)
            .map(|j| j.z.1)
            .reduce(f64::max)
            .unwrap_or(vp.jaw_height)
    };
    side_top(true).min(side_top(false))
}

/// The room `(lo, hi)` across the jaws for parallels of `length` (and optional
/// `height` above the vise floor), bounded by the clamping faces of any soft
/// jaws that the pair meets. Matches `seat_check_soft::out_of_place`.
fn room_between<'a>(vp: &ViseParams, soft: &'a [ViseSoftJaw], length: f64, height: Option<f64>) -> Room<'a> {
    let own = vise_grip::jaws(vp);
    let (mut lo, mut hi) = (own.0, own.1);
    let (mut lo_soft, mut hi_soft) = (None, None);
    let span_x = around(0.0, length);
    for j in soft {
        if !meet(span_x, j.along) {
            continue;
        }
        if let Some(h) = height
            && !meet((0.0, h), j.z)
        {
            continue;
        }
        if j.fixed_side {
            let face = j.across.0.min(own.1 - j.thickness);
            if face < hi {
                hi = face;
                hi_soft = Some(j.name.as_str());
            }
        } else {
            let face = j.across.1.max(own.0 + j.thickness);
            if face > lo {
                lo = face;
                lo_soft = Some(j.name.as_str());
            }
        }
    }
    Room { lo, hi, lo_soft, hi_soft }
}

/// Check that two parallels of `thickness` fit in `room`, returning the clear
/// spacing or a refusal that names the bounding soft jaws.
fn check_spacing(room: &Room<'_>, opening: f64, thickness: f64) -> Result<f64, String> {
    let gap = room.hi - room.lo;
    let spacing = gap - 2.0 * thickness;
    if spacing > 0.0 {
        return Ok(spacing);
    }
    let between = match (room.lo_soft, room.hi_soft) {
        (Some(a), Some(b)) if a != b => format!("between soft jaws '{a}' and '{b}'"),
        (Some(a), Some(_)) => format!("between soft jaw '{a}'"),
        (Some(a), None) | (None, Some(a)) => format!("between soft jaw '{a}' and the vise jaw"),
        (None, None) => {
            return Err(format!(
                "two {thickness:.3} mm parallels do not fit in the vise's {opening:.3} mm jaw opening"
            ));
        }
    };
    if gap <= 0.0 {
        return Err(format!(
            "no room remains {between} in the vise's {opening:.3} mm jaw opening"
        ));
    }
    Err(format!("two {thickness:.3} mm parallels do not fit in the {gap:.3} mm room {between}"))
}

/// The carried stock box for a later setup whose vise holds soft jaws: the
/// vise opening stays as drawn and the pair's seat is checked on the faces of
/// the soft jaws.
pub(super) fn carried_stock(
    h: &Held,
    pose: &Location,
    vp: &ViseParams,
    soft: &[ViseSoftJaw],
    rails: Rails,
) -> Result<Aabb, String> {
    let plan = Plan::of(pose).ok_or("the vise is tilted")?;
    let all = h.whole()?;
    let room = room_between(vp, soft, rails.length, None);
    check_spacing(&room, vp.opening, rails.thickness)?;
    let seat = rails.seat(h, &plan, (room.lo, room.hi), &[])?;
    Ok(boxed((all.min.x, all.max.x), (all.min.y, all.max.y), (seat, all.max.z)))
}

/// Fit parallels `thickness` thick and `length` long under `stock` inside `vp`
/// at `pose` when `soft` jaws stand in the vise.
pub(super) fn fit_parallels(
    pose: &Location,
    vp: &ViseParams,
    soft: &[ViseSoftJaw],
    stock: &Aabb,
    thickness: f64,
    length: f64,
    above: f64,
) -> Result<ParallelsFit, String> {
    if !above.is_finite() || above < 0.0 {
        return Err(format!("the stock's height over the jaws must be zero or more (got {above} mm)"));
    }
    let inv = quat_conjugate(pose.rot);
    let (mut lo_z, mut hi_z) = (f64::MAX, f64::MIN);
    for k in 0..8 {
        let c = Point3::new(
            if k & 1 == 0 { stock.min.x } else { stock.max.x },
            if k & 2 == 0 { stock.min.y } else { stock.max.y },
            if k & 4 == 0 { stock.min.z } else { stock.max.z },
        );
        let local = quat_rotate_point(inv, c - pose.pos);
        lo_z = lo_z.min(local.z);
        hi_z = hi_z.max(local.z);
    }
    if !(lo_z.is_finite() && hi_z.is_finite()) {
        return Err("the stock box is not finite".into());
    }
    let jaw_height = effective_jaw_height(vp, soft);
    let tall = hi_z - lo_z;
    let height = jaw_height + above - tall;
    if height <= 0.0 {
        return Err(format!(
            "the stock is {tall:.3} mm tall: on the vise floor it already stands {:.3} mm over the jaws - no parallels fit under it",
            tall - jaw_height
        ));
    }
    let room = room_between(vp, soft, length, Some(height));
    let spacing = check_spacing(&room, vp.opening, thickness)?;
    let drop = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, lo_z - height));
    let vise = Location { pos: Point3::new(pose.pos.x + drop.x, pose.pos.y + drop.y, pose.pos.z + drop.z), rot: pose.rot };
    let mid = quat_rotate_point(pose.rot, Point3::new(0.0, 0.5 * (room.lo + room.hi), 0.0));
    let parallels = Location { pos: Point3::new(vise.pos.x + mid.x, vise.pos.y + mid.y, vise.pos.z + mid.z), rot: pose.rot };
    Ok(ParallelsFit { height, spacing, vise, parallels })
}

/// Build the undoable move commands that drop each soft jaw in `soft` by the
/// same translation as the vise (`next_vise.pos - pose.pos`), skipping any
/// fixture already carried by `drop_cmd`.
pub(super) fn rider_moves(
    world: &World,
    drop_cmd: &MoveFixture,
    pose: &Location,
    next_vise: &Location,
    soft: &[ViseSoftJaw],
) -> Result<Vec<MoveFixture>, CommandError> {
    let delta = next_vise.pos - pose.pos;
    let carried: Vec<&str> = drop_cmd.carried().collect();
    let mut moves = Vec::with_capacity(soft.len());
    for j in soft {
        if carried.contains(&j.name.as_str()) {
            continue;
        }
        let next = Location {
            pos: Point3::new(j.at.pos.x + delta.x, j.at.pos.y + delta.y, j.at.pos.z + delta.z),
            rot: j.at.rot,
        };
        moves.push(MoveFixture::locating(world, &j.name, next)?);
    }
    Ok(moves)
}
