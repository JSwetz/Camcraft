//! #8745: Machines window pins for detecting when a mounted machine copy
//! differs from its `.mch` file, listing the differences, keeping double-click
//! and Enter select-only on differing rows, and updating only from the explicit
//! "Update <setup> from the file" button with undo.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window and ui::egui_app::machines_pane.

use super::*;

fn library_at_60hz(size: Vec2, dir: Option<std::path::PathBuf>) -> H {
    let mut sh = ShellUi::seeded();
    sh.state.machines_pane.user_dir = Some(dir);
    let mut h = Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(frame, sh);
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    open_window(&mut h, "Setup1");
    let at = h.get_by_role_and_label(Role::Tab, "Library").rect().center();
    click_steps(&mut h, at);
    assert_eq!(h.state().state.machines_pane.page, Page::Library);
    h
}

fn shop_mch(
    x_max: f64,
    x_feed: f64,
    x_dir: i8,
    z_retract: Option<f64>,
    spindle_max: f64,
    coolants: serde_json::Value,
    dc: Option<&str>,
) -> String {
    let mut ts = serde_json::json!({ "coolants": coolants });
    if let Some(mode) = dc {
        ts["default_coolant"] = serde_json::Value::String(mode.to_owned());
    }
    let mut z_part = serde_json::json!({ "name": "Z", "type": "linear" });
    if let Some(z) = z_retract {
        z_part["safe_retract"] = serde_json::json!(z);
    }
    serde_json::json!({
        "general": { "model": "SHOP 8745", "kind": "mill" },
        "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
            { "name": "X", "type": "linear", "direction": x_dir, "travel": { "min": -x_max, "max": x_max } },
            { "name": "Y", "type": "linear" },
            z_part,
            { "name": "Head", "type": "head",
              "spindle": { "min_speed": 100.0, "max_speed": spindle_max },
              "tool_station": ts }
        ] } },
        "controller": { "synced_configuration": { "parts": {
            "X": { "max_normal_speed": x_feed, "max_rapid_speed": 8000.0 }
        } } }
    })
    .to_string()
}

