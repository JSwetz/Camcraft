//! #9946: which setups the rows of the jobs in [`super::left_out`] name, and what each way out does. Each button and
//! each line is followed, and then each one of the rows that are still there: no press brings a new hold.
//! Provenance: our own tests.

use std::collections::BTreeSet;

use camcraft_app::commands::SetStockMaterial;
use camcraft_app::commands::piece_material::{give_material, keep_own_stock};
use camcraft_app::setup_stock;
use camcraft_app::stock_one_piece::pieces;
use camcraft_app::tools::WorkMaterial;

use super::doc::*;
use super::left_out::*;

pub type Pairs = BTreeSet<(String, String)>;

const COPPER: Option<WorkMaterial> = Some(WorkMaterial::Copper);
const STAINLESS: Option<WorkMaterial> = Some(WorkMaterial::Stainless304);

/// The setups that hold the post, each with the one that it is compared with.
pub fn pairs(d: &Doc) -> Pairs {
    let of = |p: &camcraft_app::stock_one_piece::Piece| p.differing().into_iter().map(|s| (s.setup.clone(), p.against(s).expect("one").setup.clone())).collect::<Vec<_>>();
    pieces(&d.w).iter().flat_map(of).collect()
}

pub fn named(all: &[(usize, usize)]) -> Pairs {
    all.iter().map(|(a, b)| (name(*a), name(*b))).collect()
}

/// Press each answer of each row and look at all rows after it: the setups of that row have no row left, and there is
/// no new pair. The same for the rows that are left. Returns how many were pressed.
pub fn press_each_answer(d: &mut Doc, deep: usize) -> usize {
    let (before, mut pressed) = (pairs(d), 0);
    for row in pieces(&d.w) {
        let its: Pairs = row.differing().into_iter().map(|s| (s.setup.clone(), row.against(s).expect("one").setup.clone())).collect();
        let line = row.problem();
        let steps = d.h.done_len();
        let mut check = |d: &mut Doc, what: &str| {
            let after = pairs(d);
            let done = after.iter().all(|(setup, _)| its.iter().all(|(of, _)| of != setup));
            assert!(after.is_subset(&before) && done, "{what}: {line}: {before:?}, then {after:?}");
            pressed += 1 + if deep > 0 { press_each_answer(d, deep - 1) } else { 0 };
            d.undo(d.h.done_len() - steps);
        };
        for m in row.materials() {
            if row.why_not(m).is_none() {
                give_material(&d.w, &mut d.h, &row, m).expect("a material");
                check(d, m.label());
                continue;
            }
            assert!(give_material(&d.w, &mut d.h, &row, m).is_err());
            let way = row.way(m);
            assert!(line.contains(&way), "{way}: {line}");
            let way = way.split(" (").next().expect("a way").to_owned();
            let Some(on) = way.strip_prefix(&format!("state {} on the stock of ", m.label())) else { continue };
            for setup in on.replace(" and ", ", ").split(", ") {
                let pick = SetStockMaterial::of(&d.w, Some(setup), Some(m)).unwrap_or_else(|e| panic!("{way}: {setup}: {e}"));
                d.h.execute(&d.w, pick);
            }
            check(d, &way);
        }
        if let Some(own) = row.with_own_stock() {
            let own = own.to_owned();
            if let Err(e) = keep_own_stock(&d.w, &mut d.h, &row, &own) {
                panic!("{own}: {e}: {line}: {row:?}");
            }
            check(d, "the own stock");
        } else if line.contains("for each setup that is another piece") {
            for said in row.0.iter().skip(1) {
                d.own(said.setup.trim_start_matches("Setup").parse().expect("a number"));
            }
            check(d, "each own stock");
        }
    }
    assert_eq!(pairs(d), before);
    pressed
}

/// The width, the top and the volume of the body in the setup.
fn into(d: &Doc, setup: usize) -> Result<(f64, f64, f64), String> {
    setup_stock::incoming(&d.generated().w, &name(setup)).map(|b| (b.max[0] - b.min[0], b.max[2], b.volume))
}

