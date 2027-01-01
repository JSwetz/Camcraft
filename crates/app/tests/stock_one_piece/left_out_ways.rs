//! #9946: jobs where the ways of the stock are not the same for the last cut, the whole program and the program of one
//! machine, and the ways out of a row by each of them.
//! Provenance: our own tests.

use camcraft_app::commands::{AlignPartToSetup, CreateOperation, SetStock};
use camcraft_app::fixture_in_work::judge;
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_one_piece::{Reading, pieces};
use camcraft_app::tools::WorkMaterial;

use super::doc::*;
use super::left_out::*;
use super::left_out_answers::{named, pairs, press_each_answer};
use super::strap::strapped;

fn turned_by(d: &mut Doc, setup: usize, angles: [f64; 3]) {
    d.h.execute(&d.w, AlignPartToSetup::angles(&d.w, &name(setup), angles).expect("a turn"));
}

/// A block of 6 mm on its own, with room for the Face over the plate.
fn mill_block(d: &mut Doc, setup: usize, m: Option<WorkMaterial>) {
    d.on(setup);
    d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 140.0, dy: 60.0, dz: 6.0 }, Default::default()).expect("a block"));
    d.material(setup, m);
    d.own(setup);
}

/// Marks in the steel sheet of Setup2 and the profile in Setup3, on a plasma table. `m`: an empty Setup1 before them, and
/// a mill after them.
pub fn empty_first_sheet(m: Option<WorkMaterial>) -> Doc {
    let mut d = sheets(5.0, &[(135.0, m), (140.0, STEEL), (130.0, m), (140.0, m)]);
    for setup in [1, 2, 3] {
        mounted(&mut d, setup, "Tormach 1300PL");
    }
    mill_block(&mut d, 4, m);
    torch(&mut d, 2, true);
    torch(&mut d, 3, false);
    d.face_to(4, Some(5.3));
    d
}

/// The whole program goes from an empty turned Setup1 into the profile of Setup3. On its way there is the own steel sheet
/// of Setup2 in another hold.
pub fn sheet_on_the_way(m: Option<WorkMaterial>) -> Doc {
    let mut d = sheets(5.0, &[(140.0, m), (140.0, STEEL), (130.0, m), (140.0, m)]);
    turned_by(&mut d, 1, [180.0, 0.0, 0.0]);
    d.own(2);
    for setup in [2, 3] {
        mounted(&mut d, setup, "Tormach 1300PL");
    }
    mill_block(&mut d, 4, m);
    torch(&mut d, 3, false);
    d.face_to(4, Some(5.3));
    d
}

/// The setups 2 to 4 are turned round about Z, and an empty Setup2 is on a second mill. In the program of the first mill
/// the own block of Setup3 is a new one.
pub fn block_without_the_other_mill(m: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::blocks(&[m, m, STEEL, m]);
    d.part();
    for setup in [2, 3, 4] {
        turned_by(&mut d, setup, [0.0, 0.0, 180.0]);
    }
    d.own(3);
    mounted(&mut d, 2, "Tormach 770M");
    d.face_to(1, Some(19.0));
    d.face_to(4, Some(18.5));
    d
}

/// A block of this width and 20 mm of height, by hand.
fn wide_block(d: &mut Doc, setup: usize, dx: f64, m: Option<WorkMaterial>) {
    d.on(setup);
    d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx, dy: 60.0, dz: 20.0 }, Default::default()).expect("a block"));
    d.material(setup, m);
}

/// The setups 2 and 3 are turned round about Z, and an empty Setup2 is on a second mill. In the program of the first mill
/// the first cut takes over the narrow steel block of Setup1. The page of Setup3 starts a block of its own.
pub fn first_cut_on_its_mill(m: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::blocks(&[STEEL, m, m]);
    d.part();
    wide_block(&mut d, 1, 56.0, STEEL);
    for setup in [2, 3] {
        turned_by(&mut d, setup, [0.0, 0.0, 180.0]);
    }
    mounted(&mut d, 2, "Tormach 770M");
    d.face_to(3, Some(19.0));
    d
}

/// Four setups are on a second mill. The first two are empty and have a wide steel block, and the page of Setup3 takes
/// over the one of Setup2. The only cut of Setup4 is at the other copies.
pub fn empty_setup_that_takes_over(m: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::blocks(&[m, STEEL, STEEL, m, m]);
    for setup in [2, 3] {
        wide_block(&mut d, setup, 64.0, STEEL);
    }
    d.takes(3);
    for setup in [2, 3, 4, 5] {
        mounted(&mut d, setup, "Tormach 770M");
    }
    let mut d = faced(d, &[1, 4, 5]);
    d.beside(4);
    d
}

#[test]
fn each_way_of_the_stock_is_compared() {
    for (job, make, expect) in [
        ("an empty setup before the marks", empty_first_sheet as fn(_) -> Doc, (3, 2)),
        ("a new sheet on the way", sheet_on_the_way, (3, 2)),
        ("a new block without the other mill", block_without_the_other_mill, (4, 3)),
        ("the first cut on its mill", first_cut_on_its_mill, (3, 1)),
        ("an empty setup that takes over", empty_setup_that_takes_over, (4, 2)),
    ] {
        let mut d = make(BRASS);
        println!("WAY {job} | {:?} | files {:?}", pairs(&d), files(&d).map(|f| f.len()));
        assert_eq!(pairs(&d), named(&[expect]), "{job}");
        press_each_answer(&mut d, 2);
        assert!(pairs(&make(STEEL)).is_empty(), "{job}, one material");
    }
}

