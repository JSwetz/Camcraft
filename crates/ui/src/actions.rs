//! One entry point per command: what every surface (ribbon, tree,
//! shortcuts) fires, so no surface forks command-queue logic of its own.
//! The menu surface retired with the imgui shell at M-g; two menu-only helpers
//! (`new_operation`, `delete_operation`) left with it - the ribbon's Create/Delete cells cover both.
//!
//! Provenance: our own module, the standard "actions layer" pattern of CAM
//! shells. The rule it exists to enforce: a surface never pushes a
//! `CommandKind` directly and never writes world state - it calls one of
//! these. Enabling/disabling stays with the surface (it knows what the
//! user can act on), but the effect lives here exactly once.

mod deviate;

use crate::operations::quick_params;
use crate::state::{CommandKind, LayoutRequest, Panel, State, UiTarget};
use crate::viewport::ProjectionMode;

pub use deviate::{deviate_readout, machine_vote};
pub(crate) use deviate::{ensure_field_view, toggle_deviate};

/// File menu: ask for a mesh to import (the dialog itself runs in
/// `State::run`, never mid-frame).
pub(crate) fn open_model_dialog(state: &mut State) {
    state.pending.push_back(CommandKind::OpenModelDialog);
}

pub(crate) fn new_document(state: &mut State) {
    state.pending.push_back(CommandKind::NewDocument);
}

pub(crate) fn activate_document(state: &mut State, id: crate::state::DocumentId) {
    state.pending.push_back(CommandKind::ActivateDocument(id));
}

pub(crate) fn close_document(state: &mut State, id: crate::state::DocumentId) {
    state.pending.push_back(CommandKind::CloseDocument(id));
}

pub(crate) fn open_project(state: &mut State) {
    state.pending.push_back(CommandKind::OpenProjectDialog);
}

pub(crate) fn save_project(state: &mut State) {
    state.pending.push_back(CommandKind::SaveProjectDialog);
}

pub(crate) fn save_project_as(state: &mut State) {
    state.pending.push_back(CommandKind::SaveProjectAsDialog);
}

/// Post every operation to one NC program (M1.7b). The dialog arm picks
/// the path; the gate itself - generated, fresh, warning-free or refused
/// by name - lives once in the app layer (camcraft_app::posting).
pub(crate) fn post_program(state: &mut State) {
    state.pending.push_back(CommandKind::PostProgramDialog);
}

/// Close the app through the same queue as everything else (the window
/// button and, since M-g, Ctrl+Q both land here).
pub(crate) fn quit(state: &mut State) {
    state.pending.push_back(CommandKind::Quit);
}

/// The unsaved-changes prompt's answer (#107), through the same queue.
pub(crate) fn resolve_unsaved(state: &mut State, choice: crate::unsaved::UnsavedChoice) {
    state.pending.push_back(CommandKind::ResolveUnsaved(choice));
}

/// The overwrite prompt's answer (#3608): its effect goes through the queue.
pub(crate) fn resolve_overwrite(state: &mut State, choice: crate::save_guard::OverwriteChoice) {
    state.resolve_overwrite(choice);
}

pub(crate) fn undo(state: &mut State) {
    state.pending.push_back(CommandKind::Undo);
}

pub(crate) fn redo(state: &mut State) {
    state.pending.push_back(CommandKind::Redo);
}

pub(crate) fn delete_selected(state: &mut State) {
    state.pending.push_back(CommandKind::DeleteSelected);
}

pub(crate) fn copy_operation(state: &mut State, name: &str) {
    state.copy_operation(name);
}

pub(crate) fn paste_operation(state: &mut State) {
    state.paste_operation();
}

/// View: reframe the camera on the whole document (ephemeral, no command).
pub(crate) fn frame_all(state: &mut State) {
    state.pending.push_back(CommandKind::FrameAll);
}

/// View: look at one world point, keeping orientation and zoom (the
/// Deviate bar's jump - a located verdict you cannot fly to is only
/// half located; ephemeral like every other camera move, no command).
pub(crate) fn frame_at(state: &mut State, p: [f64; 3]) {
    state.cam.target = p;
}

/// View: look at the current target along a world direction - the
/// view cube's face/edge/corner law resolving to `Camera::toward`
/// (ephemeral, like the camera itself - no command; `target` and `dist`
/// survive, so orienting never pans or zooms).
pub(crate) fn orient_view(state: &mut State, d: [f64; 3]) {
    state.cam = state.cam.toward(d);
}

/// View: the true isometric (`ISO_YAW`, `ISO_PITCH`) - what `FrameAll`
/// lands on, spelled as an orientation for the nav bar.
pub(crate) fn view_iso(state: &mut State) {
    state.cam = state.cam.oriented(crate::view_frame::ISO_YAW, crate::view_frame::ISO_PITCH);
}

/// View: flip perspective and orthographic (parallel) projection
/// (#434) - a direct field flip on the camera like every other view
/// toggle (ephemeral, never a command, never saved); `target`, `dist`
/// and orientation survive, and the ortho half-height equals what
/// perspective sees at the target plane, so the framing never jumps.
pub(crate) fn toggle_projection(state: &mut State) {
    state.cam.projection = match state.cam.projection {
        ProjectionMode::Perspective => ProjectionMode::Orthographic,
        ProjectionMode::Orthographic => ProjectionMode::Perspective,
    };
    *state.status = match state.cam.projection {
        ProjectionMode::Perspective => "perspective projection".to_owned(),
        ProjectionMode::Orthographic => "orthographic projection".to_owned(),
    };
}

