//! The posted way out beside a B table that the post never turns (#10156). A post that writes A alone leaves
//! that table at zero under an A head. Past A 90 the joint solver has it at B 180, and up on the machine is then
//! down on the part. In the program the table stands, and the tool goes straight up beside each clamp.
//!
//! Only the fixtures are read here. The reading by the joints ([`super::by_joints`]) stays beside this one.
//!
//! Provenance: our own reading of the lines that our own posts write, as the parent module; no vendor material
//! consulted.

use super::{ALONG_ITSELF, UP, cutter_of, last_position, moved, raise_clears, unread};
use crate::cl::Toolpath;
use crate::operation::Operation;
use crate::verify::{InTheWay, Warning, WayOut};
use flecs_ecs::prelude::World;

/// What the way straight up meets of the fixtures, with the table at zero. None where the parent has read that way.
pub(super) fn judge(world: &World, op_name: &str, op: &Operation, path: &Toolpath, script: Option<&str>) -> Option<Warning> {
    let way = way_of(world, op, path, script)?;
    let at = path.len().saturating_sub(1);
    let struck = |way: &WayOut| in_fixture(world, op_name, op, way);
    match struck(&way) {
        Ok(false) => None,
        Ok(true) => {
            let raise_clears = raise_clears(world, op_name, op, &way, &|| false, &struck);
            Some(Warning::TiltedRetract { at, what: InTheWay::Fixture, tilt_deg: way.tilt_deg(), raise_clears })
        }
        Err(why) => Some(unread(op_name, at, InTheWay::NotJudged, way.tilt_deg(), &why)),
    }
}

/// The way straight up at the end of `path`, where the post leaves the table at zero and the joint solver does not.
fn way_of(world: &World, op: &Operation, path: &Toolpath, script: Option<&str>) -> Option<WayOut> {
    let setup = op.setup.as_deref();
    let m = crate::machine::of_setup(world, setup).1.filter(crate::fixture_table_head::a_head_over_b_table)?;
    if script.map_or_else(|| crate::pole_swing::mounted(world, setup), crate::post::dialect::solves_joints) {
        return None;
    }
    let (tip, axis) = last_position(path)?;
    let reached = crate::swing_pieces::angle_about_x(axis).is_some(); // a post that writes A alone refuses each other pose
    let read = crate::fixture_table_head::up_at_end(&m, path).is_ok_and(|up| up == UP);
    if !reached || read || axis[2] >= ALONG_ITSELF || crate::operation::first_traverse_entry::at_axis_top(world, setup, script) {
        return None;
    }
    (crate::part_in_spindle::work_kind(world, setup) == crate::machine::Kind::Mill)
        .then(|| WayOut { tip, axis, up: UP, nose: crate::fixture_struck::housing_of(Some(&m)) })
}

/// Does the way up meet a clamp, a vice or the table? Nothing turns, so the steel on the part stands too.
fn in_fixture(world: &World, op_name: &str, op: &Operation, way: &WayOut) -> Result<bool, String> {
    let setup = op.setup.as_deref();
    let (mut steel, fixed) = crate::fixture::workholding_for(world, setup);
    steel.extend(fixed);
    if steel.is_empty() {
        return Ok(false);
    }
    let rise = way.path(way.over(steel.iter().flat_map(|b| [b.min, b.max]), &cutter_of(world, op)?));
    let meshes = crate::fixture::meshes_for(world, setup);
    for p in crate::rest::places(world, op_name) {
        let mut there = rise.clone();
        for m in &mut there.moves {
            (m.from, m.to) = (moved(m.from, p), moved(m.to, p));
        }
        if !crate::fixture_struck::hits_beside_a_standing_table(world, op, &there, &steel, &meshes)?.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}
