//! The steps of the program simulation for a reader that needs no paths (#9946): the operations whose setups the
//! stock enters. It is the rule of `plan_left_standing` and `carry::step_setups`; a test compares the two lists.
//!
//! - A cut that the simulation counts, at its own place, is a step. A touch probe, a torch, a wire and a jet are
//!   none, and a member of a pattern folder whose copy 1 is off is none (#9101).
//! - A program without such a cut goes over each of its operations.
//!
//! Provenance: our own design.

use flecs_ecs::prelude::World;

use super::{Cut, cut_of};

/// One operation of the program: its effective setup, and whether its cut counts.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub setup: Option<String>,
    counts: bool,
}

/// The operations of the program, in program order.
pub(crate) fn operations(world: &World) -> Vec<Step> {
    let off = crate::pattern_folder::off_their_place(world, None);
    let read = |(name, e): (String, flecs_ecs::prelude::Entity)| {
        let op = crate::model::operation_of(world, &e)?;
        Some(Step { counts: cut_of(world, &op) == Cut::Counted && !off.contains(&name), setup: crate::setup::effective(world, op.setup.as_deref()) })
    };
    crate::active_program::active(world).into_iter().filter_map(read).collect()
}

/// The setups that the stock enters in a program of these operations, one for each step. In a document with no setup
/// there is none: nothing is compared there, so the simulation's one step without a name is left out.
pub(crate) fn setups<'a>(ops: impl Iterator<Item = &'a Step> + Clone) -> Vec<&'a str> {
    let any = ops.clone().any(|op| op.counts);
    ops.filter(|op| op.counts || !any).filter_map(|op| op.setup.as_deref()).collect()
}

#[cfg(test)]
#[path = "stock_sim_steps_tests.rs"]
mod tests;
