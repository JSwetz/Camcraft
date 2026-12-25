//! #8503: on a carried stock with no continuous history, a fixture is
//! named as not judged only within one grid cell of material in X and Y,
//! and within the slope to the next columns in Z (at most four cells).
//! That slope is the step along X plus the step along Y. A fixture that
//! spans the part (two jaws in one mesh, the built-in vise, four walls)
//! always holds column centres in its box, so the box alone cannot say
//! how near its steel is: its mesh does. Two stocks have no such history:
//! a stock model that is not a closed mesh, and each stock that a setup
//! takes over through a tilted turn, a plain box included.
//!
//! Gate map (#8503): covers app::fixture_carried (carried_fixture_problems,
//! fixture_judge's one-cell rule on the mesh), sim::stock_sim (carry_tilted).
//! Provenance: our own fixtures over the hat of `carried_fixture_shape` and
//! a faced block; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{InsertVise, VisePlacement};
use camcraft_app::fixture_carried::{FIXTURE_HOLD_NOT_JUDGED, FIXTURE_IN_CARRIED};
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::schema::Location;
use camcraft_app::{posting, vise};

use super::f0_carried_fixture_shape::{
    add_jaws, assert_open_carried, mesh_of, open_mesh_hat, refusals, soft_jaws,
};

#[path = "carried_fixture_open_clearance/tilted.rs"]
mod tilted;

/// The lines of the post gate that name a hold on the carried stock.
fn hold_lines(world: &World) -> Vec<String> {
    posting::verification_gate(world)
        .into_iter()
        .filter(|l| l.contains(FIXTURE_HOLD_NOT_JUDGED) || l.contains(FIXTURE_IN_CARRIED))
        .collect()
}

fn assert_not_judged(world: &World, what: &str) {
    let r = hold_lines(world);
    assert!(
        r.len() == 1 && r[0].contains(FIXTURE_HOLD_NOT_JUDGED),
        "{what} is held as not judged: {r:?}"
    );
}

fn assert_posts(world: &World, what: &str) {
    let r = hold_lines(world);
    assert!(r.is_empty(), "{what} posts: {r:?}");
}

/// Two jaws in one mesh, `clear` from the 50 mm section on each side.
fn two_jaws(clear: f64) -> Mesh {
    let y = 25.0 + clear;
    mesh_of(&[
        (
            Point3::new(-20.0, -y - 15.0, 0.0),
            Point3::new(20.0, -y, 5.0),
        ),
        (Point3::new(-20.0, y, 0.0), Point3::new(20.0, y + 15.0, 5.0)),
    ])
}

#[test]
fn two_jaws_in_one_mesh_are_held_within_one_cell_and_post_beyond_it() {
    for (clear, held) in [(-0.15, true), (0.05, true), (0.5, false), (2.0, false)] {
        let (world, mut h) = open_mesh_hat();
        assert_open_carried(&world);
        add_jaws(&world, &mut h, two_jaws(clear));
        let what = format!("a pair of jaws {clear} mm clear");
        if held {
            assert_not_judged(&world, &what);
        } else {
            assert_posts(&world, &what);
        }
    }
}

#[test]
fn a_builtin_vise_on_open_mesh_stock_is_held_at_contact_and_posts_one_millimetre_clear() {
    for (clear, held) in [(0.0, true), (1.0, false)] {
        let (world, mut h) = open_mesh_hat();
        assert_open_carried(&world);
        let mut p = vise::size("5 in").expect("5 in").params(50.0 + 2.0 * clear);
        p.jaw_height = 5.0;
        let at = VisePlacement::At(Location {
            pos: Point3::new(0.0, 25.0 + clear, 0.0),
            ..Default::default()
        });
        let cmd = InsertVise::new(&world, &p, Some("Setup2"), at).expect("vise");
        h.execute(&world, cmd);
        let what = format!("a vise {clear} mm clear");
        if held {
            assert_not_judged(&world, &what);
        } else {
            assert_posts(&world, &what);
        }
    }
}

#[test]
fn a_jaw_0_15_mm_into_open_mesh_stock_is_not_silent() {
    // #8503: walls 0.15 mm inside the part, on each side. The column
    // lines miss a wall that thin, and the stock has no continuous
    // history, so the gate used to post with an empty message.
    let (world, mut h) = open_mesh_hat();
    assert_open_carried(&world);
    soft_jaws(&world, &mut h, 25.0 - 0.15, 0.0);
    let lines: Vec<String> = posting::verification_gate(&world)
        .into_iter()
        .filter(|l| l.contains("fixture 'Soft jaws'"))
        .collect();
    assert!(
        lines.iter().any(|l| {
            l.contains(FIXTURE_HOLD_NOT_JUDGED)
                || (l.contains(FIXTURE_IN_CARRIED) && l.contains("mm deep"))
        }),
        "a 0.15 mm wall on open-mesh stock must be refused or named not judged: {lines:?}"
    );
}

#[test]
fn a_jaw_half_a_millimetre_into_open_mesh_stock_keeps_its_depth() {
    // A wall the column lines already reach stays a depth. Naming the
    // unread gap must not replace that refusal.
    let (world, mut h) = open_mesh_hat();
    assert_open_carried(&world);
    soft_jaws(&world, &mut h, 24.5, 0.0);
    let r = refusals(&world);
    assert!(
        r.len() == 1
            && r[0].contains("fixture 'Soft jaws'")
            && r[0].contains("5.00 mm deep"),
        "{r:?}"
    );
}

#[test]
fn a_nest_within_one_cell_of_open_mesh_stock_is_not_judged_and_has_no_false_depth() {
    // The same stock, nest 0.05 mm clear of the part (the box-stock
    // nest that posts). It is within one cell, so the hold is named as
    // not judged. Naming it must not invent a depth.
    let (world, mut h) = open_mesh_hat();
    assert_open_carried(&world);
    soft_jaws(&world, &mut h, 25.05, 0.0);
    let lines: Vec<String> = posting::verification_gate(&world)
        .into_iter()
        .filter(|l| l.contains("fixture 'Soft jaws'"))
        .collect();
    assert!(
        lines.len() == 1 && lines[0].contains(FIXTURE_HOLD_NOT_JUDGED),
        "held, not judged: {lines:?}"
    );
    assert!(!lines[0].contains("mm deep"), "no false depth: {lines:?}");
    // The cause, the slope and the ways out are in the message.
    for part in [
        "not a closed mesh",
        "tilted between the setups",
        "four cells",
        "give 'Setup2' its own stock",
    ] {
        assert!(lines[0].contains(part), "{part}: {lines:?}");
    }
}
