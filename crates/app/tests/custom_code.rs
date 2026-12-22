//! #7216: Custom Code operation — PathPilot byte-identity, tracked-state safety
//! refusal and risk acceptance, "not checked" verify/sim reporting, undo/redo,
//! project save/load, setup sheet, and MCP add/edit.
//!
//! Gate map: covers camcraft_post::post::custom_code, camcraft_app::operation::custom_code_op,
//! camcraft_app::posting_custom_code, camcraft_app::posting, camcraft_app::setup_sheet,
//! camcraft_app::mcp::edit.

use std::collections::BTreeMap;

use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ReorderOperation,
    SelectPost, SetStock,
};
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::operation::{CustomCodeOp, Height, OpParams, OpType, SrcRef};
use camcraft_app::post::options::OptionValue;
use camcraft_app::posting::{self, PostWarningKind};
use camcraft_app::project;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::setup_sheet;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{json, Value};

const TOOL: &str = "EM-0400-2FL";

fn new_pathpilot_world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();

    let shape = StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));

    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog tool").1;
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));

    h.execute(
        &world,
        SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"),
    );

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
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen face"));

    (world, h)
}

fn mcp_call(server: &mut Server, name: &str, args: Value) -> Result<Value, String> {
    let req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": name, "arguments": args }
    });
    let resp = server.handle(&req).ok_or_else(|| "no response".to_owned())?;
    let result = resp.get("result").ok_or_else(|| format!("rpc error: {resp}"))?;
    let text = result["content"][0]["text"].as_str().unwrap_or("");
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(text.to_owned());
    }
    serde_json::from_str(text).map_err(|e| format!("bad json '{text}': {e}"))
}

