//! #1440: the setup's Tool list page follows the WCS page's layout -
//! titled groups, the readout as a table, the exports last - and keeps
//! what it said with no tools. Provenance: our own page law.

use super::*;
use crate::state::SetupPage;

fn open_tools(harness: &mut Harness<'static, ShellUi>) {
    harness.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    harness.run_steps(2);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Tools));
    harness.run_steps(2);
}

#[test]
fn the_tool_list_page_is_laid_out_in_groups_like_the_wcs_page() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    let rect = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect();
    let groups = ["Tools in this setup", "Time and travel", "Export"];
    let tops: Vec<f32> = groups.iter().map(|g| rect(&harness, g).top()).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "groups stack top to bottom: {tops:?}");
    // The tools table (its Size column) sits in the first group, the
    // readout's table in the second.
    assert_header_row(&harness, &["T", "Tool", "Size", "Ops"], tops[0], tops[1]);
    assert_header_row(&harness, &["Tool", "Ops", "Changes", "Cut", "Rapid", "Est (min)"], tops[1], tops[2]);
    assert!(harness.query_by_label_contains("Setup total: est").is_some(), "total line");
    // The exports come last, in order, one row each.
    let (t, s) = (rect(&harness, "Export tool list…"), rect(&harness, "Export setup sheets…"));
    assert!(t.top() > tops[2] && s.top() > t.top(), "export rows under the Export title: {t:?} {s:?}");
    // #6191: the "shared left edge" pixel pin left; the exports stay
    // reachable at 1280 x 720.
    super::fit_rule::reachable_at_min_window(&mut harness, "Tool list page", super::fit_rule::Room::Leaf(Tab::Properties), &["Export tool list…", "Export setup sheets…"]);
}

/// Every header of a table, once each between two group titles, in order
/// left to right - so dropping or moving any column is red. #6191: the
/// "one row within 2 px" pin left.
fn assert_header_row(h: &Harness<'static, ShellUi>, headers: &[&str], lo: f32, hi: f32) {
    let rects: Vec<egui::Rect> = headers
        .iter()
        .map(|l| {
            let found: Vec<egui::Rect> =
                h.query_all_by_label(l).map(|n| n.rect()).filter(|r| r.top() > lo && r.top() < hi).collect();
            assert_eq!(found.len(), 1, "header {l:?} once between {lo} and {hi}: {found:?}");
            found[0]
        })
        .collect();
    assert!(rects.windows(2).all(|w| w[0].left() < w[1].left()), "{headers:?} left to right: {rects:?}");
}

/// With no operation in the setup, the page says what it said before the
/// tidy, in the same places, and still offers the exports.
#[test]
fn the_tool_list_page_keeps_its_empty_messages_with_no_tools() {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    open_tools(&mut harness);
    let top = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect().top();
    let none_t = top(&harness, "No operation in this setup uses a tool yet.");
    let none_r = top(&harness, "Tool list: no generated operation in this setup yet.");
    assert!(top(&harness, "Tools in this setup") < none_t, "tools message under its group");
    assert!(none_t < top(&harness, "Time and travel") && top(&harness, "Time and travel") < none_r);
    assert!(none_r < top(&harness, "Export tool list…"), "exports last");
    assert!(harness.query_by_label("Est (min)").is_none(), "no table header with no rows");
}

