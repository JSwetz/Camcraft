//! Rotary Guided's door for a flat end mill or a bull nose (#7523, slice
//! 3), and what the operation states that the seat must refuse by name.
//!
//! The settings are read as the project file writes them, and each key
//! must be known here. A setting this list does not know is refused, so
//! a new one is never dropped without a word for a flat tool: it holds
//! the program until someone says whether the seat proves it. Every
//! optional setting of the kind stays off the file while it is unset,
//! so a new one that is not used changes nothing.
//!
//! Provenance: our own persistence contract (`project::params_to_json`).

use serde_json::Value;

use crate::machining2d::GenError;
use crate::multiaxis::{GuidedShapedOptions, ShapedCutter};
use crate::operation::OpParams;
use crate::tools::{Tool, ToolKind};

const KIND: &str = "Rotary Guided";

/// The settings the seat reads (from the params the kernel takes) or
/// refuses there by name.
const READ: &[&str] = &[
    "tolerance",
    "stepover",
    "clearance_z",
    "retract_z",
    "feed",
    "plunge_feed",
    "climb",
    "lateral_shift",
    "axial_window",
    "lead_deg",
    "lag_deg",
    "max_tilt_deg",
    "pass_lead",
    "stated_axis",
    "stock_to_leave",
    "stepdown",
    "max_passes",
];

/// The keys each setting written as an object holds: a key nested in one
/// is read like a setting of its own (a height's new field would move the
/// passes as surely as a new setting). The pass lead's object is refused
/// whole by the seat, so its keys are not listed.
const NESTED: &[(&str, &[&str])] = &[("clearance_z", &["reference", "offset"]), ("retract_z", &["reference", "offset"])];

/// The generator door of Rotary Guided: None for a ball (the kind as it
/// was), the cutter for a flat end mill, and a refusal by name for
/// anything else.
///
/// A bull nose is seated and proved by the kernel like a flat, but the
/// verifier cannot read it yet on a pass whose pose turns: it reads a cut
/// ACROSS the cutter, and on the bull's corner near its flat a pose swing
/// far inside the verifier's own swing allowance reads ten times deeper
/// across than it is. Guided's passes turn on every twisting guide, so a
/// proved bull program would be called a gouge; it is refused by name
/// until the verifier reads that corner on its slope.
pub(in crate::operation) fn guided_cutter(tool: &Tool, tool_name: &str) -> Result<Option<ShapedCutter>, GenError> {
    match tool.kind {
        ToolKind::BallNose => Ok(None),
        ToolKind::EndMill => ShapedCutter::of(KIND, tool).map(Some),
        ToolKind::BullNose => Err(GenError::Invalid(format!(
            "{KIND} with a bull-nose tool ('{tool_name}'): the verifier cannot read its corner on a turning pass yet - \
             use a flat end mill or a ball-nose tool"
        ))),
        _ => Err(GenError::Invalid(format!("{KIND} needs a ball-nose tool or a flat end mill, '{tool_name}' is a {}", tool.kind))),
    }
}

/// The seat's options for these settings, or the refusal of a setting
/// that nobody has proved for a flat or bull-nose tool.
pub(in crate::operation) fn guided_options(params: &OpParams, avoid: bool) -> Result<GuidedShapedOptions, GenError> {
    let OpParams::RotaryGuided { stock_to_leave, stepdown, max_passes, .. } = params else {
        return Err(GenError::Invalid(format!("{KIND}: the flat-tool door was handed another kind's numbers")));
    };
    let o = GuidedShapedOptions { leave: *stock_to_leave, avoid, stepdown: stepdown.is_some() || max_passes.is_some() };
    stated(&crate::project::params_to_json(params)).map(|()| o)
}

fn stated(written: &Value) -> Result<(), GenError> {
    let refuse = |what: String| GenError::Invalid(format!("{KIND} with a flat or bull-nose tool: {what} - use a ball-nose tool"));
    let keys = written.get("rotary_guided").and_then(Value::as_object).ok_or_else(|| refuse("its settings could not be read".into()))?;
    for (k, v) in keys {
        if !READ.contains(&k.as_str()) {
            return Err(refuse(format!("the setting '{k}' is not proved for it yet")));
        }
        let Some(inner) = v.as_object().filter(|_| k != "pass_lead") else { continue };
        let known = NESTED.iter().find(|(n, _)| n == k).map_or(&[][..], |(_, ks)| *ks);
        if let Some(n) = inner.keys().find(|n| !known.contains(&n.as_str())) {
            return Err(refuse(format!("the setting '{k}.{n}' is not proved for it yet")));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tool_law_guided_tests.rs"]
mod tests;
