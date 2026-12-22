//! Custom Code operation seed and generation (#7216).
//!
//! Provenance: original domain logic for issue #7216.

use crate::cl::Toolpath;
use crate::machining2d::GenError;
use crate::post::custom_code;
use crate::verify::Warning;

use std::hash::{DefaultHasher, Hasher};

use super::kinds::Carried;
use super::types::{CustomCodeOp, GenStamp, OpParams};

/// Note attached to every generated Custom Code operation: CamCraft cannot
/// verify or simulate arbitrary user text.
pub const NOT_CHECKED_NOTE: &str = "not checked: custom code cannot be verified or simulated";

/// Stamp for a Custom Code operation (depends only on its own fields and generator version).
#[must_use]
pub(super) fn stamp(cc: &CustomCodeOp, version: u64) -> GenStamp {
    let mut h = DefaultHasher::new();
    h.write_u64(version);
    h.write_u8(52);
    h.write(cc.code.as_bytes());
    h.write_u8(0);
    h.write(cc.comment.as_bytes());
    h.write_u8(u8::from(cc.accept_risk));
    GenStamp(h.finish())
}

/// Default draft for a new Custom Code operation.
pub(super) fn seed_custom_code(_c: &Carried) -> OpParams {
    OpParams::CustomCode(CustomCodeOp::default())
}

/// Validate and "generate" a Custom Code operation: refuses tracked-state words
/// unless `accept_risk` is set, and produces an empty toolpath marked
/// explicitly as not checked (never passed).
pub fn generate_custom_code(op: &CustomCodeOp, op_name: &str) -> Result<(Toolpath, Vec<Warning>), GenError> {
    if let Some(why) = op.refusal() {
        return Err(GenError::Invalid(why));
    }
    let check = custom_code::validate(&op.code, op.accept_risk, op_name).map_err(GenError::Invalid)?;
    let mut path = Toolpath::default();
    path.notes.push(NOT_CHECKED_NOTE.to_owned());
    if !check.tracked_words.is_empty() {
        path.notes.push(format!(
            "risk accepted: custom code contains tracked-state word(s) {}",
            check.tracked_words.join(", ")
        ));
    }
    Ok((path, Vec::new()))
}
