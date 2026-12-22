//! Project file mirror for [`CustomCodeOp`] (#7216).
//!
//! Provenance: our own project file format (`project/mod.rs`).

use super::*;
use crate::operation::CustomCodeOp;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomCodeDto {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub accept_risk: bool,
}

impl CustomCodeDto {
    pub(super) fn from_op(p: &CustomCodeOp) -> Self {
        CustomCodeDto {
            code: p.code.clone(),
            comment: p.comment.clone(),
            accept_risk: p.accept_risk,
        }
    }

    pub(super) fn to_params(&self) -> OpParams {
        OpParams::CustomCode(CustomCodeOp {
            code: self.code.clone(),
            comment: self.comment.clone(),
            accept_risk: self.accept_risk,
        })
    }
}
