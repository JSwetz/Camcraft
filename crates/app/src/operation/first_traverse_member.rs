//! The live first-traverse read of a member of a pattern folder (#9212). It is read as an operation in no folder first, and each verdict
//! of that read stands. Then it is read with the copies, which can add one: their stock can be another one, and clears none. An operation
//! in no folder is read two times too, where a folder of others shows a block that it does not know alone (#9377). A copy of its own can
//! stand on a block that no other folder shows, so each place past the first one asks for the second read.
//! Provenance: our own design notes.

use flecs_ecs::prelude::World;

use super::super::Operation;
use super::{Live, Merged, live_over, merge};
use crate::cl::Toolpath;
use crate::geometry::Point3;
use crate::verify::Warning;

/// [`merge`] of the live read, and for a member of a folder of the two reads.
pub(super) fn merged(world: &World, op_name: &str, op: &Operation, path: &Toolpath, cached: &[Warning], script: Option<&str>) -> Merged {
    let read = || merge(live_warnings(world, op_name, op, path, script), cached);
    let mut first = crate::rest::as_alone(read);
    let setup = op.setup.as_deref();
    // Blocks that cannot be read are no proof that there is none.
    if !crate::rest::same_as_alone(world, op_name, setup) || crate::rest::blocks_past_the_first(world, op_name, setup) != Ok(Vec::new()) {
        let more = read();
        let new: Vec<Warning> = more.warnings.into_iter().filter(|w| !first.warnings.contains(w)).collect();
        first.warnings.extend(new);
        first.held = first.held.or(more.held);
    }
    first
}

/// The live read over the stock that stands in the setup (#9164).
fn live_warnings(world: &World, op_name: &str, op: &Operation, path: &Toolpath, script: Option<&str>) -> Option<Live> {
    live_over(world, op_name, op, path, script, || super::super::standing_top::corners(world, op_name, op.setup.as_deref()))
}

/// The height of the first rapid and the top of the block with these `corners`,
/// where the rapid does not come in above it (#9357).
pub(in super::super) fn low_over(world: &World, op_name: &str, op: &Operation, path: &Toolpath, corners: &[Point3]) -> Option<(f64, f64)> {
    let read = |over: &[Point3]| live_over(world, op_name, op, path, None, || over.to_vec()).map(|live| live.warns).unwrap_or_default();
    let alone = read(&[]);
    read(corners).into_iter().filter(|w| !alone.contains(w)).find_map(|w| match w {
        Warning::FirstTraverseLow { height_mm, top_mm, fixture: false, .. } => Some((height_mm, top_mm)),
        _ => None,
    })
}