/// #1992: at 1280 x 720 the tools table can be wider than the Properties
/// leaf. The user scrolls it across with the wheel, then a click on the
/// centre of a row's Edit button opens that tool - the table's own
/// scroll bar must not cover the last row.
#[test]
fn a_centre_click_on_edit_opens_the_tool_after_a_scroll_across() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    let leaf = super::layout::leaf_rect(&harness.state().dock, &Tab::Properties).unwrap_or_else(|| panic!("the Properties leaf is laid out"));
    let edit = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties").get_by_label("Edit").rect();
    // Scroll the table across until the button is inside the leaf.
    let table = harness.get_by_label("Size").rect();
    // #5962: scroll to the end of the table. The leaf can hold the whole
    // button while the table's own view still clips its centre.
    let mut last = None;
    for _ in 0..20 {
        let r = edit(&harness);
        if leaf.contains_rect(r) && last == Some(r) {
            break;
        }
        last = Some(r);
        harness.hover_at(table.center());
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(-40.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Trackpad,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(2);
    }
    // #5229: the scroll eases to a stop; let it rest before the click.
    harness.run_steps(10);
    let r = edit(&harness);
    assert!(leaf.contains_rect(r), "Edit {r:?} is in reach inside the leaf {leaf:?}");
    harness.hover_at(r.center());
    harness.run_steps(1);
    harness.event(egui::Event::PointerButton { pos: r.center(), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    harness.event(egui::Event::PointerButton { pos: r.center(), button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    harness.run_steps(3);
    assert_eq!(harness.state().state.ui_target, UiTarget::Tool("EM-0600-4FL".into()), "the centre click opens the tool");
}

/// #5960: the tools table is the SolidCraft kit's table. Its row takes
/// the keyboard, and Enter on the focused row opens the tool in
/// Properties, as the Edit button does; that is navigation, so no
/// command lands.
#[test]
fn enter_on_a_focused_tools_row_opens_the_tool() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    let done = harness.state().state.history.done_len();
    let Some(row) = harness
        .get_by_role_and_label(egui::accesskit::Role::Pane, "Properties")
        .query_all_by_role_and_label(egui::accesskit::Role::Button, "EM-0600-4FL")
        .next()
    else {
        panic!("the tools table has the row EM-0600-4FL");
    };
    row.focus();
    harness.run_steps(2);
    harness.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    harness.run_steps(3);
    assert_eq!(harness.state().state.ui_target, UiTarget::Tool("EM-0600-4FL".into()), "Enter opens the tool");
    assert_eq!(harness.state().state.history.done_len(), done, "opening the tool lands no command");
}

/// #6108: the time table breaks each tool down by operation - one row per
/// operation under its tool, cut and rapid minutes apart - and names the
/// tool-change allowance on its own line, so the lines add up to the row.
#[test]
fn the_time_table_breaks_each_tool_down_by_operation() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    let top = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect().top();
    let (lo, hi) = (top(&harness, "Time and travel"), top(&harness, "Export tool list…"));
    assert_header_row(&harness, &["Tool", "Ops", "Changes", "Cut", "Rapid", "Cut (min)", "Rapid (min)", "Est (min)"], lo, hi);
    let between = |h: &Harness<'static, ShellUi>, needle: &str| {
        h.query_all_by_label_contains(needle).any(|n| n.rect().top() > lo && n.rect().top() < hi)
    };
    assert!(between(&harness, "Contour1"), "an operation row under its tool");
    assert!(between(&harness, "tool change(s)"), "the allowance line");
}

/// #8885: suppressing an operation drops it from the tools table as well as
/// from the time-and-travel readout beside it, so both count the same
/// active operations.
#[test]
fn a_suppressed_operation_leaves_the_tools_table_and_the_readout_in_agreement() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    let has_tool = |h: &Harness<'static, ShellUi>| {
        h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties")
            .query_all_by_label("EM-0600-4FL")
            .next()
            .is_some()
    };
    assert!(has_tool(&harness), "before suppress: the tools table lists the tool");
    {
        let s = &mut harness.state_mut().state;
        let cmd = camcraft_app::commands::EditOperationParams::with_suppressed(&s.world, "Contour1", true)
            .expect("suppress Contour1");
        s.history.execute(&s.world, cmd);
    }
    harness.run_steps(2);
    assert!(
        harness.query_by_label("No operation in this setup uses a tool yet.").is_some(),
        "the tools table excludes the suppressed operation"
    );
    assert!(
        harness.query_by_label("Tool list: no generated operation in this setup yet.").is_some(),
        "the readout beside it excludes the suppressed operation"
    );
    assert!(!has_tool(&harness), "the suppressed operation's tool does not appear in either table");
    {
        let s = &mut harness.state_mut().state;
        let cmd = camcraft_app::commands::EditOperationParams::with_suppressed(&s.world, "Contour1", false)
            .expect("unsuppress Contour1");
        s.history.execute(&s.world, cmd);
    }
    harness.run_steps(2);
    assert!(has_tool(&harness), "after unsuppress: the tool returns to the tools table");
}

