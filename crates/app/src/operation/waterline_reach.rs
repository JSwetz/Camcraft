//! The widest Waterline stepover of a tool (#8136), for the kinds that lay
//! rings by the stepover: 3D Pocket, Rotary Offset and Multi-Axis Rough.
//!
//! A point in the middle of the last ring can stand a whole stepover from
//! it. A tool with a flat at its tip (`Tool::face_width`) cuts that point to
//! the floor up to half the flat. A ball has no flat: at `s` from its centre
//! line it leaves `r - sqrt(r^2 - s^2)`, so its stepover is held to the one
//! that leaves a ridge of [`BALL_RIDGE`] of its diameter. Rotary Offset and
//! Multi-Axis Rough take a ball only, so a ball cannot be refused outright.
//! Provenance: plane geometry of a disc and a sphere; our own limit.

use super::{GenError, OpParams};
use crate::machining2d::PocketStrategy;
use crate::tools::Tool;

/// The highest ridge a ball may leave between rings, as a part of its
/// diameter. A tenth gives a stepover of 0.3 diameters.
const BALL_RIDGE: f64 = 0.1;

/// Under this width (mm) a tip has no flat to clear a floor with.
const NO_FLAT: f64 = 1e-3;

/// The widest stepover at which the rings of `tool` leave no post, mm.
fn limit(tool: &Tool) -> f64 {
    let flat = tool.face_width();
    if flat >= NO_FLAT {
        return flat * 0.5;
    }
    let (r, ridge) = (tool.diameter * 0.5, tool.diameter * BALL_RIDGE);
    (r * r - (r - ridge) * (r - ridge)).max(0.0).sqrt()
}

/// The stepover of `params` where it is over the limit of `tool`.
pub(super) fn too_wide(tool: &Tool, params: &OpParams) -> Option<f64> {
    let (OpParams::Pocket3D { strategy, stepover, .. }
    | OpParams::RotaryOffset { strategy, stepover, .. }
    | OpParams::MultiAxisRough { strategy, stepover, .. }) = params
    else {
        return None;
    };
    (*strategy == PocketStrategy::Waterline && *stepover > limit(tool) + 1e-9).then_some(*stepover)
}

/// Refuses by name a Waterline stepover that leaves posts between the rings.
pub(super) fn check(tool: &Tool, params: &OpParams) -> Result<(), GenError> {
    let Some(step) = too_wide(tool, params) else { return Ok(()) };
    // Rounded down, so the value in the text is always accepted.
    let most = (limit(tool) * 1e3 + 1e-6).floor() * 1e-3;
    let (d, flat) = (tool.diameter, tool.face_width());
    let why = if flat < NO_FLAT {
        format!("the {d:.3} mm tool has no flat at its tip, and a wider step leaves ridges over {:.3} mm", d * BALL_RIDGE)
    } else if flat < d - 1e-9 {
        format!("half the {flat:.3} mm flat at the tip of the {d:.3} mm tool")
    } else {
        "half the tool diameter".to_owned()
    };
    Err(GenError::Invalid(format!(
        "stepover {step:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for the Waterline strategy: {why})"
    )))
}
