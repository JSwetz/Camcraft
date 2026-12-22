//! Operation page fields for the Custom Code operation (#7216): multi-line
//! G-code/M-code text, optional comment, and explicit risk-acceptance toggle.
//!
//! Provenance: original UI panel for issue #7216.

use super::fields::*;
use camcraft_app::operation::CustomCodeOp;
use camcraft_app::post::custom_code;

pub(super) fn fields(ui: &mut Ui, _world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let OpParams::CustomCode(p) = params else {
        return;
    };
    if cx.tab != SEC_GEO {
        return;
    }
    let CustomCodeOp { code, comment, accept_risk } = p;

    ui.label("G-code / M-code lines (written verbatim at this place in the program):");
    ui.add(
        egui::TextEdit::multiline(code)
            .code_editor()
            .desired_rows(6)
            .desired_width(f32::INFINITY)
            .hint_text("M301\n(optional comment)"),
    );

    prop_row(ui, "Comment (optional)", |ui| {
        ui.add(
            egui::TextEdit::singleline(comment)
                .desired_width(f32::INFINITY)
                .hint_text("Operator comment written before lines"),
        );
    });

    ui.checkbox(
        accept_risk,
        "I accept the risk (allow motion/modal words that change tracked machine state)",
    );

    ui.label("Not checked by verify or stock simulation. No tool, spindle, or coolant change is emitted.");

    match custom_code::validate(code, *accept_risk, "Custom Code") {
        Err(why) => consequence(ui, &why),
        Ok(check) if !check.tracked_words.is_empty() => consequence(
            ui,
            &format!(
                "Risk accepted for tracked-state word(s): {} (not checked by verify or stock simulation)",
                check.tracked_words.join(", ")
            ),
        ),
        Ok(_) => {}
    }
}
