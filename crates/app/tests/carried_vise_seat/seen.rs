//! #8305: what the document cannot judge, the user can check at the machine.
//! The word makes the line go, and a change of the stock, the part or a fixture
//! brings it back.
//! Provenance: our own fixtures over plain bar and vise practice.

use super::*;

use camcraft_app::commands::{ConfirmHang, EditOperationParams, MoveFixture, SetVise};

fn confirm(world: &World, h: &mut History, name: &str) {
    let cmd = ConfirmHang::new(world, name).expect("it can be checked by eye");
    h.execute(world, cmd);
}

#[test]
fn an_imported_vise_is_quiet_after_a_look_until_something_changes() {
    let (world, mut h, plate) = plated(-60.0, 150.0);
    let p = Point3::new;
    import(&world, &mut h, "My vise", &[(p(-40.0, -60.0, -60.0), p(40.0, 60.0, 0.0))]);
    let said = || seat_check::findings(&world);
    assert!(said().len() == 2 && said().iter().all(|f| f.by_eye() && f.text().contains("Compare the model with the machine")), "{:?}", said());
    // One word answers one cause: the plate has a number and its own word.
    confirm(&world, &mut h, "My vise");
    assert!(said().len() == 1 && said()[0].fixture == plate && said()[0].what.contains("60.000 mm lower"), "{:?}", said());
    confirm(&world, &mut h, &plate);
    assert!(said().is_empty(), "{:?}", said());

    // The vise or the plate moves, and a deeper cut ahead: it asks again.
    for name in ["My vise", plate.as_str()] {
        let pos = pose(&world, name);
        let to = Location { pos: Point3::new(pos.x + 1.0, pos.y, pos.z), ..Location::default() };
        h.execute(&world, MoveFixture::new(&world, name, to).expect("move"));
        assert!(!said().is_empty(), "{name} moved");
        assert!(h.undo(&world) && said().is_empty(), "and back: {:?}", said());
    }
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("generate"));
    assert!(!said().is_empty(), "the stock changed");
}

/// A bar of 60 that lies, a flat 5 deep cut in Setup1, turned over: the flat is
/// at Z -11.5 and the raw bar ended at Z -16.5. A vise `open` wide at `z`.
fn flat_on_a_bar(z: f64, open: f64) -> (World, History, String) {
    let (world, mut h, _) = uncut::lying(60.0, 120.0);
    activate(&world, &mut h, "Setup1");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    op(&world, &mut h, "Flat", SrcRef::Stock, face(38.5));
    activate(&world, &mut h, "Setup2");
    let cmd = InsertVise::new(&world, &low_vise(36.0).with_opening(open), Some("Setup2"), VisePlacement::At(at(0.0, 0.5 * open, z))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Back", SrcRef::Stock, face(38.5));
    (world, h, name)
}

#[test]
fn a_lying_bar_that_was_cut_is_held_until_a_look_at_the_machine() {
    let (world, mut h, name) = flat_on_a_bar(-11.5, 60.0);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains("side faces of that stock are read to"), "{found:?}");
    assert!(found[0].by_eye() && !found[0].seats() && found[0].text().contains("stands at Z -11.500 mm"), "{found:?}");
    confirm(&world, &mut h, &name);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    assert!(posting::post_setup_unwritten(&world).is_ok(), "the right job posts");
    // Its own sizes, and a deeper flat ahead: it asks again.
    let mut narrow = low_vise(36.0).with_opening(60.0);
    narrow.jaw_width *= 0.5;
    h.execute(&world, SetVise::new(&world, &name, narrow).expect("sizes"));
    assert_eq!(of(&world, Level::Hold).len(), 1, "another jaw width");
    assert!(h.undo(&world) && of(&world, Level::Hold).is_empty(), "and back");
    h.execute(&world, EditOperationParams::new(&world, "Flat", face(37.0)).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "Flat").expect("generate"));
    assert_eq!(of(&world, Level::Hold).len(), 1, "a deeper flat asks again");
}

