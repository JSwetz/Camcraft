//! The operation page: the Waterjet Profile's fields (#1883) - the
//! kerf, compensation, direction, open-run side and arc linearization
//! on Geometry, the sheet's heights on Heights, the tabs on Passes, the
//! leads on Lead in / Lead out, the cut feed and the pierce and abrasive
//! dwell on Feeds. Standoff output is unavailable; posting refuses waterjet. Every
//! value edits the page draft; Apply rides the command history
//! (EditOperationParams, undoable).
//!
//! Provenance: our own UI over our own waterjet parameters (general
//! abrasive-waterjet practice, RS-274 / ISO 6983); no vendor text.

use super::fields::*;
use camcraft_app::operation::{JetLead, JetSide, WaterjetOp};

const COMPS: [&str; 2] = ["In computer (offset path)", "In control"];
const DIRS: [&str; 2] = ["Outer CW, holes CCW", "Reversed: outer CCW, holes CW"];
const SIDES: [&str; 3] = ["On the centre line", "Left of travel", "Right of travel"];
const LEADS: [&str; 2] = ["Arc", "Straight"];

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let OpParams::WaterjetProfile(p) = params else {
        return;
    };
    let WaterjetOp {
        clearance_z,
        top_z,
        bottom_z,
        kerf,
        control_comp,
        reversed,
        lead,
        lead_in,
        lead_out,
        open_side,
        tabs,
        feed,
        pierce_time,
        abrasive_delay,
        use_recipe,
        linearize, picks: _,
        finish,
    } = p;
    if tab == SEC_GEO {
        auto_opt(ui, "Kerf width", "Nozzle", kerf, "the nozzle's diameter", 0.8, |ui, v| num(ui, u, v));
        let mut ci = usize::from(*control_comp);
        prop_row(ui, "Compensation", |ui| combo(ui, "waterjet.comp", &mut ci, &COMPS));
        *control_comp = ci == 1;
        let mut di = usize::from(*reversed);
        prop_row(ui, "Direction", |ui| combo(ui, "waterjet.dir", &mut di, &DIRS));
        *reversed = di == 1;
        let mut si = match open_side {
            JetSide::Center => 0,
            JetSide::Left => 1,
            JetSide::Right => 2,
        };
        prop_row(ui, "Open run side", |ui| combo(ui, "waterjet.side", &mut si, &SIDES));
        *open_side = match si {
            1 => JetSide::Left,
            2 => JetSide::Right,
            _ => JetSide::Center,
        };
        let mut chords = linearize.is_some();
        check_row(ui, "Send arcs as lines", &mut chords);
        if chords {
            prop_row(ui, "Line tolerance", |ui| num(ui, u, linearize.get_or_insert(0.01)));
        } else {
            *linearize = None;
        }
        hint(ui, "pick the closed contours and open runs to cut; holes are cut before the outline that frees the part");
    }
    if tab == SEC_HEIGHTS {
        height_editor(ui, "Clearance (jet off)", world, op_ctx.as_deref(), clearance_z, "waterjet.clearance");
        height_editor(ui, "Top of sheet", world, op_ctx.as_deref(), top_z, "waterjet.top");
        height_editor(ui, "Bottom of sheet", world, op_ctx.as_deref(), bottom_z, "waterjet.bottom");
        hint(ui, "one through-cut at the sheet top - no depth steps");
    }
    if tab == SEC_PASSES {
        super::sheet_tabs_page::tab_fields(ui, u, tabs);
        super::sheet_tabs_page::finish_fields(ui, u, finish, *control_comp, "waterjet");
    }
    if tab == SEC_LEADS {
        let mut li = usize::from(*lead == JetLead::Straight);
        prop_row(ui, "Lead shape", |ui| combo(ui, "waterjet.lead", &mut li, &LEADS));
        *lead = if li == 1 { JetLead::Straight } else { JetLead::Arc };
        prop_row(ui, "Lead-in length", |ui| num(ui, u, lead_in));
        prop_row(ui, "Lead-out length", |ui| num(ui, u, lead_out));
        if *lead_in == 0.0 {
            consequence(ui, "zero lead-in can place a pierce at the part edge on the kerf ring");
        } else {
            hint(ui, "the pierce is made in the scrap; a lead with no room is shortened, and a tight hole is pierced at its centre");
        }
    }
    if tab == SEC_FEEDS {
        check_row(ui, "Use the nozzle's recipe", use_recipe);
        prop_row(ui, "Cut feed", |ui| num_feed(ui, u, feed));
        prop_row(ui, "Pierce time", |ui| num_unit(ui, pierce_time, "s"));
        prop_row(ui, "Abrasive delay", |ui| num_unit(ui, abrasive_delay, "s"));
        if *use_recipe {
            hint(ui, "the kerf, the cut feed and both dwells come from the nozzle's recipe for the stock material and the sheet thickness; these numbers apply when the recipe is off");
        } else {
            hint(ui, "state the cut data for the material and the sheet thickness from the nozzle's recipe");
        }
    }
}
