//! #9946: the line of a probe or of a strap on a picked block offers to take the part over only where that is a way
//! out. Each offer is pressed.
//! Provenance: our own tests.

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::fixture_in_work::judge;
use camcraft_app::operation::{Height, KindInfo, OpParams, SrcRef, seed_params};
use camcraft_app::{posting, setup_stock, tools::catalog};

use super::doc::*;
use super::left_out::{mounted, probed};
use super::probe::managed;
use super::strap::strapped;

const OFFER: &str = "let 'Setup2' take what 'Setup1' leaves behind";

/// The one line of the gate about the probe.
fn probe_line(d: &Doc) -> String {
    let lines = posting::verification_report(&d.generated().w).problems;
    lines.into_iter().find(|line| line.contains("the own stock of 'Setup2' was picked")).expect("a hold")
}

/// Setup2 or Setup3 can have a block by hand in the place of the copy, and Setup3 can take over.
#[test]
fn a_probe_offers_it_only_where_the_job_then_posts() {
    let mut offers = 0;
    for (second, third) in [(None, None), (None, Some(15.0)), (None, Some(20.0)), (Some(20.0), None), (Some(20.0), Some(20.0))] {
        for takes in [false, true] {
            let mut d = Doc::blocks(&[STEEL]);
            for (setup, block) in [(2, second), (3, third)] {
                d.setup(Some(1));
                if let Some(dz) = block {
                    d.block(setup, dz);
                    d.material(setup, STEEL);
                }
            }
            d.own(2);
            if takes {
                d.takes(3);
            }
            d.face_to(1, Some(14.0));
            d.face_to(3, Some(8.0));
            managed(&mut d, 3);
            let line = probe_line(&d);
            let says = line.contains(OFFER);
            assert_eq!(says, second.is_none() && !(takes && third.is_some()), "{second:?} {third:?} {takes}: {line}");
            assert!(line.contains("turn off 'Probe work offset' in 'Setup3'"), "{line}");
            if says {
                offers += 1;
                d.takes(2);
                assert!(d.program().is_ok(), "{second:?} {third:?} {takes}: {:?}", d.program());
            }
        }
    }
    assert_eq!(offers, 4);
}

/// Setup2 is brass and Setup1 is steel: to take the part over would hold the post for two materials.
#[test]
fn a_part_of_another_metal_is_not_offered() {
    for second in [BRASS, STEEL] {
        let mut d = Doc::blocks(&[STEEL]);
        for setup in [2, 3] {
            d.setup(Some(1));
            d.material(setup, second);
        }
        d.own(2);
        d.face_to(1, Some(19.7));
        d.face_to(2, Some(19.9));
        let mut d = probed(d, 3);
        assert_eq!(probe_line(&d).contains(OFFER), second == STEEL, "{}", probe_line(&d));
        d.takes(2);
        assert_eq!(d.program().is_ok(), second == STEEL, "{:?}", d.program());
    }
}

/// On another machine the carry is refused, so the line of the strap does not offer it.
#[test]
fn a_strap_offers_it_only_where_the_part_can_come() {
    for (strap, on, offers) in [(2, 2, false), (3, 2, false), (3, 3, true)] {
        let mut d = Doc::blocks(&[STEEL, STEEL, STEEL]);
        d.face_to(1, Some(10.0));
        d.own(2);
        mounted(&mut d, on, "Tormach 770M");
        let mut d = strapped(d, strap);
        let lines = judge(&d.w).problems;
        assert!(lines.len() == 1 && lines[0].contains(OFFER) == offers, "{strap} {on}: {lines:?}");
        assert_eq!(setup_stock::carry_refusal(&d.w, "Setup2").is_none(), offers);
        if offers {
            d.takes(2);
            assert!(judge(&d.w).problems.is_empty());
        }
    }
}

/// A touch of the uncut top of the block: the user types the target.
fn typed_probe(d: &mut Doc, setup: usize) {
    let tool = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").expect("a probe").1;
    d.h.execute(&d.w, AddTool::new(&d.w, "P", tool).expect("tool"));
    d.on(setup);
    let mut p = (0..KindInfo::ALL.len()).map(seed_params).find(|p| matches!(p, OpParams::Probe { .. })).expect("a kind");
    if let OpParams::Probe { target, clearance_z, .. } = &mut p {
        (*target, *clearance_z) = ([0.0, 0.0, 20.0], Height::fixed(60.0));
    }
    d.h.execute(&d.w, CreateOperation::new(&d.w, &format!("Probe{setup}"), "P", SrcRef::Stock, p).expect("a probe"));
}

/// The picked Setup2 has a probe and no cut, and the strap is in Setup3: the way out is named there too. Not where
/// the user typed the target of the probe or set the block by hand: the probe needs that block.
#[test]
fn a_probe_between_keeps_the_way_out() {
    for (typed, by_hand) in [(false, false), (false, true), (true, false)] {
        let mut d = Doc::blocks(&[STEEL]);
        d.setup(Some(1));
        d.setup(Some(1));
        if by_hand {
            d.block(2, 20.0);
            d.material(2, STEEL);
        }
        d.face_to(1, Some(10.0));
        d.own(2);
        if typed {
            typed_probe(&mut d, 2);
        } else {
            managed(&mut d, 2);
        }
        let mut d = strapped(d, 3);
        let lines = judge(&d.w).problems;
        assert!(lines.len() == 1 && lines[0].contains(OFFER) != (typed || by_hand), "{typed} {by_hand}: {lines:?}");
        if !typed && !by_hand {
            d.takes(2);
            assert!(judge(&d.w).problems.is_empty());
            // The probe aims at the part that came in.
            assert!(d.program().is_ok_and(|text| text.contains("#190=#102-10")), "{:?}", d.program());
        }
    }
}

/// Setup2 is picked and has a probe with a typed target, and Setup3 is picked too. To take over what Setup2 leaves behind
/// brings in the whole block of Setup2: the strap in Setup4 still stands in it, so nothing is offered.
#[test]
fn a_second_pick_after_a_probe_is_not_offered() {
    let mut d = Doc::blocks(&[STEEL]);
    for _ in 2..=4 {
        d.setup(Some(1));
    }
    d.face_to(1, Some(10.0));
    d.own(2);
    d.own(3);
    typed_probe(&mut d, 2);
    let mut d = strapped(d, 4);
    let lines = judge(&d.w).problems;
    assert!(lines.len() == 1 && !lines[0].contains("take what"), "{lines:?}");
    d.takes(3);
    assert_eq!(judge(&d.w).problems.len(), 1);
}
