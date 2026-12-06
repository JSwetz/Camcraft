//! #5501 (UI revD slice 7c): the machine-mode card at the left of the
//! ribbon card, its mode list, the setup machine picker button under it,
//! and its folded mode-name-only form.
//! Gate map: covers ui::egui_app::panes::mode_card, ui::egui_app::panes::ribbon_strip, ui::egui_app::panes::mode_tabs.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use camcraft_app::machine::{self, Kind};
use egui::accesskit::Role;

use crate::machine_modes::MACHINE_MODES;
use crate::state::{CommandKind, SetupPage, UiTarget};

use super::*;

fn shell(w: f32, hgt: f32) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(w, hgt))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    h
}

/// #5501: assert the machine-mode card sits left of the ribbon card above
/// the dock tabs, with "Machine" under the mode name and no mode tab row.
pub(super) fn assert_shell_mode_card_layout(h: &Harness<'static, ShellUi>, tab_y: f32) {
    let mode_btn = h
        .get_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME))
        .rect();
    let machine_btn = h
        .get_by_role_and_label(Role::Button, panes::MACHINE_NAME)
        .rect();
    let setup_tab = h.get_by_role_and_label(Role::Tab, "Setup").rect();
    assert!(machine_btn.bottom() < tab_y, "shell: machine-mode card sits above the dock tabs");
    assert!(machine_btn.top() > mode_btn.top(), "shell: Machine button sits under the mode name");
    assert!(mode_btn.right() < setup_tab.left(), "shell: mode card sits left of the ribbon card");
    assert!(machine_btn.right() < setup_tab.left(), "shell: Machine button stays inside the mode card");
    for old_tab in ["Turning", "Mill-turning", "Plasma cutting", "Wire EDM", "Sinker EDM"] {
        assert!(
            h.query_by_role_and_label(Role::Tab, old_tab).is_none(),
            "shell: no mode tab row ({old_tab})"
        );
    }
}

#[test]
fn the_card_names_the_mode_and_opens_the_mode_list() {
    let mut h = shell(1366.0, 768.0);
    let mode_label = format!("{}: Milling", panes::MODE_NAME);
    let mode_rect = h.get_by_role_and_label(Role::Button, &mode_label).rect();
    let machine_rect = h.get_by_role_and_label(Role::Button, panes::MACHINE_NAME).rect();
    let setup_tab = h.get_by_role_and_label(Role::Tab, "Setup").rect();
    assert!(mode_rect.right() < setup_tab.left(), "mode card sits left of the ribbon card");
    assert!(machine_rect.top() > mode_rect.top(), "Machine sits under the mode name");
    assert!(machine_rect.right() < setup_tab.left());
    let texts = super::structural::painted(&h);
    assert!(
        texts.iter().any(|(t, p)| t == "Machine" && machine_rect.contains(*p)),
        "painted Machine label sits inside the machine button"
    );

    h.get_by_role_and_label(Role::Button, &mode_label).click();
    h.run_steps(3);
    assert!(h.state().state.ribbon_view.mode_open);
    for (_, caption, _) in MACHINE_MODES {
        h.get_by_role_and_label(Role::MenuItem, caption);
    }
    let menu_top = h.get_by_role_and_label(Role::MenuItem, MACHINE_MODES[0].1).rect().top();
    assert!(menu_top > machine_rect.bottom(), "mode list opens below the mode card");
}

#[test]
fn a_mode_switch_from_the_list_is_one_undo_step() {
    let mut h = shell(1366.0, 768.0);
    assert_eq!(machine::kind_of(&h.state().state.world), Kind::Mill);
    h.get_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME)).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::MenuItem, "Turning").click();
    h.run_steps(3);
    assert_eq!(machine::kind_of(&h.state().state.world), Kind::Lathe);
    h.get_by_role_and_label(Role::Button, &format!("{}: Turning", panes::MODE_NAME));

    h.get_by_role_and_label(Role::Button, "Undo").click();
    h.run_steps(3);
    assert_eq!(machine::kind_of(&h.state().state.world), Kind::Mill, "one undo restores Milling");
    h.get_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME));
}