#[test]
fn pathpilot_m301_first_and_m303_m302_last_are_byte_identical_outside_custom_lines() {
    let (world, mut h) = new_pathpilot_world();

    let baseline = posting::post_setup_unwritten(&world).expect("baseline post");
    assert!(!baseline.not_judged.as_deref().unwrap_or("").contains("custom code"));

    let cam_start = OpParams::CustomCode(CustomCodeOp {
        code: "M301".into(),
        comment: String::new(),
        accept_risk: false,
    });
    let cam_end = OpParams::CustomCode(CustomCodeOp {
        code: "M303\nM302".into(),
        comment: String::new(),
        accept_risk: false,
    });

    h.execute(&world, CreateOperation::new(&world, "CamStart", "", SrcRef::Stock, cam_start).expect("cam start"));
    h.execute(&world, ReorderOperation::new(&world, "CamStart", "Face1", false).expect("move start first"));
    h.execute(&world, GenerateOperation::new(&world, "CamStart").expect("gen cam start"));

    h.execute(&world, CreateOperation::new(&world, "CamEnd", "", SrcRef::Stock, cam_end).expect("cam end"));
    h.execute(&world, GenerateOperation::new(&world, "CamEnd").expect("gen cam end"));

    let posted = posting::post_setup_unwritten(&world).expect("post with custom code");
    let lines: Vec<&str> = posted.program.lines().collect();

    let m301 = lines.iter().position(|l| *l == "M301").expect("M301 emitted");
    let t1_m6 = lines.iter().position(|l| *l == "T1 M6").expect("T1 M6 emitted");
    let m303 = lines.iter().position(|l| *l == "M303").expect("M303 emitted");
    let m302 = lines.iter().position(|l| *l == "M302").expect("M302 emitted");
    let m30 = lines.iter().position(|l| *l == "M30").expect("M30 emitted");

    assert!(m301 < t1_m6, "M301 must precede first tool change:\n{}", posted.program);
    assert!(
        t1_m6 < m303 && m303 + 1 == m302 && m302 < m30,
        "M303/M302 must follow cutting op and precede M30:\n{}",
        posted.program
    );

    // Strip ONLY the 3 custom lines and verify exact byte-identity with baseline!
    let stripped: String = lines
        .into_iter()
        .filter(|l| !matches!(*l, "M301" | "M303" | "M302"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(stripped, baseline.program, "surrounding PathPilot program must be byte-identical");

    // Verify post result reports "not checked" and no risk-accepted warning for safe M-codes.
    let nj = posted.not_judged.as_deref().unwrap_or("");
    assert!(nj.contains("not checked"), "post result must report not checked: {nj:?}");
    assert!(!posted.warning_kinds.contains(&PostWarningKind::CustomCodeRiskAccepted));

    // Verify sequence numbers are applied when the post writes them.
    let mut opts = BTreeMap::new();
    opts.insert("showSequenceNumbers".to_owned(), OptionValue::Str("every-block".to_owned()));
    let tmp = std::env::temp_dir().join("camcraft_test_custom_code_seq.nc");
    let numbered = posting::post_setup_with_script_options(&world, &tmp, Some(&opts)).expect("numbered post");
    let _ = std::fs::remove_file(&tmp);
    assert!(
        numbered.program.lines().any(|l| l.starts_with('N') && l.ends_with(" M301")),
        "M301 should carry sequence number:\n{}",
        numbered.program
    );
}

#[test]
fn tracked_state_words_refused_by_default_and_named_when_risk_accepted() {
    let (world, mut h) = new_pathpilot_world();

    let risky = OpParams::CustomCode(CustomCodeOp {
        code: "G0X10\nM03S1000\nG54.1 P2".into(),
        comment: "risky move".into(),
        accept_risk: false,
    });
    h.execute(&world, CreateOperation::new(&world, "Risky", "", SrcRef::Stock, risky).expect("create risky"));

    // Generation MUST refuse by default.
    let msg = match GenerateOperation::new(&world, "Risky") {
        Ok(_) => panic!("risky custom code must refuse generation"),
        Err(e) => e.to_string(),
    };
    assert!(msg.contains("G0") || msg.contains("X10"), "diagnostic must name forbidden word: {msg}");

    // Verification gate MUST also report blocking problem.
    let report = posting::verification_report(&world);
    assert!(
        report.problems.iter().any(|p| p.contains("Risky") && p.contains("tracked-state")),
        "verification report must block risky custom code: {:?}",
        report.problems
    );

    // Enabling accept_risk allows generation and posting, with a named warning + not checked!
    let accepted = OpParams::CustomCode(CustomCodeOp {
        code: "G0X10\nM03S1000\nG54.1 P2".into(),
        comment: "risky move".into(),
        accept_risk: true,
    });
    h.execute(&world, EditOperationParams::new(&world, "Risky", accepted).expect("edit accept_risk"));
    h.execute(&world, GenerateOperation::new(&world, "Risky").expect("gen accepted"));

    let posted = posting::post_setup_unwritten(&world).expect("post with accept_risk");
    assert!(posted.program.contains("(risky move)\nG0X10\nM03S1000\nG54.1 P2\n"), "program:\n{}", posted.program);
    assert!(
        posted.warning_kinds.contains(&PostWarningKind::CustomCodeRiskAccepted),
        "post result must flag CustomCodeRiskAccepted: {:?}",
        posted.warning_kinds
    );
    assert!(
        posted.warnings.iter().any(|w| w.contains("Risky") && w.contains("risk accepted")),
        "post warnings must name accepted risk: {:?}",
        posted.warnings
    );
    assert!(
        posted.not_judged.as_deref().unwrap_or("").contains("not checked"),
        "post result must still report not checked: {:?}",
        posted.not_judged
    );
}

#[test]
fn undo_redo_project_roundtrip_setup_sheet_and_mcp_work() {
    let (world, mut h) = new_pathpilot_world();
    let op = OpParams::CustomCode(CustomCodeOp {
        code: "M301 ; start camera (G0 X10 in comment)".into(),
        comment: "Start video".into(),
        accept_risk: false,
    });
    h.execute(&world, CreateOperation::new(&world, "Cam", "", SrcRef::Stock, op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Cam").expect("gen"));

    // Setup sheet shows Custom Code row + not checked note, and simulate_verdict says not checked.
    let sheet = setup_sheet::render(&world, None).expect("setup sheet");
    assert!(sheet.contains("Cam") && sheet.contains("Custom Code"), "setup sheet:\n{sheet}");
    assert!(sheet.contains("not checked by verify/sim"), "setup sheet note:\n{sheet}");
    let verdict = setup_sheet::simulate_verdict(&world);
    assert!(verdict.contains("custom code not checked"), "simulate_verdict: {verdict}");

    // Project save / load round-trip preserves code, comment, accept_risk.
    let proj_path = std::env::temp_dir().join("camcraft_test_custom_code.camcraft");
    project::save(&world, &proj_path).expect("save project");
    let loaded = new_world();
    project::load(&loaded, &proj_path).expect("load project");
    let _ = std::fs::remove_file(&proj_path);
    let loaded_e = model::find_by_name(&loaded, "Cam").expect("loaded Cam");
    let loaded_op = model::operation_of(&loaded, &loaded_e).expect("loaded op");
    assert_eq!(
        loaded_op.params,
        OpParams::CustomCode(CustomCodeOp {
            code: "M301 ; start camera (G0 X10 in comment)".into(),
            comment: "Start video".into(),
            accept_risk: false,
        })
    );

    // Undo / redo removes and restores the operation cleanly.
    h.undo(&world); // undo generate
    h.undo(&world); // undo create
    assert!(model::find_by_name(&world, "Cam").is_none());
    h.redo(&world);
    assert!(model::find_by_name(&world, "Cam").is_some());

    // MCP add_operation / edit_operation / verify.
    let mut server = Server::new();
    let added = mcp_call(
        &mut server,
        "add_operation",
        json!({
            "kind": "Custom Code",
            "name": "McpCam",
            "params": { "code": "M301", "comment": "MCP camera", "accept_risk": false }
        }),
    )
    .expect("mcp add_operation");
    assert_eq!(added["operation"], json!("McpCam"));
    assert_eq!(added["kind"], json!(OpType::CustomCode.to_string()));

    // Naming a tool for Custom Code is refused.
    let bad_tool = mcp_call(
        &mut server,
        "add_operation",
        json!({ "kind": "Custom Code", "name": "BadTool", "tool": TOOL }),
    );
    assert!(bad_tool.is_err(), "Custom Code with a tool must be refused");

    let edited = mcp_call(
        &mut server,
        "edit_operation",
        json!({ "name": "McpCam", "params": { "code": "M301\nM303", "accept_risk": true } }),
    )
    .expect("mcp edit_operation");
    assert_eq!(edited["params"]["custom_code"]["accept_risk"], json!(true));
    assert_eq!(edited["params"]["custom_code"]["code"], json!("M301\nM303"));

    mcp_call(&mut server, "generate", json!({ "name": "McpCam" })).expect("mcp generate");

    let verified = mcp_call(&mut server, "verify", json!({})).expect("mcp verify");
    let op_row = verified["operations"]
        .as_array()
        .and_then(|a| a.iter().find(|o| o["key"] == json!("McpCam")))
        .expect("McpCam in verify");
    assert_eq!(op_row["status"], json!("not_checked"), "verify must never mark custom code as passed: {op_row}");
    assert!(
        verified["gate"]["not_judged"].as_str().unwrap_or("").contains("not checked"),
        "verify gate must report not checked: {}",
        verified["gate"]
    );
}

#[test]
fn custom_code_between_two_operations_keeps_post_tracked_state_unchanged() {
    let (world, mut h) = new_pathpilot_world();
    let face2 = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.0),
        top_z: None,
        stepdown: None,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, face2).expect("face2"));
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("gen face2"));

    let baseline = posting::post_setup_unwritten(&world).expect("baseline 2-op post");

    let mid = OpParams::CustomCode(CustomCodeOp {
        code: "M303".into(),
        comment: String::new(),
        accept_risk: false,
    });
    h.execute(&world, CreateOperation::new(&world, "MidSnap", "", SrcRef::Stock, mid).expect("mid"));
    h.execute(&world, ReorderOperation::new(&world, "MidSnap", "Face1", true).expect("after face1"));
    h.execute(&world, GenerateOperation::new(&world, "MidSnap").expect("gen mid"));

    let with_mid = posting::post_setup_unwritten(&world).expect("post with mid custom code");
    let lines: Vec<&str> = with_mid.program.lines().collect();
    let f1 = lines.iter().position(|l| l.contains("OPERATION: Face1")).expect("Face1");
    let m303 = lines.iter().position(|l| *l == "M303").expect("M303");
    let f2 = lines.iter().position(|l| l.contains("OPERATION: Face2")).expect("Face2");
    assert!(f1 < m303 && m303 < f2, "M303 must sit between Face1 and Face2:\n{}", with_mid.program);

    let stripped: String = lines
        .into_iter()
        .filter(|l| *l != "M303")
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(stripped, baseline.program, "post tracked state (tool/WCS/units/spindle/coolant) must stay byte-identical");
}

#[test]
fn one_torch_plasma_machine_admits_custom_code_without_torch_count_refusal() {
    use camcraft_app::machine::{check_document, parse_mch};
    use camcraft_app::operation::seed_params;

    let mut m = parse_mch(posting::builtin_machine_text("Tormach 1300PL").expect("1300PL")).expect("mch");
    m.tool_count = Some(1);
    let (world, mut h) = new_pathpilot_world();
    let cc = OpParams::CustomCode(CustomCodeOp { code: "M301".into(), comment: String::new(), accept_risk: false });
    h.execute(&world, CreateOperation::new(&world, "Cam1", "", SrcRef::Stock, cc).expect("cc"));
    h.execute(&world, GenerateOperation::new(&world, "Cam1").expect("gen cc"));
    let _ = seed_params(OpType::PlasmaProfile.ordinal());

    let check = check_document(&world, &m).expect("plasma machine check");
    assert!(
        !check.problems.iter().any(|p| p.contains("carries 1 torch")),
        "toolless CustomCode must not count as a second torch: {:?}",
        check.problems
    );
}
