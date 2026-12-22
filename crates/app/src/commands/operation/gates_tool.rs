//! Tool presence and toolless-kind command gates (split from `commands/operation/gates.rs`).
//!
//! Provenance: our own domain model, following the same command pattern
//! as `gates_heights.rs`.

use flecs_ecs::prelude::World;

use crate::commands::CommandError;
use crate::model;
use crate::operation::OpParams;

/// The tool door: every operation kind that mounts a tool names an
/// existing library tool; toolless kinds refuse any non-empty tool name.
pub(super) fn tool_door(world: &World, params: &OpParams, tool: &str) -> Result<(), CommandError> {
    if !params.kind().info().mounts_tool() {
        return if tool.trim().is_empty() {
            Ok(())
        } else {
            Err(CommandError::Invalid(format!(
                "{} mounts no tool - omit the tool (got '{tool}')",
                params.kind()
            )))
        };
    }
    check_tool(world, tool)
}

fn check_tool(world: &World, tool: &str) -> Result<(), CommandError> {
    match model::find_by_name(world, tool) {
        Some(e) if model::is_tool(world, &e) => Ok(()),
        Some(_) => Err(CommandError::Invalid(format!("'{tool}' is not a tool"))),
        None => Err(CommandError::NotFound(tool.to_string())),
    }
}
