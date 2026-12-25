//! #8750: spindle power entered in watts (e.g. `710` for 0.71 kW) is
//! accepted without refusal, warns in the Machines catalogue, in the
//! machine limit check, and at post, and triggers no warning on any
//! shipped machine.
//!
//! Fixture law (clean-room): crafted router `.mch` and minimal box stock.
//! Provenance: our own tests, specced from issue #8750.

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, LoadMachine, SelectPost, SetStock,
};
use camcraft_app::machine::{self, fields, library::{self, MachineEntry, MachineSource}, power, validate};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::{self, PostWarningKind};
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

fn router_mch(power_kw: f64) -> String {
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
              "spindle": { "min_speed": 10000.0, "max_speed": 30000.0, "power": power_kw } }
          ] }
        ] } },
      "controller": { "post": "Grbl 1.1" }
    })
    .to_string()
}

/// Over every shipped `.mch` file: no watts warning fires, the highest
/// shipped power matches `MAX_SHIPPED_POWER_KW`, and stated power rows
/// show both kW and W.
#[test]
fn no_shipped_machine_triggers_spindle_power_watts_warning() {
    let list = library::builtins();
    assert!(!list.is_empty());
    let mut max_kw: f64 = 0.0;
    let mut saw_power_row = false;
    for entry in &list {
        assert!(
            entry.warnings.is_empty(),
            "{} must not trigger a spindle-power warning: {:?}",
            entry.name,
            entry.warnings
        );
        let text = library::text_of(&entry.source).expect("shipped text");
        let parsed = machine::parse_mch(&text).expect("shipped parses");
        assert_eq!(
            power::warning_for_machine(&parsed),
            None,
            "{} parsed machine must not warn",
            entry.name
        );
        if let Some(kw) = parsed.spindle_power {
            max_kw = max_kw.max(kw);
            let spindle = entry.groups.iter().find(|g| g.title == "Spindle").expect("Spindle group");
            let (_, shown) = spindle.rows.iter().find(|(l, _)| l == "Power (kW)").expect("Power (kW) row");
            assert!(shown.contains(" kW (") && shown.ends_with(" W)"), "{}: unexpected power fact {shown}", entry.name);
            saw_power_row = true;
        }
    }
    assert!(saw_power_row, "at least one shipped machine states spindle power");
    assert!(
        (max_kw - power::MAX_SHIPPED_POWER_KW).abs() < 1e-9,
        "MAX_SHIPPED_POWER_KW ({}) must match max shipped power ({max_kw})",
        power::MAX_SHIPPED_POWER_KW
    );
}

/// A `.mch` with `"power": 710` loads without refusal, keeps `"power"` as
/// the JSON key, formats facts with kW and W, and carries the warning.
#[test]
fn spindle_power_710_loads_cleanly_and_warns_without_refusal() {
    let text = router_mch(710.0);
    assert!(validate::validate_text(&text).is_empty(), "710 must warn, not refuse");
    let parsed = machine::parse_mch(&text).expect("710 loads as today");
    assert_eq!(parsed.spindle_power, Some(710.0));

    let entry = MachineEntry::from_text("Hobby Router 710", MachineSource::File("router.mch".into()), &text);
    assert!(entry.is_valid(), "710 stays valid/assignable");
    assert_eq!(
        entry.warnings,
        ["710 kW is more than any shipped machine has (22.4 kW). Did you mean 0.71 kW (710 W)?"]
    );
    let spindle = entry.groups.iter().find(|g| g.title == "Spindle").expect("Spindle group");
    let power_row = spindle.rows.iter().find(|(l, _)| l == "Power (kW)").expect("Power (kW) row");
    assert_eq!(power_row.1, "710 kW (710000 W)");

    let raw: serde_json::Value = serde_json::from_str(&text).expect("json");
    let grid = fields::groups(&raw);
    let f = grid
        .iter()
        .flat_map(|g| &g.fields)
        .find(|f| f.key == "spindle.power")
        .expect("spindle.power field");
    assert_eq!(f.label, "Spindle power (kW)");
    assert!(!text.contains("power_kw"), "JSON key stays `power`");

    // 0.71 kW formats as "0.71 kW (710 W)" and emits no warning.
    let ok_entry = MachineEntry::from_text("Hobby Router 0.71", MachineSource::File("router-ok.mch".into()), &router_mch(0.71));
    assert!(ok_entry.warnings.is_empty());
    let ok_spindle = ok_entry.groups.iter().find(|g| g.title == "Spindle").expect("Spindle group");
    let ok_row = ok_spindle.rows.iter().find(|(l, _)| l == "Power (kW)").expect("Power (kW) row");
    assert_eq!(ok_row.1, "0.71 kW (710 W)");
}

/// At post and in `check_document`, a 710 kW spindle does not block posting
/// and emits the same non-blocking warning/note.
#[test]
fn spindle_power_710_warns_at_post_and_check_without_blocking() {
    let world = new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 60.0, dy: 20.0, dz: 20.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("catalog tool");
    history.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let m = machine::parse_mch(&router_mch(710.0)).expect("parse");
    history.execute(&world, LoadMachine::new(&world, "router.mch".into(), Some(m.clone())).expect("mount"));
    history.execute(&world, SelectPost::new(&world, PostRef::Named("Grbl 1.1".into())).expect("post"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    history.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face).expect("op"));
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen"));

    let want = "710 kW is more than any shipped machine has (22.4 kW). Did you mean 0.71 kW (710 W)?";
    let check = machine::check_document(&world, &m).expect("check");
    assert!(check.is_ok(), "710 must not fail check_document: {:?}", check.problems);
    assert!(check.notes.iter().any(|n| n == want), "expected note, got {:?}", check.notes);

    let path = std::env::temp_dir().join(format!("camcraft-8750-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let posted = posting::post_setup(&world, &path).expect("710 posts without refusal");
    assert!(path.exists(), "NC file is written");
    let _ = std::fs::remove_file(&path);
    assert!(posted.warning_kinds.contains(&PostWarningKind::SpindlePower), "{:?}", posted.warning_kinds);
    assert!(posted.warnings.iter().any(|w| w == want), "{:?}", posted.warnings);

    // Converting to 0.71 kW clears both the check note and the post warning.
    let fixed = machine::parse_mch(&router_mch(0.71)).expect("parse 0.71");
    history.execute(&world, LoadMachine::new(&world, "router.mch".into(), Some(fixed.clone())).expect("mount"));
    let check_ok = machine::check_document(&world, &fixed).expect("check");
    assert!(check_ok.notes.is_empty(), "{:?}", check_ok.notes);
    let posted_ok = posting::post_setup(&world, &path).expect("0.71 posts");
    let _ = std::fs::remove_file(&path);
    assert!(!posted_ok.warning_kinds.contains(&PostWarningKind::SpindlePower), "{:?}", posted_ok.warning_kinds);
}