fn near(found: &Result<(f64, f64, f64), String>, (x, top, volume): (f64, f64, f64)) -> bool {
    found.as_ref().is_ok_and(|(a, b, c)| (a - x).abs() < 1e-6 && (b - top).abs() < 1e-6 && (c - volume).abs() < 1.0)
}

/// Job, the setup that is asked, the body that the simulation brings into it, and the pairs that hold.
#[test]
fn each_row_names_the_metal_and_each_way_out_ends_it() {
    let past = |why: &Result<_, String>| why.as_ref().is_err_and(|why| why.contains("on different machines"));
    let rows = [
        ("marks", marked(BRASS), 3, Some((140.0, 5.0, 42_000.0)), vec![(3, 1)]),
        ("a table between", table_between(STEEL, BRASS, BRASS), 3, Some((140.0, 5.7, 47_880.0)), vec![(3, 1)]),
        ("a table with the first metal", table_between(STEEL, STEEL, BRASS), 3, Some((140.0, 5.7, 47_880.0)), vec![(3, 1), (3, 2)]),
        ("three metals", table_between(STEEL, COPPER, BRASS), 3, Some((140.0, 5.7, 47_880.0)), vec![(3, 1), (3, 2)]),
        ("a cut beside", beside(BRASS), 3, Some((60.0, 19.0, 68_400.0)), vec![(3, 1)]),
        ("a mill beside the table", mill_beside(BRASS), 2, Some((140.0, 5.0, 42_000.0)), vec![(2, 1)]),
        ("an empty first setup", first_block(BRASS), 2, Some((60.0, 20.0, 72_000.0)), vec![(2, 1)]),
        // The simulation gives no body past a change of machine. The program of the first mill goes from its last
        // setup to this one, so what that one left can be in the vise.
        ("a second mill", mill_between(BRASS), 3, None, vec![(3, 1)]),
        ("a cut beside, and back on the first mill", beside_and_back(BRASS), 3, None, vec![(3, 1)]),
        ("turned on a second mill", turned_between(BRASS), 4, None, vec![(4, 1)]),
    ];
    for (job, mut d, setup, body, expect) in rows {
        let found = into(&d, setup);
        assert!(body.map_or_else(|| past(&found), |b| near(&found, b)), "{job}: {found:?}");
        assert_eq!(pairs(&d), named(&expect), "{job}");
        assert!(files(&d).is_err());
        assert!(press_each_answer(&mut d, 2) >= 2, "{job}");
        // The own stock of the setup ends all of its rows, and the job posts.
        let row = pieces(&d.w).remove(0);
        keep_own_stock(&d.w, &mut d.h, &row, &name(setup)).expect("the own stock");
        assert!(pieces(&d.w).is_empty(), "{job}");
        assert!(files(&d).is_ok(), "{job}: {:?}", files(&d));
    }
}

/// Steel, brass under a torch, and brass. "Mild steel for both" would make the row of Setup2, and brass there would
/// bring this one back. So steel has no button, and the line names each stock that needs it.
#[test]
fn a_material_that_makes_another_row_has_no_button() {
    let mut d = table_between(STEEL, BRASS, BRASS);
    let row = pieces(&d.w).remove(0);
    assert_eq!(row.why_not(WorkMaterial::MildSteel).as_deref(), Some("Mild steel needs the stock of Setup2 and Setup3"));
    assert_eq!(row.why_not(WorkMaterial::Brass), None);
    let line = row.problem();
    assert!(line.contains("state Mild steel on the stock of Setup2 and Setup3, or state Brass on the stock of Setup1, or let Setup3 start"), "{line}");
    give_material(&d.w, &mut d.h, &row, WorkMaterial::Brass).expect("brass");
    assert!(pieces(&d.w).is_empty() && files(&d).is_ok());
    // The row of `main` for the other order: brass, steel under the torch, brass. Steel makes a row there too.
    let mut d = table_between(BRASS, STEEL, BRASS);
    let row = pieces(&d.w).remove(0);
    assert_eq!(row.why_not(WorkMaterial::MildSteel).as_deref(), Some("Mild steel needs the stock of Setup1 and Setup3"));
    press_each_answer(&mut d, 2);
}

