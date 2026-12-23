//! Operation-level post-review refusals (#1517, #4718).

use flecs_ecs::prelude::*;

use crate::model;

/// Review refusal for an operation saved with parameters that need repair.
pub(crate) fn review_problem_of(world: &World, key: &str, entity: &Entity) -> Option<String> {
    if let Some(op) = model::operation_of(world, entity) {
        if let Some(why) = op.params.face_floor_stock_refusal() {
            return Some(format!("{key}: {why}"));
        }
        if let Some(why) =
            crate::operation::floor_stock_depth_refusal(world, op.setup.as_deref(), Some(&op.src), &op.params)
        {
            return Some(format!("{key}: {why}"));
        }
    }
    let meta = model::operation_meta_of(world, entity);
    if meta.needs_review.is_empty() {
        return None;
    }
    let label = meta.label.unwrap_or_else(|| key.to_owned());
    Some(format!(
        "{label}: needs review before posting ({}) - inspect the operation and mark it reviewed",
        meta.needs_review.join("; ")
    ))
}

/// #7774, **Path kernel on main**: a V2 path is shown and simulated, and
/// never posted until the switch PR of its kind. The post gate
/// ([`review_problems`]) and the post's record stream
/// (`posting::op_streams_through`) read this; the walk that the simulation
/// and the playback share (`posting::gated_ops`) does not (#7785).
pub(crate) fn experimental_problem(world: &World, key: &str, entity: &Entity) -> Option<String> {
    is_experimental(world, entity).then(|| {
        format!(
            "{key}: the path is experimental (DEBUGGING V2 PATHS) and cannot be posted - turn DEBUGGING V2 PATHS off and generate again"
        )
    })
}

/// True when the path on record was planned by the V2 path planner: the
/// one test that the UI mark reads too (#8179).
pub(crate) fn is_experimental(world: &World, entity: &Entity) -> bool {
    crate::operation::planner_choice::is_v2_path(world, entity)
}

/// #8180: the planner of the current path of `entity`, `planner` (v1 or v2)
/// and `experimental` (a v2 path, which the post refuses), on an operation
/// row of MCP and the script; no key when the operation has no path.
pub(crate) fn planner_fields(world: &World, entity: &Entity, row: &mut serde_json::Value) {
    if model::with_toolpath(world, entity, |_| ()).is_some() {
        let v2 = is_experimental(world, entity);
        row["planner"] = serde_json::json!(if v2 { "v2" } else { "v1" });
        row["experimental"] = serde_json::json!(v2);
    }
}

/// Every unsuppressed operation still carrying migration `needs_review` notes (#1517).
pub(super) fn review_problems(world: &World) -> Vec<String> {
    crate::active_program::active(world)
        .into_iter()
        .filter_map(|(name, e)| review_problem_of(world, &name, &e).or_else(|| experimental_problem(world, &name, &e)))
        .collect()
}

/// `ops`, or the hold line of the first one whose path is experimental
/// (#7785): a V2 path walks the program for the simulation and the
/// playback, and its records are never written.
pub(super) fn unheld(world: &World, ops: Vec<(String, Entity)>) -> Result<Vec<(String, Entity)>, String> {
    match ops.iter().find_map(|(name, e)| experimental_problem(world, name, e)) {
        Some(why) => Err(why),
        None => Ok(ops),
    }
}
