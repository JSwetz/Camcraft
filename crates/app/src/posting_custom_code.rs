//! Post gate clause and stream emission for Custom Code operations (#7216).
//!
//! Provenance: Prime Directive safety rules for issue #7216.

use flecs_ecs::prelude::World;

use crate::model;
use crate::operation::{CustomCodeOp, OpParams};
use crate::post::cnc::Record;
use crate::post::custom_code::{self, CustomCodeRec};
use crate::posting::GateWarning;

/// Verification-gate outcome for active Custom Code operations.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CustomCodeClause {
    /// Blocking problems (disallowed characters or tracked-state words without `accept_risk`).
    pub problems: Vec<String>,
    /// Non-blocking per-operation "not checked" (and accepted-risk) warnings.
    pub warnings: Vec<GateWarning>,
    /// Visible not-judged note for `GateReport.not_judged` and `Posted.not_judged`.
    pub not_judged: Option<String>,
    /// Named risk-acceptance warnings for `Posted.warnings` when `accept_risk` is set.
    pub risk_warnings: Vec<String>,
}

/// Evaluate every active Custom Code operation in the document.
#[must_use]
pub fn custom_code_clause(world: &World) -> CustomCodeClause {
    let mut out = CustomCodeClause::default();
    let mut not_checked_ops: Vec<String> = Vec::new();

    for (key, entity) in crate::active_program::membership(world).active {
        let Some(op) = model::operation_of(world, &entity) else {
            continue;
        };
        let OpParams::CustomCode(cc) = &op.params else {
            continue;
        };
        let label = model::operation_label(world, &key, &entity);
        if let Some(why) = cc.refusal() {
            out.problems.push(why);
            continue;
        }
        match custom_code::validate(&cc.code, cc.accept_risk, &label) {
            Err(why) => out.problems.push(why),
            Ok(check) => {
                if !check.tracked_words.is_empty() {
                    let words = check.tracked_words.join(", ");
                    let msg = format!(
                        "not checked: custom code '{label}' cannot be verified or simulated (risk accepted for tracked-state word(s): {words})"
                    );
                    out.warnings.push(GateWarning {
                        op: key.clone(),
                        kind: "not_checked",
                        message: msg,
                    });
                    out.risk_warnings.push(format!(
                        "Custom code '{label}': risk accepted for tracked-state word(s) {words} (not checked by verify or stock simulation)"
                    ));
                    not_checked_ops.push(format!("'{label}' (risk accepted: {words})"));
                } else {
                    out.warnings.push(GateWarning {
                        op: key.clone(),
                        kind: "not_checked",
                        message: format!(
                            "not checked: custom code '{label}' cannot be verified or simulated"
                        ),
                    });
                    not_checked_ops.push(format!("'{label}'"));
                }
            }
        }
    }

    if !not_checked_ops.is_empty() {
        out.not_judged = Some(format!(
            "not checked: custom code operation(s) {} cannot be verified or simulated",
            not_checked_ops.join(", ")
        ));
    }
    out
}

/// True when the active program contains at least one Custom Code operation.
#[must_use]
pub fn has_active_custom_code(world: &World) -> bool {
    crate::active_program::membership(world).active.iter().any(|(_, e)| {
        model::operation_of(world, e).is_some_and(|op| matches!(op.params, OpParams::CustomCode(_)))
    })
}

/// Emit a Custom Code operation as a single `Record::CustomCode` with no tool,
/// spindle, coolant, or section records.
#[must_use]
pub fn dump_custom_code(op_name: &str, cc: &CustomCodeOp) -> Vec<Record> {
    vec![Record::CustomCode(CustomCodeRec {
        op_name: op_name.to_owned(),
        code: cc.code.clone(),
        comment: cc.comment.clone(),
        accept_risk: cc.accept_risk,
    })]
}
