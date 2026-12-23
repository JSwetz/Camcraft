//! Rotary Flow's two ways to lean the tool (#7342): the tool lead and
//! side tilt angles (stored as `lead_deg`, `lag_deg`; #8075), or the lateral shift (#6037). Both pose the tool off the
//! radial (a lead in the plane the part turns in, a side tilt out of it), so
//! the page takes a lean or a shift, never both: a stated lean disables the shift row, a stated
//! shift disables the lean rows, and each disabled row says why in one
//! line. A project that states both (an old file, MCP) keeps both rows
//! open so either can be cleared, and generate refuses it by name
//! (`camcraft_app::operation::rotary_flow_lean`). Its own module:
//! `multiaxis_page.rs` is at the 400-line law.
//!
//! Provenance: our own UI over the operation parameter model
//! (the reporter's decision on #7342); no vendor material or text.

use super::fields::*;

/// Which of the two lean controls the page holds off, from the values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LeanLock {
    /// A lead or lag is stated: the lateral shift row is off.
    pub shift_off: bool,
    /// A shift is stated: the lead and lag rows are off.
    pub lean_off: bool,
    /// Both are stated (an old project): both rows stay open, and
    /// generate refuses until one is cleared.
    pub both: bool,
}

/// The lock the page draws for `lead`, `lag` (degrees) and `shift` (mm).
#[must_use]
pub(crate) fn lean_lock(lead: f64, lag: f64, shift: f64) -> LeanLock {
    let lean = lead != 0.0 || lag != 0.0;
    let shifted = shift != 0.0;
    LeanLock { shift_off: lean && !shifted, lean_off: shifted && !lean, both: lean && shifted }
}

/// The reason under the shift row while a lean holds it off.
pub(crate) const SHIFT_OFF: &str = "off while a tool lead or side tilt angle is set: lean or shift, pick one (set the lead and the side tilt to 0 to shift)";
/// The reason under the lead and side tilt rows while a shift holds them off.
pub(crate) const LEAN_OFF: &str = "off while a lateral shift is set: lean or shift, pick one (set the shift to 0 to lean)";
/// The line under the rows of a project that states both.
pub(crate) const BOTH: &str = "lead/side tilt and shift both set: generate refuses this - set one of them to 0";

/// The lateral shift row and its reason line.
pub(super) fn shift_row(ui: &mut Ui, u: Unit, shift: &mut f64, lead: f64, lag: f64) {
    let lock = lean_lock(lead, lag, *shift);
    ui.add_enabled_ui(!lock.shift_off, |ui| prop_row(ui, "Lateral shift", |ui| num(ui, u, shift)));
    hint(ui, "the ball stands this far beside the axis along axis x radial (+ is the front, machine -Y, on an A axis about +X); the contact lands on the side of the ball. Needs a stated axis; the heights stay the radial component. It leans the tool about the rotary, as a lead does: the lead holds the angle, the shift the offset");
    if lock.shift_off {
        consequence(ui, SHIFT_OFF);
    }
}

/// The tool lead and side tilt rows, their reason line, and the max tilt.
pub(super) fn lean_rows(ui: &mut Ui, lead: &mut f64, lag: &mut f64, max_tilt: &mut f64, shift: f64) {
    let lock = lean_lock(*lead, *lag, shift);
    ui.add_enabled_ui(!lock.lean_off, |ui| {
        prop_row(ui, super::kind_editors::pose_rows::LEAD, |ui| num_unit(ui, lead, "°"));
        hint(ui, "a tool angle, not the lead-in/out arc: lean with the feed, off the radial from the axis - tips the shank away from the wall ahead of the cut. On a one-rotary (4-axis) table the lead turns the tool about the rotary only, to the side the pass turns; a pass that runs along the axis, or turns both ways, is refused. On a mill-turn's spindle C the C stamp holds the tool on its radial station: generate refuses a lead there. A negative lead leans the tool back, trailing the cut");
        prop_row(ui, super::kind_editors::pose_rows::SIDE_TILT, |ui| num_unit(ui, lag, "°"));
        hint(ui, &format!("a tool angle: lean across the feed, off the radial - clears the wall the tool has just cut. {} It tilts toward the rotary axis, so a one-rotary machine (a 4-axis table, or a mill-turn's C) cannot reach it: generate refuses it by name there", super::kind_editors::pose_rows::SIDE_TILT_SIGN));
    });
    if lock.lean_off {
        consequence(ui, LEAN_OFF);
    }
    if lock.both {
        consequence(ui, BOTH);
    }
    prop_row(ui, "Max tilt", |ui| num_unit(ui, max_tilt, "°"));
    hint(ui, "the cone the spindle may open from the radial; where the stance demands more, the lean folds onto the cone's edge");
}

/// Rotary Flow's link style row (#5084, #5584), moved verbatim out of
/// `multiaxis_page.rs` (the 400-line law).
pub(super) fn link_style_row(ui: &mut Ui, link_style: &mut camcraft_app::multiaxis::RotaryLinkStyle) {
    let mut link_idx = match link_style {
        camcraft_app::multiaxis::RotaryLinkStyle::Lift => 0,
        camcraft_app::multiaxis::RotaryLinkStyle::Spiral => 1,
        camcraft_app::multiaxis::RotaryLinkStyle::SpiralLap => 2,
    };
    let before_link = link_idx;
    prop_row(ui, "Link style", |ui| {
        combo(ui, "rf_linkstyle", &mut link_idx, &["Lift", "Spiral", "Spiral lap"])
    });
    if link_idx != before_link {
        *link_style = match link_idx {
            1 => camcraft_app::multiaxis::RotaryLinkStyle::Spiral,
            2 => camcraft_app::multiaxis::RotaryLinkStyle::SpiralLap,
            _ => camcraft_app::multiaxis::RotaryLinkStyle::Lift,
        };
    }
    hint(ui, "Lift: every pass retracts onto the link cylinder and steps over, as always. Spiral: the tool stays in the cut - on a full band (both edges closed loops within the stepover) one continuous spiral advances one stepover per revolution, entering on the first edge and leaving on the second; on an open pair one ramp on the band surface advances one stepover per lap, and where the surface cannot certify the crossing, the Lift hop stands. Spiral lap: the lap+link ramp kept selectable, even on a full band. Refused on a machine whose C travel is limited (no link to unwind the C at)");
}
