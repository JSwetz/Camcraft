//! #8035: the Hurco `.TCM` export states a gauge length only where the
//! holder states one. Read on main c23045ac84, the file wrote the height
//! of a drawn or imported holder body above the shank as
//! `AbsoluteGaugeLength` (38 mm for the drawn profile here, 40 mm for the
//! imported body). Now the element is left out for those tools, a
//! warning names each one, and an import of the file gives the tool no
//! holder. A tool with no holder and a lathe body write what they wrote
//! before; PathPilot rows have no gauge column.
//!
//! Provenance: our own tests over the MCP export and import.

use super::{Client, tmp_dir};
use serde_json::{Value, json};

/// The 10 mm end mill of the probe, its holder the 20 mm cylinder the
/// Hurco import infers, its record's holder 35 mm tall.
fn mill(diameter: f64, flute_len: f64, shank_len: f64) -> Value {
    json!({ "kind": "end_mill", "diameter": diameter, "shank_d": diameter, "flute_len": flute_len, "shank_len": shank_len,
            "holder_d": (2.0 * diameter).max(20.0), "holder_len": 35.0, "corner_r": 0.0, "flutes": 4,
            "rpm": 5800.0, "feed": 3000.0, "material_group": "aluminum" })
}

/// The drawn holder of the issue: a 20 mm cylinder from the shank's top
/// (62 mm above the tip) to 100 mm.
fn drawn() -> Value {
    json!([{ "z": 62.0, "r": 0.0 }, { "z": 62.0, "r": 10.0 }, { "z": 100.0, "r": 10.0 }, { "z": 100.0, "r": 0.0 }])
}

/// The file of a bare end mill: the same bytes as on main c23045ac84.
const BARE_FILE: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Hurco_Document Version=\"1.1\">\r\n  <FileInfo>\r\n    <Language>English</Language>\r\n  </FileInfo>\r\n  <Tools>\r\n    <Tool Id=\"7d7339b7-57b5-465a-aef7-7ee623971c3a\">\r\n      <Name>Bare EM</Name>\r\n      <Number>1</Number>\r\n      <Diameter>10</Diameter>\r\n      <ToolLength>62</ToolLength>\r\n      <ShankDiameter>10</ShankDiameter>\r\n      <FluteLength>22</FluteLength>\r\n      <AbsoluteGaugeLength>35</AbsoluteGaugeLength>\r\n      <ToolType>14</ToolType>\r\n      <NumberOfFlutes>4</NumberOfFlutes>\r\n    </Tool>\r\n  </Tools>\r\n</Hurco_Document>\r\n";

/// The file of a boring bar on a lathe body: the same bytes as on main.
const LATHE_FILE: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Hurco_Document Version=\"1.1\">\r\n  <FileInfo>\r\n    <Language>English</Language>\r\n  </FileInfo>\r\n  <Tools>\r\n    <Tool Id=\"9a762c89-359b-4861-8a4a-c5428d5d94d5\">\r\n      <Name>Bar</Name>\r\n      <Number>1</Number>\r\n      <Diameter>16</Diameter>\r\n      <ToolLength>60</ToolLength>\r\n      <ShankDiameter>16</ShankDiameter>\r\n      <FluteLength>20</FluteLength>\r\n      <AbsoluteGaugeLength>30</AbsoluteGaugeLength>\r\n      <ToolType>13</ToolType>\r\n    </Tool>\r\n  </Tools>\r\n</Hurco_Document>\r\n";

/// A drawn body that ends inside the shank: no holder above it, so the
/// same bytes as on main (the shank reads as the body's 20 mm there).
const SHORT_FILE: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Hurco_Document Version=\"1.1\">\r\n  <FileInfo>\r\n    <Language>English</Language>\r\n  </FileInfo>\r\n  <Tools>\r\n    <Tool Id=\"5d7dd7e2-6068-4180-a96d-a1a1dccb925a\">\r\n      <Name>Short EM</Name>\r\n      <Number>1</Number>\r\n      <Diameter>10</Diameter>\r\n      <ToolLength>62</ToolLength>\r\n      <ShankDiameter>20</ShankDiameter>\r\n      <FluteLength>22</FluteLength>\r\n      <ToolType>14</ToolType>\r\n      <NumberOfFlutes>4</NumberOfFlutes>\r\n    </Tool>\r\n  </Tools>\r\n</Hurco_Document>\r\n";

fn step(name: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(name).display().to_string()
}

