//! Non-blocking spindle-power watts warning and one-click kW conversion
//! button for the machine editors (issue #8750).
//!
//! Provenance: our own layout over the form seam helpers (`layout.rs`) and
//! `camcraft_app::machine::power`.

use std::collections::HashMap;

use egui::{Color32, RichText, Ui};

use camcraft_app::machine::{fields, power};

use super::layout::{button, list_row, list_row_wrapped};

/// Draw a warning row and kW conversion button beneath the `spindle.power`
/// field in the `.mch` file editor when the value looks entered in watts.
pub(crate) fn file_field_row(
    ui: &mut Ui,
    field: &fields::Field,
    buffers: &mut HashMap<String, String>,
    edits: &mut Vec<(String, fields::FieldKind, String)>,
    warn: Color32,
) {
    if field.key != "spindle.power" {
        return;
    }
    let Some(val) = field.value.trim().parse::<f64>().ok() else { return };
    let Some(msg) = power::watts_warning(val) else { return };
    let converted = power::watts_to_kw_text(val);
    list_row(ui, "");
    ui.vertical(|ui| {
        list_row_wrapped(ui, RichText::new(msg).color(warn));
        if button(ui, format!("Use {converted} kW"))
            .on_hover_text("Convert spindle power from watts to kilowatts")
            .clicked()
        {
            buffers.insert(field.pointer.clone(), converted.clone());
            edits.push((field.pointer.clone(), field.kind, converted));
        }
    });
    ui.end_row();
}

/// Draw a warning and kW conversion button beneath the spindle motor power
/// input in the mounted machine editor when the value looks entered in watts.
pub(crate) fn editor_row(ui: &mut Ui, spindle_power: &mut Option<f64>, warn: Color32) {
    let Some(val) = *spindle_power else { return };
    let Some(msg) = power::watts_warning(val) else { return };
    let converted = power::watts_to_kw_text(val);
    ui.horizontal_wrapped(|ui| {
        list_row_wrapped(ui, RichText::new(msg).color(warn));
        if button(ui, format!("Use {converted} kW"))
            .on_hover_text("Convert spindle power from watts to kilowatts")
            .clicked()
        {
            *spindle_power = Some(power::watts_to_kw(val));
        }
    });
}
