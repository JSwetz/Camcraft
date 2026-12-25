//! #8750: the Machines window detail card, the machine file editor, and
//! the mounted machine editor show the spindle-power watts warning without
//! blocking, and the editors' convert button divides by 1000.
//! Provenance: our own structural UI tests over egui_kittest.

use super::super::machines_edit::{press, user_dir};
use super::super::machine_wire_edm::editor_harness;
use super::{click_row, harness_with_user_dir, open_machines};
use super::*;

fn router_710_json() -> String {
    serde_json::json!({
      "general": { "model": "Hobby Router 710", "vendor": "Shop", "kind": "mill" },
      "kinematics": { "default": {
        "units": { "length": "mm", "angle": "degrees" },
        "parts": [
          { "id": "base", "name": "table", "type": "table", "parts": [
            { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -80.0, "max": 80.0 }, "parts": [
              { "id": "y", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 }, "parts": [
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }
              ] }
            ] },
            { "id": "head", "name": "head", "type": "head",
              "spindle": { "min_speed": 10000.0, "max_speed": 30000.0, "power": 710 } }
          ] }
        ] } },
      "controller": { "post": "Grbl 1.1" }
    })
    .to_string()
}

#[test]
fn machines_window_and_file_editor_warn_on_watts_and_convert_to_kw() {
    let dir = user_dir("power-watts-8750");
    std::fs::write(dir.join("hobby-router-710.mch"), router_710_json()).expect("write fixture");
    let mut h = harness_with_user_dir(Some(dir));
    h.run_steps(10);
    open_machines(&mut h);
    let label = h
        .state()
        .state
        .machines_pane
        .list
        .as_ref()
        .expect("list")
        .iter()
        .find(|e| e.name == "Hobby Router 710")
        .map(super::row_label)
        .expect("fixture listed");
    click_row(&mut h, &label);
    h.run_steps(5);

    let warn = "710 kW is more than any shipped machine has (22.4 kW). Did you mean 0.71 kW (710 W)?";
    assert!(h.query_by_label("Power (kW)").is_some(), "detail card labels Power (kW)");
    assert!(h.query_by_label("710 kW (710000 W)").is_some(), "detail card shows kW and W");
    assert!(h.query_by_label(warn).is_some(), "detail card shows watts warning");

    // Open in the file editor: warning and convert button appear, and save is not blocked.
    press(&mut h, "Edit machine");
    h.run_steps(5);
    assert!(h.query_by_label("Spindle power (kW)").is_some(), "editor labels Spindle power (kW)");
    assert!(h.query_by_label(warn).is_some(), "file editor shows watts warning");
    assert!(h.query_by_label("Use 0.71 kW").is_some(), "file editor offers convert button");
    press(&mut h, "Use 0.71 kW");
    h.run_steps(5);

    assert!(h.query_by_label(warn).is_none(), "warning clears after conversion");
    let ed = h.state().state.machines_pane.editor.as_ref().expect("editor still open");
    let power = ed.draft.value().pointer("/kinematics/default/parts/0/parts/1/spindle/power").and_then(serde_json::Value::as_f64);
    assert_eq!(power, Some(0.71), "draft power converted to 0.71 kW");
}

#[test]
fn mounted_machine_editor_warns_on_watts_and_converts_to_kw() {
    let m = camcraft_app::machine::parse_mch(&router_710_json()).expect("parse");
    let mut h = editor_harness(m, "router.mch");
    let warn = "710 kW is more than any shipped machine has (22.4 kW). Did you mean 0.71 kW (710 W)?";
    assert!(h.query_by_label(warn).is_some(), "mounted machine editor shows watts warning");
    assert!(h.query_by_label("Use 0.71 kW").is_some(), "mounted machine editor offers convert button");
    h.get_by_label("Use 0.71 kW").click();
    h.run_steps(5);
    assert!(h.query_by_label(warn).is_none(), "warning clears after conversion");
    let power = h.state().machine_editor.as_ref().expect("open").machine.spindle_power;
    assert_eq!(power, Some(0.71));
}
