//! #225: the Feeds tab shows the op tool's spindle speed in an editable
//! row with an rpm / surface speed switch. Provenance: our own page law.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use super::*;

#[test]
fn the_feeds_tab_offers_the_spindle_speed_and_its_unit_switch() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool and cutting data").click();
    harness.run();
    assert!(harness.query_by_label("Spindle speed").is_some(), "the row stands on the Feeds tab");
    assert!(!harness.state().state.spindle_as_vc);
    // By AccessKit, not by place: the row can sit under the fold (#4484).
    harness.get_by_label("rpm").click_accesskit();
    harness.run();
    assert!(harness.state().state.spindle_as_vc, "the switch shows surface speed");
    assert!(harness.query_by_label("surface").is_some(), "the switch now reads 'surface'");
}

#[test]
fn the_feeds_tab_shows_surface_speed_and_chip_load_for_operation() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool and cutting data").click();
    harness.run();
    assert!(harness.query_by_label("Surface speed (Vc)").is_some(), "Vc row is shown");
    assert!(
        harness.query_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)").is_some(),
        "fz spin button is shown"
    );
    assert!(
        harness.query_by_role_and_label(Role::SpinButton, "Plunge fz").is_some(),
        "plunge fz spin button is shown"
    );
    // When flutes are missing, the fz field is disabled rather than dividing by zero.
    {
        let st = &mut harness.state_mut().state;
        let op = model::find_by_name(&st.world, "Contour1")
            .and_then(|e| model::operation_of(&st.world, &e))
            .expect("op");
        let tool = model::find_by_name(&st.world, &op.tool)
            .and_then(|t| model::tool_of(&st.world, &t))
            .expect("tool");
        let cmd = camcraft_app::commands::ChangeTool::new(
            &st.world,
            &op.tool,
            camcraft_app::tools::Tool { flutes: None, ..tool },
        )
        .expect("change tool");
        st.history.execute(&st.world, cmd);
    }
    harness.run();
    let fz_node = harness.get_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)");
    assert!(fz_node.accesskit_node().is_disabled(), "fz must be disabled when flutes are not stated");
}
