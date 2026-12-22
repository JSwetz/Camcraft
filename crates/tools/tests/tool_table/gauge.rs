//! #8035: a row whose holder states no gauge length (a drawn profile, an
//! imported body, a component stack) writes no `AbsoluteGaugeLength`,
//! and the Hurco import of that file gives the tool no holder: it never
//! reads back a length that nobody stated. The holder diameter refusal
//! is the same as for a row with a length.
//!
//! Provenance: our own tests over the Hurco writer and reader.

use camcraft_geometry::geometry::units::Unit;
use camcraft_tools::tool_table::{
    RowGauge, ToolTableExportRow, ToolTableFormat, export_controller_table, parse_controller_table,
};
use camcraft_tools::tools::Tool;

const GAUGE_LINE: &str = "      <AbsoluteGaugeLength>38</AbsoluteGaugeLength>\r\n";

/// A 10 mm end mill whose holder is the cylinder the Hurco import infers
/// (20 mm), 38 mm tall: the height of a drawn holder body.
fn held() -> Tool {
    let xml = "<Hurco_Document><Tools><Tool><Name>EM</Name><Number>4</Number><Diameter>10</Diameter>\
<ShankDiameter>10</ShankDiameter><FluteLength>22</FluteLength><ToolLength>62</ToolLength>\
<AbsoluteGaugeLength>38</AbsoluteGaugeLength><ToolType>14</ToolType></Tool></Tools></Hurco_Document>";
    let tool = parse_controller_table(ToolTableFormat::Hurco, xml, Unit::Millimeters).expect("a sane end mill").remove(0).tool;
    assert_eq!((tool.holder_d, tool.holder_len), (20.0, 38.0));
    tool
}

fn export(tool: &Tool, gauge: RowGauge, unit: Unit) -> Result<String, String> {
    export_controller_table(ToolTableFormat::Hurco, &[ToolTableExportRow { number: 4, name: "Drawn EM", tool, gauge }], unit)
}

#[test]
fn an_unknown_gauge_writes_no_element_and_the_import_gives_no_holder() {
    let tool = held();
    let stored = export(&tool, RowGauge::Stored, Unit::Millimeters).expect("the record's length");
    assert!(stored.contains(GAUGE_LINE), "{stored}");
    let unknown = export(&tool, RowGauge::Unknown, Unit::Millimeters).expect("no length");
    // The same file, byte for byte, without the one element.
    assert_eq!(unknown, stored.replace(GAUGE_LINE, ""));
    for unit in [Unit::Millimeters, Unit::Inches] {
        let text = export(&tool, RowGauge::Unknown, unit).expect("no length");
        assert!(!text.contains("AbsoluteGaugeLength"), "{unit:?}: {text}");
        let back = parse_controller_table(ToolTableFormat::Hurco, &text, unit).expect("re-parse").remove(0).tool;
        assert_eq!((back.holder_d, back.holder_len), (0.0, 0.0), "{unit:?}: no holder is invented");
        assert!((back.diameter - 10.0).abs() < 1e-4 && (back.flute_len - 22.0).abs() < 1e-4, "{unit:?}: the cutter is kept");
    }
}

#[test]
fn a_known_gauge_is_written_as_before() {
    let text = export(&held(), RowGauge::Known(60.0), Unit::Millimeters).expect("a library gauge length");
    assert!(text.contains("<AbsoluteGaugeLength>60</AbsoluteGaugeLength>"), "{text}");
}

#[test]
fn an_unknown_gauge_keeps_the_holder_diameter_refusal() {
    // A 40 mm wide holder was refused before #8035; it still is.
    let wide = Tool { holder_d: 40.0, ..held() };
    for gauge in [RowGauge::Stored, RowGauge::Unknown] {
        let err = export(&wide, gauge, Unit::Millimeters).expect_err("a holder the file cannot carry");
        assert!(err.contains("Drawn EM") && err.contains("40 mm holder diameter"), "{gauge:?}: {err}");
    }
}
