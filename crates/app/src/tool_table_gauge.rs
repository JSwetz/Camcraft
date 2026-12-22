//! #8035: what a Hurco `.TCM` row states of a tool's gauge length. A
//! library holder states its own (`HolderRef::gauge_len`); a tool with no
//! body, or with a lathe body, writes its record's holder length as
//! before. A drawn profile, an imported body and a component stack state
//! none: the height of the holder body above the shank is no gauge
//! length, so the file leaves `AbsoluteGaugeLength` out and the export
//! names each such tool in a warning.
//!
//! Provenance: our own reading of the document's tool bodies.

use flecs_ecs::prelude::World;

use super::RowGauge;
use crate::model;
use crate::schema::ToolBody;
use crate::tool_body::BodyFrame;
use crate::tool_numbers;

/// The gauge a tool table row of a tool with the body `body` states.
pub(super) fn row_gauge(body: &ToolBody) -> RowGauge {
    match (&body.library, &body.frame) {
        (Some(r), _) => RowGauge::Known(r.gauge_len),
        (None, BodyFrame::Lathe { .. }) => RowGauge::Stored,
        (None, BodyFrame::Spindle { .. }) => RowGauge::Unknown,
    }
}

/// One warning for each document tool, in tool number order, whose
/// holder states no gauge length: the Hurco file writes none for it.
pub(super) fn unknown_gauge_warnings(world: &World) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for (name, number) in tool_numbers::numbers(world)? {
        let Some(entity) = model::find_by_name(world, &name) else { continue };
        let Some(body) = crate::tool_body::body_of(world, &entity) else { continue };
        if row_gauge(&body) != RowGauge::Unknown {
            continue;
        }
        let holder = if crate::tool_assembly::assembly_of(world, &entity).is_some() {
            "component stack".to_owned()
        } else if body.spun.is_some() {
            "drawn holder profile".to_owned()
        } else {
            format!("holder body '{}'", body.source)
        };
        out.push((number, format!(
            "tool '{name}' (T{number}): its {holder} states no gauge length, so the file has no AbsoluteGaugeLength for it, \
             an import of the file gives the tool no holder, \
             and its length is to be measured or entered at the control"
        )));
    }
    out.sort();
    Ok(out.into_iter().map(|(_, w)| w).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, ConvertToComponents, History, SetToolBody};

    /// No component stack reaches a Hurco file today (the holder diameter
    /// refusal stops it), so the warning's kind is read here: a stack is
    /// named a stack, never the drawn profile its body is built as, and a
    /// library holder gets no warning.
    #[test]
    fn a_component_stack_is_named_a_stack_and_a_library_holder_is_not_named() {
        let w = crate::world::new_world();
        let mut h = History::default();
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool");
        for name in ["Stack", "Linked"] {
            h.execute(&w, AddTool::new(&w, name, tool.clone()).expect("tool"));
            h.execute(&w, SetToolBody::library(&w, name, "BT30 ER20", None, None).expect("holder"));
        }
        h.execute(&w, ConvertToComponents::new(&w, &["Stack".to_owned()]).expect("convert"));
        let warnings = unknown_gauge_warnings(&w).expect("warnings");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].starts_with("tool 'Stack' (T1): its component stack states no gauge length"), "{warnings:?}");
    }
}