/// Point the context panes at `t`. Pure view state: the panes read it through
/// `State::pane_target`, which validates it each frame. A surface that also changes
/// what the world highlights (tree nodes, viewport picks) pushes a `Select`.
pub(crate) fn target(state: &mut State, t: UiTarget) {
    crate::transform_target::cancel_drags(state);
    // A retarget ends the blank new-tool form (#2397).
    state.new_tool_form = false;
    // #6571: the Post node opens the Post process window.
    if state.post_node_opens_window(&t) {
        return;
    }
    if state.machine_node_opens_window(&t) {
        return;
    }
    if let UiTarget::Tool(name) = &t {
        // #3892: the empty name is the tool library: every door opens its window.
        if name.is_empty() {
            state.open_tool_library();
            return;
        }
        if state.tool_shape_editor.is_some() {
            state.close_tool_shape_editor();
        }
        state.layout_request = Some(LayoutRequest::Show(Panel::Properties));
    }
    if matches!(&t, UiTarget::ModelGroup(_)) {
        state.layout_request = Some(LayoutRequest::Show(Panel::Properties));
    }
    state.ui_target = t;
}

/// #2397: start a blank numbered tool in Properties. The empty Tool target
/// is the destination; `new_tool_form` says which face of it shows.
pub(crate) fn begin_new_tool(state: &mut State) {
    let draft = state.new_tool_draft();
    state.tool_ui = draft;
    state.close_tool_shape_editor();
    state.new_tool_form = true;
    state.layout_request = Some(LayoutRequest::Show(Panel::Properties));
    state.ui_target = UiTarget::Tool(String::new());
}

/// #2397: open the tool shape editor window on `name` - the body, the
/// profile and the holder, the settings left in Properties. View state
/// like `target`: opening queues nothing; closing is the window's ✕ or the
/// ghost law, and only the shape buttons push a command.
pub(crate) fn open_tool_shape_editor(state: &mut State, name: &str) {
    state.tool_ui.name = name.to_owned();
    state.sync_tool_ui();
    state.tool_shape_editor = Some(name.to_owned());
    state.new_tool_form = false;
    // #371: a fresh body draft per opening; it mirrors the tool's body.
    state.tool_body_ui = crate::state::ToolBodyUi::default();
    state.tool_profile_ui = crate::state::ToolProfileUi::default();
    state.tool_cutter_ui = crate::state::ToolCutterUi::default();
}

/// Quick-add an operation of `kind` (index into the registry the ribbon's
/// Create cells follow): name it after the kind it is - "2D Pocket2" says
/// what geometry is coming, the way a pressed tool previews its work
/// (M9.1) - give it the newest tool that can cut the kind (the M10.1
/// tool law's table, asked of app), cut the stock with retyped default
/// params, then make it both selected and targeted so the operation's
/// own pane lands on the click. Without a tool the refusal is loud on
/// the status line - the ribbon disables the button too, but every
/// surface shares this one effect. With tools but none that fit, the
/// newest one is handed on so `CreateOperation` refuses by name.
pub(crate) fn add_operation(state: &mut State, kind: usize) {
    let fitting = camcraft_app::operation::KindInfo::ALL
        .get(kind)
        .map(|k| camcraft_app::operation::tool_gate::fitting_tools(&state.world, k))
        .unwrap_or_default();
    // #532: a kind that mounts no library tool (the wire EDM's) is
    // created naming none - its door then asks for what it does need.
    let toolless = camcraft_app::operation::KindInfo::ALL.get(kind).is_some_and(|k| !k.mounts_tool());
    let picked = if toolless { Some(String::new()) } else { fitting.last().cloned().or_else(|| state.tool_names().pop()) };
    let Some(tool) = picked else {
        *state.status = String::from("cannot add an operation: no tool in the document");
        return;
    };
    let label = camcraft_app::operation::KindInfo::ALL
        .get(kind)
        .map_or("Operation", |k| k.label);
    let Some(name) = state.next_operation_name(label) else {
        *state.status = format!("cannot add an operation: no free name for {label}");
        return;
    };
    let mut params = quick_params(kind);
    // #6882: the one seed chain and the one wire condition seed, through
    // the app's doors - MCP `add_operation` applies the same two, so both
    // doors give the same operation for the same request. (#535 / #2011:
    // a quick-add wire contour picks the first condition compatible with
    // its mounted wire tool, falling back to the first stated condition so
    // the command refuses with a helpful message if none match; M11.3,
    // #3475, #1531 and #890: each seed acts only on the kinds it speaks
    // to.)
    if let Some(t) = camcraft_app::model::find_by_name(&state.world, &tool)
        .and_then(|e| camcraft_app::model::tool_of(&state.world, &e))
    {
        camcraft_app::operation::seed_for_tool(&state.world, &mut params, &t);
    }
    camcraft_app::operation::seed_condition(&state.world, &tool, &mut params);
    // #8332: a turning kind takes the one part as its source, as MCP's does.
    let src = camcraft_app::operation::seed_source(&state.world, kind);
    state.pending.push_back(CommandKind::CreateOperation {
        name: name.clone(),
        tool,
        src,
        params,
    });
    state.pending.push_back(CommandKind::Select(Some(name.clone())));
    state.ui_target = UiTarget::Operation(name);
}

/// Generate the selected operation, if any - surfaces gate the menu item
/// on the same question. Routes through the same arm as the pane button,
/// so a visible dirty draft is applied before generating from here too.
pub(crate) fn generate_selected(state: &mut State) {
    if let Some(name) = state.selected_operation() {
        state.pending.push_back(CommandKind::GenerateOperationDraft(name));
    }
}
