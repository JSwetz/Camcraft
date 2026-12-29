//! #9770, in the `machine_library` suite directory (#3187): a machine file
//! that the validator refuses is refused when it is loaded by its path too,
//! with the file and the field in the message.
//! Provenance: our own tests, from the validator's list of rules.

use camcraft_app::commands::{CommandError, CreateSetup, History, LoadMachine, SetSetupMachine};
use camcraft_app::machine::validate::validate_text;
use serde_json::{json, Value};

use super::{at, mill, COOLANTS, SPINDLE, X_TRAVEL};

const STATION: &str = "/kinematics/default/parts/0/parts/1/tool_station";
const X_AXIS: &str = "/kinematics/default/parts/0/parts/0/parts/0/parts/0";
const SPEEDS: &str = "/controller/synced_configuration/parts";

/// The good mill with one key of the object at `ptr` set to `x`.
fn with(ptr: &str, key: &str, x: Value) -> String {
    mill(|v| at(v, ptr)[key] = x)
}

/// One bad file for each rule: the key that the refusal names, and the text.
fn refused_files() -> Vec<(&'static str, String)> {
    vec![
        ("file", "{ not json".to_owned()),
        ("file", "[]".to_owned()),
        // The limits that the reader drops with no word (#9770).
        ("spindle max_speed", with(SPINDLE, "max_speed", json!("4500"))),
        ("spindle min_speed", with(SPINDLE, "min_speed", json!("100"))),
        ("spindle power", with(SPINDLE, "power", json!("3 kW"))),
        ("spindle range 1", with(SPINDLE, "ranges", json!([{ "min_speed": 10.0, "max_speed": "500" }]))),
        ("X feed (max_normal_speed)", mill(|v| at(v, SPEEDS)["X"]["max_normal_speed"] = json!("2000"))),
        ("Z rapid (max_rapid_speed)", mill(|v| at(v, SPEEDS)["Z"]["max_rapid_speed"] = json!("3000"))),
        ("tooling.number_of_tools", with("/tooling", "number_of_tools", json!("8"))),
        ("coolant Flood", mill(|v| *at(v, COOLANTS) = json!([{ "name": "Flood", "mCode": true }]))),
        ("coolants", mill(|v| *at(v, COOLANTS) = json!("Flood"))),
        ("live_tool", with(STATION, "live_tool", json!({ "c_axis_on": "M19" }))),
        ("X resolution", with(X_AXIS, "resolution", json!("0.01"))),
        ("general.model", with("/general", "model", json!(770))),
        // Limits that the reader refuses itself.
        ("X travel", mill(|v| *at(v, X_TRAVEL) = json!({ "min": "-150", "max": 150.0 }))),
        ("X travel", mill(|v| *at(v, X_TRAVEL) = json!({ "min": 10.0, "max": 5.0 }))),
        ("X stroke", with(X_AXIS, "stroke", json!("300"))),
        ("spindle.rigid_tapping", with(SPINDLE, "rigid_tapping", json!("yes"))),
        ("spindle", with(SPINDLE, "min_speed", json!(9000.0))),
        // The rules on what a machine must state.
        ("general.kind", with("/general", "kind", json!("drill press"))),
        ("units.length", with("/kinematics/default/units", "length", json!("cm"))),
        ("controller.path_tolerance", with("/controller", "path_tolerance", json!("0.01"))),
        ("controller.post", with("/controller", "post", json!("Fanuc 0i"))),
        ("kinematics.default.parts", mill(|v| v["kinematics"] = json!({}))),
        ("Y", with(X_AXIS, "name", json!("Y"))),
    ]
}

#[test]
fn a_file_that_the_validator_refuses_is_refused_by_its_path() {
    let dir = tempfile::tempdir().expect("temp dir");
    let world = camcraft_app::world::new_world();
    History::default().execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup"));
    let mut wrong = Vec::new();
    for (i, (key, text)) in refused_files().into_iter().enumerate() {
        let file = format!("bad-{i}.mch");
        let path = dir.path().join(&file);
        std::fs::write(&path, &text).expect("write");
        let refusals = validate_text(&text);
        assert!(refusals.iter().any(|r| r.key == key), "{key}: {refusals:?}");
        let first = refusals[0].to_string();
        for (door, made) in [
            ("document", LoadMachine::from_file(&world, &path).map(|_| ())),
            ("setup", SetSetupMachine::from_file(&world, "Setup1", &path).map(|_| ())),
        ] {
            match made {
                Err(CommandError::Invalid(why)) if why.contains(&file) && why.contains(&first) => {}
                other => wrong.push(format!("{door}, {key}: {other:?}")),
            }
        }
    }
    assert!(wrong.is_empty(), "each refusal names the file and the field:\n{}", wrong.join("\n"));
}

#[test]
fn a_good_file_loads_by_its_path() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("good.mch");
    std::fs::write(&path, mill(|_| {})).expect("write");
    let world = camcraft_app::world::new_world();
    History::default().execute(&world, LoadMachine::from_file(&world, &path).expect("mounts"));
    let (at, m) = camcraft_app::machine::of(&world);
    assert_eq!(at, path.display().to_string());
    assert_eq!(m.and_then(|m| m.spindle_max), Some(8000.0));
}
