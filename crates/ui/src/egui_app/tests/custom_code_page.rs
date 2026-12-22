//! #7216: UI property panel pinning test for the Custom Code operation.
//! Provenance: our own page law and fixture; no vendor material.

use super::*;
use super::super::dialog_tests::page;
use camcraft_app::commands::CreateOperation;
use camcraft_app::operation::{CustomCodeOp, OpParams, OpType, SrcRef};

#[test]
fn custom_code_page_shows_editor_not_checked_note_and_live_risk_diagnostic() {
    let mut st = State::new();
    let params = OpParams::CustomCode(CustomCodeOp {
        code: "G0 X10".into(),
        comment: "test".into(),
        accept_risk: false,
    });
    let cmd = CreateOperation::new(&st.world, "Cam1", "", SrcRef::Stock, params).expect("create");
    st.history.execute(&st.world, cmd);
    st.pending.push_back(CommandKind::Select(Some("Cam1".into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation("Cam1".into());
    st.sync_ops_ui();
    st.op_tab = super::super::op_tabs::SEC_GEO;

    let mut harness = page(st);
    harness.run();

    assert!(
        harness.query_by_label_contains("G-code / M-code lines").is_some(),
        "Custom Code page must show the multi-line G-code editor label"
    );
    assert!(
        harness.query_by_label_contains("allow motion/modal words").is_some(),
        "Custom Code page must show the explicit risk-acceptance checkbox"
    );
    assert!(
        harness.query_by_label_contains("Not checked by verify or stock simulation").is_some(),
        "Custom Code page must show the not-checked notice"
    );
    assert!(
        harness.query_by_label_contains("tracked-state word").is_some(),
        "Custom Code page must show live refusal diagnostic for G0 X10 when accept_risk is false"
    );
    assert_eq!(harness.state().op_ui.params.kind(), OpType::CustomCode);
}