/// #9207: when a cutting move turns a rotary axis with no stated rate, the
/// operation estimate, the tool list rows (`op_cells` and tool row), and
/// the setup total all show a note instead of a silent short time; adding a
/// rate clears the note everywhere.
#[test]
fn unrated_rotary_shows_note_on_operation_tool_list_and_setup_total() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::geometry::Point3;
    use camcraft_app::machine::{AxisLimits, Machine};
    use camcraft_app::op_time::ROTARY_RATE_MISSING_NOTE;
    use camcraft_app::schema::Toolpath;
    use crate::operation_state::{ROTARY_RATE_MISSING_TAG, Word, estimate_text};

    let mut harness = shell_harness();
    open_tools(&mut harness);

    let mut machine = Machine {
        model: "Unrated 4-axis".into(),
        axes: vec![AxisLimits {
            name: "A".into(),
            rotary: true,
            axis: Some([1.0, 0.0, 0.0]),
            ..AxisLimits::default()
        }],
        ..Machine::default()
    };
    {
        let s = &mut harness.state_mut().state;
        camcraft_app::machine::set(&s.world, "unrated.mch", Some(&machine));
        let e = camcraft_app::model::find_by_name(&s.world, "Contour1").expect("Contour1");
        let moves = vec![
            Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 10.0), None)
                .with_axis([0.0, 0.0, 1.0]),
            Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(1.0, 0.0, 10.0), Some(1200.0))
                .with_axis([0.0, -1.0, 0.0]),
        ];
        s.world.entity_from_id(e).set(Toolpath::new(ClPath { moves, ..Default::default() }, Vec::new()));
        s.doc_version += 1;
    }
    harness.run_steps(2);

    // 1. Operation estimate_text carries the missing-rate tag.
    {
        let s = &harness.state().state;
        let e = camcraft_app::model::find_by_name(&s.world, "Contour1").expect("Contour1");
        let est = estimate_text(&s.world, &e, Word::UpToDate).expect("estimate_text");
        assert!(est.contains(ROTARY_RATE_MISSING_TAG), "estimate_text must note missing rate: {est}");

        // 2. Tool list op_cells carries the missing-rate tag.
        let cells = super::super::tool_list_page::op_cells(s, "Contour1");
        assert!(cells[7].contains(ROTARY_RATE_MISSING_TAG), "op_cells Est (min) must note missing rate: {cells:?}");

        // 3. ToolRow carries rotary_rate_missing and setup_total_text carries the note.
        let rows = camcraft_app::tool_list::for_setup(&s.world, Some("Setup1"));
        assert_eq!(rows.len(), 1);
        assert!(rows[0].rotary_rate_missing, "ToolRow must flag missing rotary rate");
        let total = super::super::tool_list_page::setup_total_text(rows[0].minutes, rows[0].rotary_rate_missing);
        assert!(total.contains(ROTARY_RATE_MISSING_NOTE), "setup total must carry note: {total}");
    }

    // 4. Rendered Tool list page shows the note on rows and on the Setup total line.
    assert!(
        harness.query_all_by_label_contains(ROTARY_RATE_MISSING_TAG).next().is_some(),
        "tool list table must display the missing-rate tag"
    );
    assert!(
        harness.query_all_by_label_contains(ROTARY_RATE_MISSING_NOTE).next().is_some(),
        "setup total label must display the missing-rate note"
    );

    // 5. Adding a rotary rate clears the note from every UI surface.
    {
        let s = &mut harness.state_mut().state;
        machine.axes[0].feed = Some(360.0);
        camcraft_app::machine::set(&s.world, "rated.mch", Some(&machine));
        s.doc_version += 1;
    }
    harness.run_steps(2);
    {
        let s = &harness.state().state;
        let e = camcraft_app::model::find_by_name(&s.world, "Contour1").expect("Contour1");
        let est = estimate_text(&s.world, &e, Word::UpToDate).expect("rated estimate_text");
        assert_eq!(est, "est 0:15", "rated rotary drops note from estimate_text: {est}");
        let cells = super::super::tool_list_page::op_cells(s, "Contour1");
        assert!(!cells[7].contains(ROTARY_RATE_MISSING_TAG), "rated rotary drops note from op_cells: {cells:?}");
        let rows = camcraft_app::tool_list::for_setup(&s.world, Some("Setup1"));
        assert!(!rows[0].rotary_rate_missing, "rated rotary clears ToolRow flag");
    }
    assert!(
        harness.query_all_by_label_contains(ROTARY_RATE_MISSING_TAG).next().is_none(),
        "rated rotary clears missing-rate tag from tool list table"
    );
    assert!(
        harness.query_all_by_label_contains(ROTARY_RATE_MISSING_NOTE).next().is_none(),
        "rated rotary clears missing-rate note from setup total"
    );
}
