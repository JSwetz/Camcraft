//! UI harness tests for the post picker (#6077): machine-aware filtering
//! (control family, kind, axis count), "Show all posts" toggle, non-matching
//! saved post preserved and marked, blank machine fallback, and natural sort.
//!
//! Provenance: our own structural UI tests over egui_kittest; no HSMWorks material.

use super::*;
use crate::egui_app::post_pick::{NOT_MATCHING, SHOW_ALL_LABEL};
use crate::state::SetupPage;
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

fn setup_post_harness() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    h
}

fn open_post_combo(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(Role::ComboBox, "Post").click();
    h.run_steps(5);
}

#[test]
fn tormach_770mx_filters_to_pathpilot_and_keeps_non_matching_saved_post_selected_and_marked() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    // Saved project has Haas selected before mounting Tormach 770MX.
    h.state_mut().state.pending.push_back(CommandKind::SelectPostNamed("Haas".into()));
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    h.run_steps(3);

    // Saved non-matching post stays selected and marked.
    assert_eq!(posting::post_of(&h.state().state.world), PostRef::Named("Haas".into()));
    let want_marked = format!("Haas {NOT_MATCHING}");
    let combo = h.get_by_role_and_label(Role::ComboBox, "Post");
    assert_eq!(combo.accesskit_node().value().as_deref(), Some(want_marked.as_str()));

    // Open combo: shows Tormach PathPilot and marked Haas, hides Fanuc and Heidenhain.
    open_post_combo(&mut h);
    assert!(h.query_by_role_and_label(Role::Button, "Tormach PathPilot").is_some());
    assert!(h.query_by_role_and_label(Role::Button, &want_marked).is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Fanuc").is_none());
    assert!(h.query_by_role_and_label(Role::Button, "Heidenhain").is_none());
    assert!(h.query_by_role_and_label(Role::Button, "Tormach PathPilot Lathe").is_none());

    // Close popup, toggle "Show all posts", and reopen -> full list becomes reachable.
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.get_by_role_and_label(Role::CheckBox, SHOW_ALL_LABEL).click();
    h.run_steps(3);
    open_post_combo(&mut h);
    assert!(h.query_by_role_and_label(Role::Button, "Fanuc").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Heidenhain").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Tormach PathPilot Lathe").is_some());
}

#[test]
fn five_axis_machine_excludes_three_axis_only_posts_and_shows_five_axis_posts() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("Tilt-head 5-axis".into()));
    h.run_steps(3);
    open_post_combo(&mut h);
    for expected in ["Doosan DNM", "Fanuc", "Haas", "Mach4"] {
        assert!(h.query_by_role_and_label(Role::Button, expected).is_some(), "{expected} should be shown for 5-axis machine");
    }
    for hidden in ["Heidenhain", "Mazak", "Grbl 1.1", "Siemens 840D"] {
        assert!(h.query_by_role_and_label(Role::Button, hidden).is_none(), "{hidden} is 3-axis only and must be hidden");
    }
}

#[test]
fn machine_without_match_data_shows_all_posts_naturally_sorted() {
    let _g = snapshot_guard();
    let mut h = setup_post_harness();
    // Blank machine file with neither general.kind nor kinematics axes nor controller.post.
    let dir = std::env::temp_dir().join(format!("camcraft_6077_blank_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mch = dir.join("blank.mch");
    std::fs::write(&mch, r#"{ "general": { "model": "Blank Machine" } }"#).expect("write blank mch");
    h.state_mut().state.pending.push_back(CommandKind::LoadMachineFile(mch));
    h.run_steps(3);

    open_post_combo(&mut h);
    let r810 = h.get_by_role_and_label(Role::Button, "Siemens 810M").rect().top();
    let r840 = h.get_by_role_and_label(Role::Button, "Siemens 840D").rect().top();
    assert!(r810 < r840, "Siemens 810M ({r810}) must appear above Siemens 840D ({r840})");
    assert!(h.query_by_role_and_label(Role::Button, "Fanuc Lathe").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Tormach PathPilot Plasma").is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
