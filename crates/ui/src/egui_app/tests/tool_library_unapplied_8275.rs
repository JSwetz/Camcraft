//! #8275: the tool editor's footer Apply writes each draft of the editor -
//! the form, the holder, the body and the component stack - as one undo
//! step, and Cancel, the way back, the list rail and the window's close
//! button ask first while a draft holds unapplied edits: the question names
//! each draft, "Keep editing" keeps them, and only the named Discard drops
//! them.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::kit_prompt, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use camcraft_app::holder_library::HolderRef;
use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::tool_library_assembly::{body, holder, open_body, pick, reference, tall_window, window};
use super::tool_library_components::{A, INSERT, done, lib_dir, shell, shop, undo};
use super::tool_library_editor::{H, click_window_button, library_window, open_in_window};
use super::*;
use crate::egui_app::tool_library_dialog::frame::{APPLY, BACK, CANCEL, CLOSE_WINDOW};
use crate::egui_app::tool_library_dialog::stack;

// #8275 (pre-review of #8307): a lathe body, an outline, an emptied stack,
// two holder-body drafts, the rail and the Properties door.
#[path = "tool_library_unapplied_8275_more.rs"]
mod more;
// Round 2: the holder re-read after a body or stack lands, the doors.
#[path = "tool_library_unapplied_8275_sfa.rs"]
mod sfa;

const TOOL: &str = "EM-0600-4FL";
/// The question's confirm: `kit_prompt::named("Discard", [tool])`.
const DISCARD: &str = "Discard EM-0600-4FL";
/// The question's Cancel.
const KEEP: &str = "Keep editing";

fn open_tool(h: &H) -> Option<String> {
    h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned)
}

fn asking(h: &H) -> bool {
    h.query_by_label(DISCARD).is_some()
}

fn bt30() -> HolderRef {
    HolderRef { entry: "BT30 ER20".into(), gauge_len: 60.0, projection: 55.0 }
}

/// The window's close button (the kit title row's).
fn close_window(h: &mut H) {
    library_window(h).get_by_role_and_label(Role::Button, CLOSE_WINDOW).click();
    h.run_steps(3);
}

fn keep_editing(h: &mut H) {
    h.get_all_by_label(KEEP).last().unwrap_or_else(|| panic!("the question's {KEEP}")).click();
    h.run_steps(3);
}

fn discard(h: &mut H) {
    h.get_by_label(DISCARD).click();
    h.run_steps(3);
}

/// The reported case: a holder picked in the list, then the footer's
/// Apply. The holder is the tool's, also after the editor is opened again.
#[test]
fn the_footer_apply_writes_the_picked_holder() {
    let mut h = window();
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert_eq!(reference(&h, TOOL), Some(bt30()), "status: {}", h.state().state.status);
    assert!(h.state().state.unapplied_drafts().is_empty(), "{:?}", h.state().state.unapplied_drafts());
    click_window_button(&mut h, CANCEL);
    assert!(!asking(&h), "nothing is unapplied, so Cancel does not ask");
    assert_eq!(open_tool(&h), None, "Cancel went back to the list");
    open_in_window(&mut h, TOOL);
    assert_eq!(reference(&h, TOOL), Some(bt30()));
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT30 ER20"), "the editor shows the stored holder");
}

/// A form edit and a holder pick land on one Apply as ONE undo step, and
/// one undo gives back the tool without the holder.
#[test]
fn a_form_edit_and_a_holder_are_one_undo_step() {
    let mut h = window();
    let before = done(&h);
    let flute = super::tool_library_editor::tool(&h, TOOL).flute_len;
    super::tool_library_editor::draft(&mut h).flute_len = flute + 2.0;
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    let stored = super::tool_library_editor::tool(&h, TOOL);
    assert!((stored.flute_len - (flute + 2.0)).abs() < 1e-9, "the form landed");
    assert_eq!(reference(&h, TOOL).map(|r| r.entry), Some("BT30 ER20".to_owned()), "the holder landed");
    assert_eq!(done(&h), before + 1, "one Apply is one undo step");
    undo(&mut h);
    assert_eq!(reference(&h, TOOL), None, "one undo takes the holder away");
    assert!((super::tool_library_editor::tool(&h, TOOL).flute_len - flute).abs() < 1e-9, "and the form edit");
}