/// Three setups with three metals before Setup4: the first mill, a second mill, and a torch. The torch cut last, and
/// the first mill is the one of Setup4: each has its row. What a second mill cut is not in that vise.
#[test]
fn two_answers_are_two_rows_with_one_way_out() {
    let mut d = sheets(6.0, &[(140.0, STEEL), (140.0, COPPER), (140.0, STAINLESS), (140.0, BRASS)]);
    d.own(2);
    d.own(3);
    mounted(&mut d, 2, "Tormach 770M");
    mounted(&mut d, 3, "Tormach 1300PL");
    d.face_to(1, Some(5.7));
    d.face_to(2, Some(5.5));
    torch(&mut d, 3, false);
    d.face_to(4, Some(5.3));
    assert_eq!(pairs(&d), named(&[(4, 1), (4, 3)]));
    let rows = pieces(&d.w);
    assert!(rows.iter().all(|row| row.with_own_stock() == Some("Setup4")) && rows.len() == 2);
    press_each_answer(&mut d, 2);
    // Brass in one of the two leaves Setup4 refused, so there is no button for it, and the line names both.
    assert!(rows.iter().all(|row| row.way(WorkMaterial::Brass) == "state Brass on the stock of Setup1 and Setup3"));
    d.material(1, BRASS);
    d.material(3, BRASS);
    assert!(files(&d).is_ok());
}

/// The mill cuts steel, and later brass, with a second mill and a table between. Steel for the last setup needs it for
/// the metal of the table too, and that needs it for the first cut on the table.
#[test]
fn a_material_names_each_stock_to_the_end() {
    let mut d = sheets(6.0, &[(140.0, BRASS), (140.0, STEEL), (140.0, BRASS), (140.0, BRASS), (140.0, BRASS)]);
    for setup in [2, 3] {
        d.own(setup);
    }
    for (setup, machine) in [(1, "Tormach 1300PL"), (3, "Tormach 770M"), (4, "Tormach 1300PL")] {
        mounted(&mut d, setup, machine);
    }
    torch(&mut d, 1, false);
    d.face_to(2, Some(5.7));
    d.face_to(3, Some(5.7));
    torch(&mut d, 4, false);
    d.face_to(5, Some(5.3));
    assert_eq!(pairs(&d), named(&[(5, 2)]));
    let row = pieces(&d.w).remove(0);
    assert_eq!(row.why_not(WorkMaterial::MildSteel).as_deref(), Some("Mild steel needs the stock of Setup1, Setup3, Setup4 and Setup5"));
    press_each_answer(&mut d, 2);
}

/// Two cuts in one hold, then a second mill, and the first one again: the other answer has the same pair, and there is
/// one row for it.
#[test]
fn a_pair_has_one_row() {
    let mut d = Doc::blocks(&[STEEL, BRASS, STEEL, STEEL]);
    d.own(3);
    mounted(&mut d, 3, "Tormach 770M");
    let d = faced(d, &[1, 2, 3, 4]);
    assert_eq!(pairs(&d), named(&[(2, 1)]));
    assert_eq!(pieces(&d.w).len(), 1);
}

/// A setup that states nothing beside a stated one: the warning is there by each answer too.
#[test]
fn a_setup_without_a_word_is_named_by_the_other_answers_too() {
    for (job, d) in [("marks", marked(None)), ("a cut beside", beside(None)), ("a second mill", mill_between(None))] {
        let rows = pieces(&d.w);
        assert!(!rows.is_empty() && rows.iter().all(|p| !p.is_held() && p.problem().contains("Setup1 says Mild steel")), "{job}: {rows:?}");
        assert!(files(&d).is_ok(), "{job}");
    }
}