#[test]
fn machine_opens_the_machine_picker() {
    let mut h = shell(1366.0, 768.0);
    h.get_by_role_and_label(Role::Button, panes::MACHINE_NAME).click();
    h.run_steps(3);
    assert_eq!(
        h.state().state.ui_target,
        UiTarget::SetupNode(String::new(), SetupPage::Machine)
    );
    h.get_by_label("Machine library");

    // With an explicit active setup, Machine opens that setup's Machine page.
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);
    let setup = camcraft_app::setup::active(&h.state().state.world).expect("active setup");
    crate::actions::target(&mut h.state_mut().state, UiTarget::Stock);
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, panes::MACHINE_NAME).click();
    h.run_steps(3);
    assert_eq!(
        h.state().state.ui_target,
        UiTarget::SetupNode(setup.clone(), SetupPage::Machine)
    );
    h.get_by_label(&format!("Machine - {setup}"));
    h.get_by_label("Machine library");
}

#[test]
fn folded_card_shows_mode_name_only_and_hides_machine_button() {
    let mut h = shell(1366.0, 768.0);
    h.get_by_role_and_label(Role::Button, panes::FOLD_NAME).click();
    h.run_steps(4);
    assert!(h.state().state.ribbon_view.folded);
    assert!(
        h.query_by_role_and_label(Role::Button, panes::MACHINE_NAME).is_none(),
        "folded mode card hides Machine"
    );
    let mode_label = format!("{}: Milling", panes::MODE_NAME);
    let mode_rect = h.get_by_role_and_label(Role::Button, &mode_label).rect();
    let pal = theme::current();
    assert!(
        mode_rect.height() <= pal.ribbon_tab_h,
        "folded mode button fits the tab row height: {mode_rect:?}"
    );
    // Clicking the folded mode card still opens the mode list.
    h.get_by_role_and_label(Role::Button, &mode_label).click();
    h.run_steps(3);
    assert!(h.state().state.ribbon_view.mode_open);
    h.get_by_role_and_label(Role::MenuItem, "Turning");
}

#[test]
fn card_and_ribbon_fit_at_1366_and_1024_in_dark_and_light() {
    let _g = snapshot_guard();
    for light in [false, true] {
        for (w, hgt) in [(1366.0, 768.0), (1024.0, 640.0)] {
            let mut h = shell(w, hgt);
            if light {
                theme_set(&h.state_mut().state.world, &ThemeRef::Named("light".to_owned()));
                h.run_steps(3);
            }
            let mode = h
                .get_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME))
                .rect();
            let machine = h.get_by_role_and_label(Role::Button, panes::MACHINE_NAME).rect();
            let setup = h.get_by_role_and_label(Role::Tab, "Setup").rect();
            let post = h.get_by_role_and_label(Role::Tab, "Post").rect();
            assert!(mode.left() >= 8.0 && machine.left() >= 8.0, "{w}x{hgt} light={light}");
            assert!(mode.right() < setup.left() && machine.right() < setup.left(), "{w}x{hgt} light={light}");
            assert!(machine.top() > mode.bottom() - 1.0, "{w}x{hgt} light={light}");
            assert!(post.right() < w - 8.0, "{w}x{hgt} light={light}");
            if light {
                theme_set(&h.state_mut().state.world, &ThemeRef::Dark);
                h.run_steps(1);
            }
        }
    }
}

#[test]
fn every_mode_caption_fits_its_card_without_elision() {
    for (w, hgt) in [(1366.0, 768.0), (1024.0, 640.0)] {
        let mut h = shell(w, hgt);
        for (kind, caption, _) in MACHINE_MODES {
            crate::machine_modes::set_machine_mode(&mut h.state_mut().state, kind);
            h.run_steps(3);
            let btn = h.get_by_role_and_label(Role::Button, &format!("{}: {caption}", panes::MODE_NAME)).rect();
            let setup = h.get_by_role_and_label(Role::Tab, "Setup").rect();
            assert!(btn.right() < setup.left(), "{w}x{hgt} {caption}: card overlaps ribbon card");
            let texts = super::structural::painted(&h);
            assert!(
                texts.iter().any(|(t, p)| t == caption && btn.contains(*p)),
                "{w}x{hgt} {caption}: painted mode label sits inside its card"
            );
        }
    }
}