/// Cancel with an unapplied holder asks first and names the holder; Keep
/// editing keeps the pick; the named Discard drops it and stores nothing.
#[test]
fn cancel_asks_before_it_drops_a_holder() {
    let mut h = window();
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, CANCEL);
    assert!(asking(&h), "Cancel asks while the holder is not applied");
    assert!(h.query_all_by_label_contains("unapplied changes in the holder").next().is_some(), "the question names the holder");
    assert_eq!(open_tool(&h).as_deref(), Some(TOOL), "the editor stays while it asks");
    keep_editing(&mut h);
    assert!(!asking(&h));
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT30 ER20"), "Keep editing keeps the pick");
    click_window_button(&mut h, BACK);
    assert!(asking(&h), "the way back asks too");
    discard(&mut h);
    assert_eq!(open_tool(&h), None, "Discard goes back to the list");
    assert_eq!(reference(&h, TOOL), None, "nothing was stored");
}

/// The window's close button asks too; Discard closes the window.
#[test]
fn closing_the_window_asks_before_it_drops_a_holder() {
    let mut h = window();
    pick(&mut h, "BT30 ER20");
    close_window(&mut h);
    assert!(asking(&h), "the close button asks while the holder is not applied");
    assert!(h.state().state.tool_library.is_some(), "the window stays while it asks");
    discard(&mut h);
    assert!(h.state().state.tool_library.is_none(), "Discard closes the window");
    assert_eq!(reference(&h, TOOL), None);
}

/// A clean editor closes and goes back without a question.
#[test]
fn a_clean_editor_never_asks() {
    let mut h = window();
    click_window_button(&mut h, BACK);
    assert!(!asking(&h) && open_tool(&h).is_none(), "a clean way back does not ask");
    open_in_window(&mut h, TOOL);
    close_window(&mut h);
    assert!(!asking(&h) && h.state().state.tool_library.is_none(), "a clean close does not ask");
}

/// An imported body lands on the footer's Apply.
#[test]
fn the_footer_apply_writes_the_body() {
    let mut h = tall_window(TOOL);
    open_body(&mut h);
    let path = super::tool_body::temp_stl("unapplied8275");
    super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    let top = super::tool_body::shank_top(&h.state().state);
    h.state_mut().state.with_library_draft(|st, _| {
        st.import_tool_body_from(&path);
        st.tool_body_ui.offset = top;
    });
    h.run_steps(2);
    assert_eq!(body(&mut h).source, "holder.stl");
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    let st = &h.state().state;
    let landed = model::find_by_name(&st.world, TOOL).and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e));
    assert!(landed.is_some_and(|b| !b.facets.is_empty()), "the body landed; status: {}", st.status);
    assert_eq!(done(&h), before + 1, "one undo step");
    assert!(h.state().state.unapplied_drafts().is_empty(), "{:?}", h.state().state.unapplied_drafts());
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
}

/// A component stack lands on the footer's Apply.
#[test]
fn the_footer_apply_writes_the_stack() {
    let dir = lib_dir("unapplied8275");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in_window(&mut h, A);
    let table = ta::components(&h.state().state.world);
    let mut links: Vec<AssemblyLink> = Vec::new();
    for want in ["bt40-cyl20", "fly-25", INSERT] {
        let offer = stack::candidates(&links, &table);
        let Some((_, link)) = offer.iter().find(|(_, l)| l.component == want) else {
            panic!("{want} is offered: {offer:?}");
        };
        links.push(link.clone());
    }
    let doc = h.state().state.doc_version;
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.stack = Some(crate::state::StackDraft { tool: A.to_owned(), synced: doc, links: links.clone() });
    }
    h.run_steps(2);
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    let st = &h.state().state;
    let stored = model::find_by_name(&st.world, A).and_then(|e| ta::assembly_of(&st.world, &e)).map(|a| a.0);
    assert_eq!(stored.as_ref(), Some(&links), "the stack landed; status: {}", st.status);
    assert_eq!(done(&h), before + 1, "one undo step");
    let _ = std::fs::remove_dir_all(&dir);
}