fn export(c: &mut Client, path: &std::path::Path) -> (Value, String) {
    let out = c.ok("export_tool_library", json!({ "path": path.display().to_string() }));
    (out, std::fs::read_to_string(path).expect("the file is written"))
}

fn holder_of(path: &std::path::Path) -> (Value, Value) {
    let mut c = Client::new();
    c.ok("import_tool_library", json!({ "path": path.display().to_string() }));
    let job = c.ok("get_job", json!({}));
    let d = &job["tools"][0]["definition"];
    (d["holder_d"].clone(), d["holder_len"].clone())
}

#[test]
fn a_drawn_holder_writes_no_gauge_length_and_names_the_tool() {
    let dir = tmp_dir("gauge-drawn");
    let tcm = dir.join("drawn.TCM");
    let mut c = Client::new();
    c.ok("add_tool", json!({ "name": "Drawn EM", "definition": mill(10.0, 22.0, 40.0), "holder": "none" }));
    c.ok("set_tool_holder", json!({ "tool": "Drawn EM", "points": drawn() }));
    let (out, text) = export(&mut c, &tcm);
    assert!(!text.contains("AbsoluteGaugeLength"), "main wrote the body's 38 mm height: {text}");
    assert!(text.contains("<Diameter>10</Diameter>") && text.contains("<FluteLength>22</FluteLength>"), "{text}");
    assert_eq!(out["warnings"].as_array().map(Vec::len), Some(1), "{out}");
    let w = out["warnings"][0].as_str().expect("a warning");
    assert!(w.contains("'Drawn EM' (T1)") && w.contains("drawn holder profile") && w.contains("no AbsoluteGaugeLength"), "{w}");
    // The round trip does not invent a holder.
    assert_eq!(holder_of(&tcm), (json!(0.0), json!(0.0)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_imported_body_writes_no_gauge_length_and_names_the_tool() {
    let dir = tmp_dir("gauge-mesh");
    let tcm = dir.join("mesh.TCM");
    let mut c = Client::new();
    // The box body stands 35-75 mm above the tip, 28.28 mm across its
    // corners: a 14.14 mm shank ending at its foot gives the import's
    // own holder cylinder, so only the length can be wrong.
    let shank = 14.142_136_623_730_95;
    c.ok("add_tool", json!({ "name": "Box EM", "definition": mill(shank, 10.0, 25.0), "holder": "none" }));
    c.ok("set_tool_body", json!({ "tool": "Box EM", "path": step("tool_csys_box_iso13399.step") }));
    let (out, text) = export(&mut c, &tcm);
    assert!(!text.contains("AbsoluteGaugeLength"), "main wrote the body's 40 mm height: {text}");
    let w = out["warnings"][0].as_str().expect("a warning");
    assert!(w.contains("'Box EM' (T1)") && w.contains("holder body 'tool_csys_box_iso13399.step'"), "{w}");
    assert_eq!(holder_of(&tcm), (json!(0.0), json!(0.0)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bare_tool_writes_its_record_and_no_warning_as_before() {
    let dir = tmp_dir("gauge-bare");
    let tcm = dir.join("bare.TCM");
    let mut c = Client::new();
    c.ok("add_tool", json!({ "name": "Bare EM", "definition": mill(10.0, 22.0, 40.0), "holder": "none" }));
    let (out, text) = export(&mut c, &tcm);
    assert_eq!(text, BARE_FILE);
    assert_eq!(out["warnings"], json!([]));
    assert_eq!(holder_of(&tcm), (json!(20.0), json!(35.0)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_component_stack_and_a_library_holder_stay_refused_by_the_holder_diameter() {
    // Neither can reach the file on main or here: the Hurco import infers
    // a holder of twice the shank, and no built-in holder is that narrow.
    let dir = tmp_dir("gauge-stack");
    let tcm = dir.join("stack.TCM");
    let mut c = Client::new();
    c.ok("add_tool", json!({ "name": "Stack EM", "definition": mill(10.0, 22.0, 40.0), "holder": "none" }));
    c.ok("set_tool_holder", json!({ "tool": "Stack EM", "library": "BT30 ER20" }));
    let (err, msg) = c.call("export_tool_library", json!({ "path": tcm.display().to_string() }));
    assert!(err && msg.as_str().is_some_and(|m| m.contains("Stack EM") && m.contains("holder diameter")), "{msg}");
    c.ok("convert_tools_to_components", json!({ "tools": ["Stack EM"] }));
    let (err, msg) = c.call("export_tool_library", json!({ "path": tcm.display().to_string() }));
    assert!(err && msg.as_str().is_some_and(|m| m.contains("Stack EM") && m.contains("holder diameter")), "{msg}");
    assert!(!tcm.exists(), "a refused export writes no file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pathpilot_states_no_gauge_length_for_any_holder() {
    // The PathPilot table has no gauge column and writes the Z offset as
    // 0; a drawn holder is refused there by the cutter geometry check, as
    // on main, and a bare tool's row carries no holder number.
    let dir = tmp_dir("gauge-pathpilot");
    let csv = dir.join("pp.csv");
    let mut c = Client::new();
    c.ok("add_tool", json!({ "name": "endmill 10", "definition": mill(10.0, 30.0, 45.0), "holder": "none" }));
    let (out, text) = export(&mut c, &csv);
    assert_eq!(out["warnings"], json!([]));
    assert_eq!(text.lines().nth(2), Some("1,endmill 10,0.0000000,10.0000000,0.0000000,0.0000000,0.0"), "{text}");
    c.ok("set_tool_holder", json!({ "tool": "endmill 10", "points": drawn() }));
    let (err, msg) = c.call("export_tool_library", json!({ "path": csv.display().to_string() }));
    assert!(err && msg.as_str().is_some_and(|m| m.contains("endmill 10") && m.contains("cutter geometry")), "{msg}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_lathe_body_writes_the_record_as_before() {
    // A lathe body leaves the tool record as it is for the milling laws,
    // so the boring bar writes its record's holder length, as on main.
    let dir = tmp_dir("gauge-lathe");
    let tcm = dir.join("lathe.TCM");
    let mut c = Client::new();
    let bar = json!({ "kind": "bore", "diameter": 16.0, "shank_d": 16.0, "flute_len": 20.0, "shank_len": 40.0,
                      "holder_d": 32.0, "holder_len": 30.0, "nose_radius": 0.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "width": 0.0, "rpm": 4000.0, "feed": 400.0, "material_group": "aluminum" });
    c.ok("add_tool", json!({ "name": "Bar", "definition": bar, "holder": "none" }));
    let body = c.ok("set_lathe_tool_body", json!({ "tool": "Bar", "path": step("lathe_holder_offset.step"), "radial": [0, 1, 0], "along": [1, 0, 0], "tip": [5, 10, 3] }));
    assert_eq!(body["body"]["frame"], json!("lathe"), "{body}");
    let (out, text) = export(&mut c, &tcm);
    assert_eq!(text, LATHE_FILE);
    assert_eq!(out["warnings"], json!([]));
    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn a_drawn_body_inside_the_shank_is_written_as_on_main() {
    // No holder stands above the shank (the judged holder is 0 by 0), so
    // the import's "no holder" is right and the file is main's, byte for
    // byte. The drawn profile states no gauge length, so it is named.
    let dir = tmp_dir("gauge-short");
    let tcm = dir.join("short.TCM");
    let mut c = Client::new();
    c.ok("add_tool", json!({ "name": "Short EM", "definition": mill(10.0, 22.0, 40.0), "holder": "none" }));
    let inside = json!([{ "z": 30.0, "r": 0.0 }, { "z": 30.0, "r": 10.0 }, { "z": 62.0, "r": 10.0 }, { "z": 62.0, "r": 0.0 }]);
    c.ok("set_tool_holder", json!({ "tool": "Short EM", "points": inside }));
    let (out, text) = export(&mut c, &tcm);
    assert_eq!(text, SHORT_FILE);
    let w = out["warnings"][0].as_str().expect("a warning");
    assert!(w.contains("'Short EM' (T1)") && w.contains("measured or entered at the control"), "{w}");
    assert_eq!(holder_of(&tcm), (json!(0.0), json!(0.0)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_a_hurco_file_names_a_tool_with_no_gauge_length() {
    // A .camtools library keeps the drawn holder whole: nothing to warn of.
    let dir = tmp_dir("gauge-camtools");
    let lib = dir.join("drawn.camtools");
    let mut c = Client::new();
    c.ok("add_tool", json!({ "name": "Drawn EM", "definition": mill(10.0, 22.0, 40.0), "holder": "none" }));
    c.ok("set_tool_holder", json!({ "tool": "Drawn EM", "points": drawn() }));
    let (out, _) = export(&mut c, &lib);
    assert_eq!((&out["format"], &out["warnings"]), (&json!("camtools"), &json!([])), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