/// Setup2 cuts at the other copies only, and nobody picked its stock. Its own stock ends the pair of the last cut, and
/// the steel of Setup1 still comes into Setup3: there is no button, and the line says to pick each of them.
#[test]
fn an_own_stock_that_is_not_enough_has_no_button() {
    let mut d = faced(Doc::blocks(&[STEEL, BRASS, BRASS]), &[1, 2, 3]);
    d.beside(2);
    let rows = pieces(&d.w);
    assert!(rows.iter().all(|row| row.with_own_stock().is_none()), "{:?}", rows.iter().map(|r| r.problem()).collect::<Vec<_>>());
    assert!(rows[0].problem().contains("pick \"Its own stock\" for each setup that is another piece"), "{}", rows[0].problem());
    press_each_answer(&mut d, 2);
    for setup in [2, 3] {
        d.own(setup);
    }
    assert!(pairs(&d).is_empty() && files(&d).is_ok());
}

/// The same, and Setup3 has no stock of its own. Then no own stock ends it, and the line does not name that way.
#[test]
fn an_own_stock_that_nobody_can_pick_is_no_way_out() {
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.document(BRASS);
    d.setup(None);
    d.takes(3);
    let mut d = faced(d, &[1, 2, 3]);
    d.beside(2);
    for row in pieces(&d.w) {
        let line = row.problem();
        println!("WAY no stock | {line}");
        assert!(!line.contains("another piece") && line.contains("state "), "{line}");
        assert!([2, 3].iter().all(|i| !row.can_pick(&name(*i))), "{line}");
    }
    assert!(!pieces(&d.w).is_empty());
    // The pick by hand changes nothing: the steel of Setup1 still comes into Setup3.
    d.own(2);
    assert_eq!(pairs(&d), named(&[(2, 1), (3, 1)]));
}

/// The strap is in the picked brass block of Setup3. Setup2 has brass too, but its one cut is at the other copies: what it
/// leaves behind is the steel of Setup1, so the line does not offer to take that over.
#[test]
fn a_strap_does_not_offer_the_metal_of_an_earlier_setup() {
    for (first, offers) in [(STEEL, false), (BRASS, true)] {
        let mut d = Doc::blocks(&[first, BRASS, BRASS]);
        d.own(2);
        d.own(3);
        d.face_to(1, Some(10.0));
        d.face_to(2, Some(9.5));
        d.beside(2);
        let mut d = strapped(d, 3);
        let lines = judge(&d.w).problems;
        assert!(lines.len() == 1 && lines[0].contains("let 'Setup3' take what 'Setup2' leaves behind") == offers, "{lines:?}");
        d.takes(3);
        assert_eq!(pairs(&d).is_empty(), offers);
    }
}

/// Setup4 is another piece on a third machine, and it has the very stock of Setup2 (a file). The way names that stock one
/// time and says who else has it.
#[test]
fn a_shared_stock_is_named_one_time() {
    let mut d = table_between(STEEL, BRASS, BRASS);
    d.setup(None);
    d.block(4, 6.0);
    let mut file: serde_json::Value = serde_json::from_str(&d.text()).expect("json");
    let all = file["entities"].as_array_mut().expect("entities");
    let stock = all.iter().find(|e| e["name"] == "Setup2").expect("Setup2")["setup"]["stock"].clone();
    let four = all.iter_mut().find(|e| e["name"] == "Setup4").expect("Setup4");
    (four["setup"]["stock"], four["setup"]["stock_source"]) = (stock, serde_json::json!("own"));
    let mut d = Doc::open(&file.to_string());
    mounted(&mut d, 4, "Tormach 770M");
    d.face_to(4, Some(5.3));
    let row = pieces(&d.w).remove(0);
    assert_eq!(row.way(WorkMaterial::MildSteel), "state Mild steel on the stock of Setup2 and Setup3 (one of them is the stock of Setup4 too)");
    // The way as it is written, one stock after the other.
    for setup in [2, 3] {
        d.material(setup, STEEL);
    }
    assert!(pairs(&d).is_empty());
}

/// The marked sheet of Setup1 states nothing, and no setup of its page cuts: the warning is at the profile.
#[test]
fn a_silent_marked_sheet_is_in_the_report() {
    let mut d = marked(BRASS);
    d.material(1, None);
    let warned = Reading::of(&d.w).warnings(None);
    assert!(warned.len() == 1 && warned[0].op == "Op3", "{warned:?}");
    // With one file for each operation it is in each file with a cut of the piece.
    let of = |d: &Doc, op: &str| Reading::of(&d.w).warnings(Some(&[op.to_owned()])).len();
    let mut two = Doc::open(&d.text());
    let op = camcraft_app::model::find_by_name(&two.w, "Op3").and_then(|e| camcraft_app::model::operation_of(&two.w, &e)).expect("the profile");
    two.on(3);
    two.h.execute(&two.w, CreateOperation::new(&two.w, "Again", &op.tool, op.src.clone(), op.params.clone()).expect("a second profile"));
    assert_eq!([of(&two, "Op3"), of(&two, "Again"), of(&two, "Op1")], [1, 1, 0]);
    let report = posting::verification_report(&d.generated().w);
    assert!(report.warnings.iter().any(|w| w.message.contains("Setup1 states no material")), "{:?}", report.warnings);
}