#[test]
fn what_is_further_off_than_a_cell_is_measured_and_has_no_word() {
    for (what, z, open, words) in [
        ("at the raw bar", -16.5, 60.0, "starts 5.000 mm over its floor"),
        ("30 low", -41.5, 60.0, "starts 30.000 mm over its floor"),
        ("in the flat", -8.5, 60.0, "reaches 3.000 mm under the top of its floor"),
        ("jaws 20 off", -11.5, 100.0, "off the stock"),
    ] {
        let (world, mut h, name) = flat_on_a_bar(z, open);
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].what.contains(words) && !found[0].by_eye(), "{what}: {found:?}");
        assert!(ConfirmHang::new(&world, &name).is_err(), "{what}: no word covers it");
        assert!(posting::post_setup_unwritten(&world).is_err(), "{what}: held at the post");
        // Seated again it fits within the cell, and only then a look can answer.
        let cmd = SeatFixture::new(&world, &name).expect("seats");
        h.execute(&world, cmd);
        assert!((pose(&world, &name).z + 11.5).abs() < 0.7, "{what}: {:?}", pose(&world, &name));
        let left = of(&world, Level::Hold);
        assert!(left.len() == 1 && left[0].by_eye(), "{what}: {left:?}");
    }
}

#[test]
fn the_difference_within_a_cell_is_named_before_the_word() {
    for (z, open, words) in [(-11.9, 60.0, "starts 0.400 mm over its floor"), (-11.5, 61.0, "off the stock")] {
        let (world, _, _) = flat_on_a_bar(z, open);
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].by_eye() && found[0].what.contains("Measured: "), "{found:?}");
        assert!(found[0].what.contains(words), "{words}: {found:?}");
    }
}

#[test]
fn an_imported_table_under_a_low_plate_does_not_excuse_it() {
    let (world, mut h, plate) = plated(-2.0, 150.0);
    let p = Point3::new;
    import(&world, &mut h, "Table", &[(p(-300.0, -200.0, -80.0), p(300.0, 200.0, -21.05))]);
    op(&world, &mut h, "Outline", part(), contour(27.0, -1.0));
    confirm(&world, &mut h, "Table");
    let held = of(&world, Level::Hold);
    assert!(held.len() == 1 && held[0].fixture == plate && near(held[0].up, 2.0), "{:?}", seat_check::findings(&world));
    assert!(posting::post_setup_unwritten(&world).is_err(), "1 mm into the real plate");
}

#[test]
fn another_mesh_with_the_same_box_asks_again() {
    let p = Point3::new;
    let word = |boxes: &[(Point3, Point3)], said: Option<camcraft_app::seat_check::Hang>| {
        let (world, mut h, _) = plated(-60.0, 150.0);
        import(&world, &mut h, "My vise", boxes);
        let mine = |w: &World| seat_check::findings(w).into_iter().find(|f| f.fixture == "My vise");
        let hang = mine(&world).and_then(|f| f.hang).expect("a word");
        said.map_or((hang.clone(), false), |s| (hang.clone(), s.stands_for(&hang)))
    };
    let whole = [(p(-40.0, -60.0, -60.0), p(40.0, 60.0, 0.0))];
    let halves = [(p(-40.0, -60.0, -60.0), p(0.0, 60.0, 0.0)), (p(0.0, -60.0, -60.0), p(40.0, 60.0, 0.0))];
    let (first, _) = word(&whole, None);
    assert!(word(&whole, Some(first.clone())).1, "the same vise keeps it");
    assert!(!word(&halves, Some(first)).1, "another mesh does not");
}

