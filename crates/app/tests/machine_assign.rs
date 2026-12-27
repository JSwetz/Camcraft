//! Assigning a catalogue machine to the setup (issue #384): the Machines
//! pane's "Use for this setup" lands as `LoadMachine::from_catalogue` -
//! it mounts, undoes back to the previous machine and redoes; a machine
//! with validation refusals is refused at the command's front door by
//! name, and the pane's reason (`assign_block`) says the same.
//!
//! Fixture law (clean-room): the crafted files are our own values in the
//! `.mch` layout of `assets/machines/AGENTS.md`.
//! Provenance: our own tests, specced from the issue.
//!
//! A setup with its own machine (#343) takes the catalogue machine as
//! ITS machine through `SetSetupMachine::from_catalogue`, the document's
//! untouched.
//!
//! Gate map (M4.4): covers app::commands::load_machine, app::commands::setup_mount, app::machine, post::machine::library, app::machine, post::machine::validate.

use camcraft_app::commands::{CommandError, CreateSetup, History, LoadMachine, SetSetupMachine};
use camcraft_app::machine::library::{self, MachineSource};
use camcraft_app::machine::{self, Kind};
use camcraft_app::posting;
use camcraft_app::world::new_world;
use camcraft_app::{setup, setup_mount};

/// A 3-axis mill whose X travel is `min .. max`.
fn mill(min: f64, max: f64) -> String {
    serde_json::json!({
      "general": { "model": "ASSIGN MILL", "kind": "mill" },
      "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
        { "name": "X", "type": "linear", "travel": { "min": min, "max": max } },
        { "name": "Y", "type": "linear" }, { "name": "Z", "type": "linear" }
      ] } }
    })
    .to_string()
}

fn temp_file(tag: &str, text: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft_machine_assign_{tag}_{}.mch", std::process::id()));
    std::fs::write(&p, text).expect("write the fixture file");
    p
}

#[test]
fn assigning_a_catalogue_machine_does_undoes_and_redoes() {
    let world = new_world();
    let mut history = History::default();
    // Start from the library lathe, so undo has a machine to restore.
    history.execute(&world, LoadMachine::builtin(&world, "Lathe").expect("library lathe"));
    let before = machine::of(&world);
    assert_eq!(before.0, posting::builtin_path("Lathe"));

    let file = temp_file("good", &mill(-150.0, 150.0));
    let source = MachineSource::File(file.clone());
    let entry = library::MachineEntry::from_file(&file);
    assert!(entry.is_valid(), "{:?}", entry.refusals);
    assert_eq!(entry.assign_block(&world), None, "a valid, unmounted machine can be assigned");
    history.execute(&world, LoadMachine::from_catalogue(&world, &source).expect("assigns"));
    let (path, m) = machine::of(&world);
    assert_eq!(path, file.display().to_string());
    assert_eq!(m.as_ref().map(|m| m.model.as_str()), Some("ASSIGN MILL"));
    assert_eq!(machine::kind_of(&world), Kind::Mill);
    assert_eq!(
        entry.assign_block(&world).as_deref(),
        Some("it is already this setup's machine"),
        "the mounted machine names why it can't be assigned again"
    );
    assert!(
        LoadMachine::from_catalogue(&world, &source).is_err(),
        "assigning the mounted machine again is a no-op, refused"
    );

    assert!(history.undo(&world));
    assert_eq!(machine::of(&world), before, "undo restores the previous machine exactly");
    assert!(history.redo(&world));
    assert_eq!(machine::of(&world).0, file.display().to_string(), "redo assigns it again");

    // A built-in entry assigns by its library path, like the Setup pane's picker.
    let mill_name = posting::MACHINES
        .iter()
        .map(|(n, _)| *n)
        .find(|n| *n != "Lathe")
        .expect("the library has more than the lathe");
    history.execute(
        &world,
        LoadMachine::from_catalogue(&world, &MachineSource::Builtin(mill_name)).expect("assigns"),
    );
    assert_eq!(machine::of(&world).0, posting::builtin_path(mill_name));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_refused_machine_cannot_be_assigned_and_says_why() {
    let world = new_world();
    let before = machine::of(&world);
    let file = temp_file("bad", &mill(10.0, 5.0));
    let entry = library::MachineEntry::from_file(&file);
    let why = entry.assign_block(&world).expect("a refused file is blocked");
    assert!(why.contains("X travel: min 10 must be below max 5"), "{why}");
    match LoadMachine::from_catalogue(&world, &MachineSource::File(file.clone())) {
        Err(CommandError::Invalid(msg)) => {
            assert!(msg.contains("X travel: min 10 must be below max 5"), "{msg}");
        }
        other => panic!("expected a refusal by name, got {other:?}"),
    }
    assert_eq!(machine::of(&world), before, "nothing mounted");
    // A file gone from disk refuses too; a stale library name refuses.
    let _ = std::fs::remove_file(&file);
    assert!(LoadMachine::from_catalogue(&world, &MachineSource::File(file)).is_err());
    assert!(LoadMachine::from_catalogue(&world, &MachineSource::Builtin("No Such Mill")).is_err());
}

#[test]
fn a_setup_with_its_own_machine_takes_the_catalogue_machine() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let s = setup::active(&world).expect("the new setup is active");
    history.execute(&world, SetSetupMachine::builtin(&world, &s, "Lathe").expect("own machine"));
    let doc_before = machine::document_of(&world);
    let own_before = machine::of(&world);
    assert_eq!(own_before.0, posting::builtin_path("Lathe"));
    let file = temp_file("own", &mill(-150.0, 150.0));
    let entry = library::MachineEntry::from_file(&file);
    assert_eq!(entry.assign_block(&world), None);
    let source = MachineSource::File(file.clone());
    history.execute(&world, SetSetupMachine::from_catalogue(&world, &s, &source).expect("assigns"));
    assert_eq!(machine::of(&world).0, file.display().to_string(), "the setup's machine is the pick");
    assert!(setup_mount::own_machine(&world, Some(&s)).is_some(), "still its own");
    assert_eq!(machine::document_of(&world), doc_before, "the document's machine is untouched");
    assert_eq!(entry.assign_block(&world).as_deref(), Some("it is already this setup's machine"));
    assert!(history.undo(&world));
    assert_eq!(machine::of(&world), own_before, "undo restores the setup's previous machine");
    assert_eq!(machine::document_of(&world), doc_before);
    // The refused file is refused at this door too.
    let bad = temp_file("own_bad", &mill(10.0, 5.0));
    let refused = SetSetupMachine::from_catalogue(&world, &s, &MachineSource::File(bad.clone()));
    assert!(refused.is_err_and(|e| e.to_string().contains("X travel: min 10 must be below max 5")));
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&bad);
}

