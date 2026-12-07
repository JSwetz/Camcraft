//! #1953: the named layout checks of the setup pages (Setups, Settings,
//! Machine, Post, Fixtures, Tool list), split out of `page_layout.rs` (the
//! 400-line limit). Same page law: `assert_page_layout`.
//! Gate map: covers ui::egui_app::pages (setup pages).
//! Provenance: our own page law over the egui_kittest AccessKit tree; no
//! HSMWorks material involved.

use super::page_layout::{assert_page_layout, page};
use super::*;
use crate::state::SetupPage;

#[test]
fn layout_page_setups() {
    let _g = snapshot_guard();
    let h = page(UiTarget::Setups);
    assert_page_layout(&h, "Setups", &["Setup1", "Carry stock and WCS over", "Guided setup…", "Export setup sheets…"]);
}

#[test]
fn layout_page_setup_settings() {
    let _g = snapshot_guard();
    let h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    assert_page_layout(&h, "Setup settings", &["Its own stock (the Stock node)", "+Y by Edge", "+X by Edge", "Place origin"]);
}

#[test]
fn layout_page_setup_machine() {
    let _g = snapshot_guard();
    let h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    assert_page_layout(&h, "Setup machine", &["This setup has its own machine", "Machine library", "Load machine (.mch)"]);
    // #2105: "Refresh" no longer stacks under the combo - it shares the
    // Library row, right of it. The action row's place above the page's
    // visible bottom is the pin test's job:
    // `machine_page::the_machine_page_buttons_fit_without_scrolling_at_720_px`.
    let lib = h.query_by_label("Machine library").expect("the library combo").rect();
    let refresh = h.query_by_label("Refresh machine list").expect("the refresh button").rect();
    assert!((lib.top() - refresh.top()).abs() < 2.0, "Refresh shares the Library row: {lib:?} {refresh:?}");
    assert!(refresh.left() > lib.left(), "Refresh right of the combo: {lib:?} {refresh:?}");
}

#[test]
fn layout_page_setup_post() {
    let _g = snapshot_guard();
    let h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    assert_page_layout(
        &h,
        "Setup post",
        &["This setup has its own post", "Load post (.cps)", "Show all posts", "Skip pauses and homes", "This setup has its own post options"],
    );
    // #3996: the Agie inspection section is Agie-only; this setup mounts no Agie machine.
    assert!(h.query_by_label_contains("Agie nominal inspection").is_none(), "no Agie section on a non-Agie setup");
}

#[test]
fn layout_page_setup_fixtures() {
    let _g = snapshot_guard();
    let h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures));
    assert_page_layout(&h, "Setup fixtures", &["Import fixture…", "Add built-in vise…", "Add accessory…", "Add fixture plate…"]);
}

#[test]
fn layout_page_setup_tools() {
    let _g = snapshot_guard();
    let h = page(UiTarget::SetupNode("Setup1".into(), SetupPage::Tools));
    assert_page_layout(&h, "Setup tool list", &["Tools in this setup", "Export tool list…", "Export setup sheets…"]);
}