#[test]
fn a_change_over_mcp_asks_again() {
    let (world, _, name) = flat_on_a_bar(-11.5, 60.0);
    let file = std::env::temp_dir().join(format!("seen-8305-{}.camproj", std::process::id()));
    std::fs::write(&file, project::save_text(&world).expect("save")).expect("write");
    let mut server = camcraft_app::mcp::Server::new();
    let mut fails = |tool: &str, args: serde_json::Value| {
        let call = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        server.handle(&call).expect("reply")["result"]["isError"] == serde_json::json!(true)
    };
    let word = || serde_json::json!({ "name": name, "hangs": true });
    assert!(!fails("open_project", serde_json::json!({ "path": file })));
    assert!(!fails("seat_fixture", word()), "the word is given");
    assert!(fails("seat_fixture", word()), "and there is nothing more to answer");
    assert!(!fails("set_vise", serde_json::json!({ "name": name, "dimensions": { "jaw_width": 60.0 } })));
    assert!(!fails("seat_fixture", word()), "another jaw width asks again");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_look_does_not_answer_a_gap_that_the_document_knows() {
    let (world, _, plate) = plated(-2.0, 150.0);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && !found[0].by_eye(), "{found:?}");
    assert!(ConfirmHang::new(&world, &plate).is_ok(), "the word for the height is another one");
}

#[test]
fn the_word_of_one_setup_is_not_the_word_of_another() {
    let word = |setup: &str| camcraft_app::seat_check::Hang { setup: setup.into(), at: vec![1.0, 2.0] };
    assert!(word("Setup1").stands_for(&word("Setup1")) && !word("Setup1").stands_for(&word("Setup2")));
}

/// Each thing that puts a warning on the job, with the vise named `vise`
/// standing at `floor`.
fn warn(world: &World, h: &mut History, what: &str, floor: f64) {
    let p = Point3::new;
    let base = low_vise(36.0).base_height;
    match what {
        "a plate 2 mm under the vise" => {
            let params = plate::preset("12 x 12 in").expect("preset").params();
            let cmd = InsertPlate::new(world, &params, Some("Setup2"), PlatePlacement::At(at(-150.0, -150.0, floor - base - 2.0))).expect("plate");
            h.execute(world, cmd);
        }
        "an imported table under the vise" => {
            import(world, h, "Table", &[(p(-200.0, -200.0, floor - base - 40.0), p(200.0, 200.0, floor - base - 3.0))]);
        }
        "an imported clamp beside the part" => import(world, h, "Clamp", &[(p(90.0, -8.0, -60.0), p(110.0, 8.0, 40.0))]),
        "a block in the air under the vise" => {
            put(world, h, &block(10.0), at(0.0, 0.0, floor - base - 14.0));
        }
        _ => panic!("{what}"),
    }
}

/// A finding that does not hold the post never replaces one that does: each
/// warning together with each hold.
#[test]
fn a_warning_never_takes_a_hold_away() {
    for (hold, z, open) in [("fits within a cell", -11.5, 60.0), ("5 mm low", -16.5, 60.0), ("in the flat", -8.5, 60.0), ("jaws 20 off", -11.5, 100.0)] {
        let kinds = |w: &World, vise: &str| -> Vec<&'static str> {
            of(w, Level::Hold).into_iter().filter(|f| f.fixture == vise).map(|f| f.kind).collect()
        };
        let (world, _, vise) = flat_on_a_bar(z, open);
        let alone = kinds(&world, &vise);
        assert_eq!(alone.len(), 1, "{hold}: {:?}", seat_check::findings(&world));
        for what in ["a plate 2 mm under the vise", "an imported table under the vise", "an imported clamp beside the part", "a block in the air under the vise"] {
            let (world, mut h, vise) = flat_on_a_bar(z, open);
            warn(&world, &mut h, what, z);
            let all = seat_check::findings(&world);
            assert_eq!(kinds(&world, &vise), alone, "{hold}, {what}: {all:?}");
            assert!(posting::post_setup_unwritten(&world).is_err(), "{hold}, {what}: held at the post");
            if hold == "fits within a cell" {
                // The word still answers the hold, and only the hold.
                let said = all.iter().filter(|f| f.level != Level::Hold).count();
                assert!(said > 0, "{what}: a warning is there: {all:?}");
                confirm(&world, &mut h, &vise);
                assert!(kinds(&world, &vise).is_empty(), "{what}: {:?}", seat_check::findings(&world));
                assert_eq!(seat_check::findings(&world).len(), said, "{what}: the warnings stay");
            }
        }
    }
}