fn rich_mill(
    x_max: f64,
    x_feed: f64,
    spindle_max: f64,
    coolants: serde_json::Value,
    default_coolant: Option<&str>,
) -> String {
    let mut ts = serde_json::json!({ "coolants": coolants });
    if let Some(dc) = default_coolant {
        ts["default_coolant"] = serde_json::Value::String(dc.to_owned());
    }
    serde_json::json!({
      "general": { "model": "SHOP MILL", "kind": "mill" },
      "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
        { "name": "X", "type": "linear", "travel": { "min": -x_max, "max": x_max } },
        { "name": "Y", "type": "linear" },
        { "name": "Z", "type": "linear" },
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

/// #8745: editing a mounted machine file on disk allows updating the setup,
/// reports what changes, and undoes back to the previous copy; an unchanged
/// file stays a refused no-op.
#[test]
fn editing_a_mounted_machine_file_allows_update_reports_diff_and_undoes() {
    let world = new_world();
    let mut history = History::default();
    let v1 = rich_mill(150.0, 3000.0, 10_000.0, serde_json::json!([{ "name": "Flood", "mCode": "M8" }]), None);
    let file = temp_file("disk_edit", &v1);
    let source = MachineSource::File(file.clone());

    history.execute(&world, LoadMachine::from_catalogue(&world, &source).expect("initial mount"));
    let mounted_v1 = machine::of(&world);
    let used_v1 = setup_mount::MachineUse::read(&world);
    assert!(used_v1.holds(&world));

    let same_entry = library::MachineEntry::from_file(&file);
    assert!(!same_entry.changed_on_disk(&world));
    assert!(same_entry.disk_diff(&world).is_empty());
    assert_eq!(same_entry.assign_block(&world).as_deref(), Some("it is already this setup's machine"));
    assert!(LoadMachine::from_catalogue(&world, &source).is_err(), "unchanged file stays a no-op");

    let v2 = rich_mill(
        200.0,
        4500.0,
        12_000.0,
        serde_json::json!([{ "name": "Flood", "mCode": "M8" }, { "name": "Mist", "mCode": "M7" }]),
        Some("Off"),
    );
    std::fs::write(&file, &v2).expect("overwrite machine file on disk");

    let edited = library::MachineEntry::from_file(&file);
    assert!(edited.is_valid(), "{:?}", edited.refusals);
    assert!(edited.changed_on_disk(&world), "file differs from the mounted copy");
    assert_eq!(edited.assign_block(&world), None, "changed file can be assigned again");
    let diff = edited.disk_diff(&world);
    let joined: Vec<String> = diff.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    assert!(joined.iter().any(|s| s.contains("X travel") && s.contains("150") && s.contains("200")), "{joined:?}");
    assert!(joined.iter().any(|s| s.contains("X feed") && s.contains("3000") && s.contains("4500")), "{joined:?}");
    assert!(joined.iter().any(|s| s.contains("Spindle speed") && s.contains("10000") && s.contains("12000")), "{joined:?}");
    assert!(joined.iter().any(|s| s.contains("Coolants") && s.contains("Mist (M7)")), "{joined:?}");
    assert!(joined.iter().any(|s| s.contains("Default coolant") && s.contains("not stated -> Off")), "{joined:?}");

    history.execute(&world, LoadMachine::from_catalogue(&world, &source).expect("update from disk"));
    assert!(!used_v1.holds(&world), "same-path content update invalidates MachineUse");
    let used_v2 = setup_mount::MachineUse::read(&world);
    assert!(used_v2.holds(&world));
    assert!(!edited.changed_on_disk(&world), "mounted copy now matches disk");
    assert_eq!(edited.assign_block(&world).as_deref(), Some("it is already this setup's machine"));
    assert_eq!(machine::of(&world).1.as_ref().and_then(|m| m.default_coolant), Some(camcraft_app::operation::CoolantMode::Off));

    assert!(history.undo(&world));
    assert!(!used_v2.holds(&world), "undo invalidates MachineUse");
    assert_eq!(machine::of(&world), mounted_v1, "undo restores the previous machine");
    assert!(edited.changed_on_disk(&world), "after undo the disk file differs again");
    assert_eq!(edited.assign_block(&world), None);

    assert!(history.redo(&world));
    assert_eq!(machine::of(&world).1.as_ref().and_then(|m| m.default_coolant), Some(camcraft_app::operation::CoolantMode::Off));
    let _ = std::fs::remove_file(&file);
}

/// #8745: a setup with its own machine also updates from a changed file and undoes cleanly.
#[test]
fn editing_a_setups_own_machine_file_allows_update_and_undoes() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let s = setup::active(&world).expect("active setup");
    let v1 = rich_mill(150.0, 3000.0, 10_000.0, serde_json::json!([{ "name": "Flood", "mCode": "M8" }]), None);
    let file = temp_file("own_disk_edit", &v1);
    let source = MachineSource::File(file.clone());
    history.execute(&world, SetSetupMachine::from_catalogue(&world, &s, &source).expect("mount own"));
    let before = machine::of(&world);
    let used_v1 = setup_mount::MachineUse::read(&world);
    assert!(used_v1.holds(&world));

    let v2 = rich_mill(150.0, 3000.0, 10_000.0, serde_json::json!([{ "name": "Flood", "mCode": "M8" }]), Some("Off"));
    std::fs::write(&file, &v2).expect("edit on disk");
    let edited = library::MachineEntry::from_file(&file);
    assert!(edited.changed_on_disk(&world));
    assert_eq!(edited.assign_block(&world), None);

    history.execute(&world, SetSetupMachine::from_catalogue(&world, &s, &source).expect("update own"));
    assert!(!used_v1.holds(&world), "own-machine update invalidates MachineUse");
    assert_eq!(machine::of(&world).1.as_ref().and_then(|m| m.default_coolant), Some(camcraft_app::operation::CoolantMode::Off));

    assert!(history.undo(&world));
    assert_eq!(machine::of(&world), before);
    let _ = std::fs::remove_file(&file);
}

/// #8745: an in-project edit to the mounted copy (e.g. spindle max 1234) is
/// NOT marked "changed on disk", refuses re-assigning from the file, and stays
/// protected across project save/load; undo restores the unedited mount.
#[test]
fn an_in_project_edited_machine_copy_is_kept_and_survives_save_reload() {
    let world = new_world();
    let mut history = History::default();
    let text = rich_mill(150.0, 3000.0, 12_000.0, serde_json::json!([{ "name": "Flood", "mCode": "M8" }]), None);
    let file = temp_file("in_project_edit", &text);
    let source = MachineSource::File(file.clone());
    history.execute(&world, LoadMachine::from_catalogue(&world, &source).expect("mount"));

    let mut copy = machine::of(&world).1.expect("mounted");
    copy.spindle_max = Some(1234.0);
    history.execute(&world, LoadMachine::edited(&world, file.display().to_string(), copy).expect("edit copy"));

    let entry = library::MachineEntry::from_file(&file);
    assert!(!entry.changed_on_disk(&world), "edited copy must not read as changed on disk");
    assert!(entry.disk_diff(&world).is_empty());
    assert_eq!(entry.assign_block(&world).as_deref(), Some("it is already this setup's machine"));
    assert!(LoadMachine::from_catalogue(&world, &source).is_err(), "re-assigning keeps the edited copy");
    assert_eq!(machine::of(&world).1.as_ref().and_then(|m| m.spindle_max), Some(1234.0));

    let proj = std::env::temp_dir().join(format!("camcraft_machine_assign_edit_{}.camproj", std::process::id()));
    camcraft_app::project::save(&world, &proj).expect("save project");
    let reloaded = new_world();
    camcraft_app::project::load(&reloaded, &proj).expect("reload project");
    assert!(!entry.changed_on_disk(&reloaded), "edited copy stays protected after reopen");
    assert_eq!(entry.assign_block(&reloaded).as_deref(), Some("it is already this setup's machine"));
    assert!(LoadMachine::from_catalogue(&reloaded, &source).is_err());
    assert_eq!(machine::of(&reloaded).1.as_ref().and_then(|m| m.spindle_max), Some(1234.0));
    let _ = std::fs::remove_file(&proj);

    assert!(history.undo(&world));
    assert!(!machine::def_of(&world).edited, "undo restores the unedited mount");
    assert_eq!(machine::of(&world).1.as_ref().and_then(|m| m.spindle_max), Some(12_000.0));
    let _ = std::fs::remove_file(&file);
}

/// #8745: diff lists Z safe retract alongside default_coolant, axis direction
/// alongside X feed, and fallback "other settings" rows alongside named rows.
#[test]
fn diff_reports_safe_retract_direction_and_other_settings_alongside_named_changes() {
    let base = machine::parse_mch(&rich_mill(
        150.0,
        3000.0,
        12_000.0,
        serde_json::json!([{ "name": "Flood", "mCode": "M8" }]),
        None,
    ))
    .expect("base machine");

    // 1. default_coolant + Z safe_retract change together.
    let mut with_retract = base.clone();
    with_retract.default_coolant = Some(camcraft_app::operation::CoolantMode::Off);
    with_retract.safe_retract_z = Some(0.0);
    let rows: Vec<String> = machine::diff::describe(&base, &with_retract).iter().map(|(k, v)| format!("{k}: {v}")).collect();
    assert!(rows.iter().any(|s| s == "Default coolant: not stated -> Off"), "{rows:?}");
    assert!(rows.iter().any(|s| s == "Z safe retract: not stated -> 0 mm"), "{rows:?}");
    assert!(!rows.iter().any(|s| s.contains("Other settings")), "all changes were named: {rows:?}");

    // 2. X feed + X direction change together.
    let mut with_dir = base.clone();
    with_dir.axes[0].feed = Some(4500.0);
    with_dir.axes[0].direction = machine::AxisDirection::Inverted;
    let rows: Vec<String> = machine::diff::describe(&base, &with_dir).iter().map(|(k, v)| format!("{k}: {v}")).collect();
    assert!(rows.iter().any(|s| s.contains("X feed") && s.contains("3000") && s.contains("4500")), "{rows:?}");
    assert!(rows.iter().any(|s| s == "X direction: standard (+1) -> inverted (-1)"), "{rows:?}");
    assert!(!rows.iter().any(|s| s.contains("other settings") || s.contains("Other settings")), "{rows:?}");

    // 3. Fallback catches unnamed axis & machine fields even alongside named rows.
    let mut with_unnamed = base.clone();
    with_unnamed.axes[0].feed = Some(4500.0);
    with_unnamed.axes[0].resolution = Some(0.001);
    with_unnamed.default_coolant = Some(camcraft_app::operation::CoolantMode::Off);
    with_unnamed.path_tolerance = Some(0.02);
    let rows: Vec<String> = machine::diff::describe(&base, &with_unnamed).iter().map(|(k, v)| format!("{k}: {v}")).collect();
    assert!(rows.iter().any(|s| s.contains("X feed")), "{rows:?}");
    assert!(rows.iter().any(|s| s == "X other settings: updated"), "{rows:?}");
    assert!(rows.iter().any(|s| s == "Default coolant: not stated -> Off"), "{rows:?}");
    assert!(rows.iter().any(|s| s == "Other settings: updated"), "{rows:?}");
}

/// #8745: a mounted file edited to an invalid state (min > max) is not marked
/// "changed on disk" and stays blocked by its validation refusal.
#[test]
fn an_invalid_edited_machine_file_is_not_marked_changed_on_disk() {
    let world = new_world();
    let mut history = History::default();
    let file = temp_file("invalid_edit", &mill(-150.0, 150.0));
    let source = MachineSource::File(file.clone());
    history.execute(&world, LoadMachine::from_catalogue(&world, &source).expect("mount"));

    std::fs::write(&file, mill(10.0, 5.0)).expect("write invalid travel");
    let invalid = library::MachineEntry::from_file(&file);
    assert!(!invalid.is_valid());
    assert!(!invalid.changed_on_disk(&world), "invalid file must not report changed on disk");
    assert!(invalid.disk_diff(&world).is_empty());
    assert!(invalid.assign_block(&world).is_some_and(|w| w.contains("fails validation")));
    let _ = std::fs::remove_file(&file);
}