/// #8745: editing a mounted user machine file on disk shows "differs from file",
/// lists what differs (travel, feeds, direction, Z safe retract, spindle,
/// coolants, default coolant), keeps double-click and Enter select-only, updates
/// from "Update Setup1 from the file", and restores the old machine on Ctrl+Z.
#[test]
fn a_mounted_machine_edited_on_disk_shows_changes_updates_and_undoes() {
    let dir = user_dir("library_disk_edit_8745");
    let path = dir.join("shop.mch");
    std::fs::write(
        &path,
        shop_mch(150.0, 3000.0, 1, None, 10_000.0, serde_json::json!([{ "name": "Flood", "mCode": "M8" }]), None),
    )
    .expect("write initial machine");
    let mut h = library_at_60hz(Vec2::new(1440.0, 900.0), Some(dir.clone()));
    click_machine(&mut h, "SHOP 8745");
    act(&mut h, "Use for Setup1");
    let before = camcraft_app::machine::of(&h.state().state.world);
    assert_eq!(before.0, path.display().to_string());
    assert!(off(&h, "Use for Setup1"), "unchanged mounted file stays disabled");
    h.get_by_label("Cannot assign: it is already this setup's machine");

    std::fs::write(
        &path,
        shop_mch(
            200.0,
            4500.0,
            -1,
            Some(0.0),
            12_000.0,
            serde_json::json!([{ "name": "Flood", "mCode": "M8" }, { "name": "Mist", "mCode": "M7" }]),
            Some("Off"),
        ),
    )
    .expect("edit machine on disk");
    act(&mut h, "Refresh");
    h.run_steps(3);

    h.get_by_label("differs from file");
    h.get_by_label("Mounted copy differs from the file");
    h.get_by_label("Differs from file");
    h.get_by_label("X travel");
    h.get_by_label("X feed");
    h.get_by_label("X direction");
    h.get_by_label("Z safe retract");
    h.get_by_label("Spindle speed");
    h.get_by_role_and_label(Role::Label, "Coolants");
    h.get_by_label("Default coolant");
    h.get_by_label("not stated -> Off");
    assert!(!off(&h, "Update Setup1 from the file"), "update button is enabled");

    // Double-clicking or pressing Enter on a differing row only selects it.
    let label = label_of(&h, "SHOP 8745");
    double_click(&mut h, &label);
    h.run_steps(3);
    assert_eq!(camcraft_app::machine::of(&h.state().state.world), before, "double click must not replace");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(camcraft_app::machine::of(&h.state().state.world), before, "Enter must not replace");

    // The explicit button next to the difference list performs the update.
    act(&mut h, "Update Setup1 from the file");
    h.run_steps(3);
    assert_eq!(
        camcraft_app::machine::of(&h.state().state.world).1.as_ref().and_then(|m| m.default_coolant),
        Some(camcraft_app::operation::CoolantMode::Off),
        "setup updated from disk"
    );
    assert!(off(&h, "Use for Setup1"), "updated machine is now current");
    h.get_by_label("Cannot assign: it is already this setup's machine");
    assert!(h.query_by_label("Differs from file").is_none());

    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run_steps(4);
    assert_eq!(camcraft_app::machine::of(&h.state().state.world), before, "undo restores the old machine");
    h.get_by_label("differs from file");
    assert!(!off(&h, "Update Setup1 from the file"), "undo brings back the update action");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #8745: editing a mounted machine copy in-project (spindle max 1234) shows
/// "differs from file" and the spindle diff; a real 60 Hz double click and
/// Enter only select the row and keep 1234; the explicit button updates to
/// 12000 and Ctrl+Z restores 1234.
#[test]
fn editing_a_mounted_machine_copy_keeps_edits_on_double_click_and_enter() {
    let dir = user_dir("library_edited_copy_8745");
    let path = dir.join("shop.mch");
    std::fs::write(
        &path,
        shop_mch(150.0, 3000.0, 1, None, 12_000.0, serde_json::json!([{ "name": "Flood", "mCode": "M8" }]), None),
    )
    .expect("write initial machine");
    let mut h = library_at_60hz(Vec2::new(1440.0, 900.0), Some(dir.clone()));
    click_machine(&mut h, "SHOP 8745");
    act(&mut h, "Use for Setup1");

    let (mounted_path, mounted_machine) = camcraft_app::machine::of(&h.state().state.world);
    let mut edited = mounted_machine.expect("mounted machine");
    edited.spindle_max = Some(1234.0);
    h.state_mut().state.pending.push_back(CommandKind::EditMachineApply {
        path: mounted_path,
        machine: Box::new(edited),
    });
    h.run_steps(4);

    h.get_by_label("differs from file");
    h.get_by_label("Differs from file");
    h.get_by_label("Spindle speed");
    assert!(!off(&h, "Update Setup1 from the file"), "explicit update button is available");

    let label = label_of(&h, "SHOP 8745");
    double_click(&mut h, &label);
    h.run_steps(3);
    assert_eq!(
        camcraft_app::machine::of(&h.state().state.world).1.as_ref().and_then(|m| m.spindle_max),
        Some(1234.0),
        "double click must keep the edited spindle limit"
    );
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(
        camcraft_app::machine::of(&h.state().state.world).1.as_ref().and_then(|m| m.spindle_max),
        Some(1234.0),
        "Enter must keep the edited spindle limit"
    );

    act(&mut h, "Update Setup1 from the file");
    h.run_steps(3);
    assert_eq!(
        camcraft_app::machine::of(&h.state().state.world).1.as_ref().and_then(|m| m.spindle_max),
        Some(12_000.0),
        "explicit button updates from the file"
    );

    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run_steps(4);
    assert_eq!(
        camcraft_app::machine::of(&h.state().state.world).1.as_ref().and_then(|m| m.spindle_max),
        Some(1234.0),
        "undo restores the edited spindle limit"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
