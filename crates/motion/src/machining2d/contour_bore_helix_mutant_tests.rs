//! Targeted mutation-guard pins for PR #9292 review 8286427651 (#9118):
//! - R80: `below_stock` (`s.opened || from < stock_top - 1e-6`) must hold `main_site`
//!   even when an unopened replacement site would pass `cand_safe_in_stock`.
//! - N03: level rapids (`to.z == from.z < top`) through uncut stock are rejected.
//! - N06: plunge depth uses `m.from.z` so a mid-depth plunge <= stepdown is accepted.
//! - N08: sloped cuts open their low end so a subsequent cut <= stepdown below it is accepted.
//! - N09: prior moves are read into `opened` so a retry <= stepdown below them is accepted.
//! - Rim sliver: a 0.07 mm crumb past a prior cut at Z-4 is rejected at Z-7.

use super::*;
use crate::approach::Approach;
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Region};
use crate::links::{Link, Links};
use crate::machining2d::contour_params::{Lead, Side};
use crate::machining2d::fillet::Legal;
use crate::machining2d::levels::{Cert, Motion};

fn square_region(h: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(-h, -h),
            Point2::new(h, -h),
            Point2::new(h, h),
            Point2::new(-h, h),
        ])
        .unwrap(),
    ])
    .unwrap()
}

fn helix_params() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 5.0,
        top_z: 0.0,
        bottom_z: -8.0,
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Helix,
        helix_radius: 3.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Retract,
            transition: Some(Entry3D::Helix),
            approach: Approach {
                center_cutting: true,
                helix_cw: true,
                helix_min_radius: 3.0,
                plunge_height: 1.0,
                ..Approach::DEFAULT
            },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn last_helix_center(moves: &[Move]) -> Point2 {
    moves
        .iter()
        .rev()
        .find_map(|m| m.arc.filter(|_| m.kind == MoveKind::Feed && m.to.z < m.from.z).map(|a| a.center))
        .expect("helix arc emitted")
}

/// Pin R80 (`contour_bore_helix.rs:96`): both halves of `below_stock`
/// (`s.opened` and `from < stock_top - 1e-6`) must keep `main_site` even when
/// a replacement site would pass `cand_safe_in_stock`.
#[test]
fn r80_below_stock_keeps_main_site_even_when_replacement_would_be_stock_safe() {
    let center = square_region(20.0);
    let p = helix_params();
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };

    // Case A: `s.opened == true` with `from = 1.0 > stock_top` and `z = -3.5` (within stepdown 4.0).
    // If `below_stock` were false, the replacement loop would accept a replacement site off (3, 0).
    let mut b_a = PathBuilder::new(Point3::new(3.1, 4.0, -1.5));
    b_a.push(MoveKind::Feed, Point3::new(3.1, -4.0, -2.5), Some(p.feed));
    let spans_a = [(0usize, 0..b_a.moves_len())];
    let eng_a = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans_a, ring: 1 };
    let step_a = BoreStep { arm: Entry3D::Helix, e2, z: -3.5, prev_z: -1.0, tz: 5.0, opened: true, rzi: 1, ..Default::default() };
    let n0 = b_a.moves_len();
    helix_onto(&mut b_a, &eng_a, &step_a, &lvl, &[], &|r| 2.0 * r, e2, 1.0);
    assert!(dist(last_helix_center(&b_a.moves()[n0..]), Point2::new(3.0, 0.0)) <= 1e-6, "s.opened must hold main_site");

    // Case B: `s.opened == false` with `from = -0.5 < stock_top` and `z = -3.5`, while prior opened
    // the area around `e2` to `-1.0` so a rapid to `-0.5` at a replacement site would be stock-safe.
    let mut b_b = PathBuilder::new(Point3::new(3.1, 4.0, -1.5));
    b_b.push(MoveKind::Feed, Point3::new(3.1, -4.0, -2.5), Some(p.feed));
    // Open `e2=(0,0)` to Z=-1.0 without crossing `k=1`..`k=7` orbits.
    b_b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 1.0), None);
    b_b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, -1.0), Some(p.plunge_feed));
    let spans_b = [(0usize, 0..b_b.moves_len())];
    let eng_b = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans_b, ring: 1 };
    let step_b = BoreStep { arm: Entry3D::Helix, e2, z: -3.5, prev_z: -1.0, tz: 5.0, opened: false, rzi: 1, ..Default::default() };
    let n0 = b_b.moves_len();
    helix_onto(&mut b_b, &eng_b, &step_b, &lvl, &[], &|r| 2.0 * r, e2, -0.5);
    assert!(dist(last_helix_center(&b_b.moves()[n0..]), Point2::new(3.0, 0.0)) <= 1e-6, "from < stock_top must hold main_site");
}

/// Pin N03, N06, N08, N09, and narrow-crumb rejection in `contour_helix_retry.rs`.
#[test]
fn retry_stock_guards_pin_n03_n06_n08_n09_and_rim_sliver() {
    let p = helix_params();
    let feed = |x0, y0, z0, x1, y1, z1| {
        Move::new(MoveKind::Feed, Point3::new(x0, y0, z0), Point3::new(x1, y1, z1), Some(800.0))
    };
    let main_crossed = vec![
        feed(0.0, 0.0, -2.0, 10.0, 0.0, -2.0),
        feed(5.0, -5.0, -2.0, 5.0, 5.0, -2.0),
    ];
    let main_plunge = vec![Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, -2.0), Some(200.0))];

    // N03: level rapid (to.z == from.z < top) through uncut stock MUST be rejected.
    let level_rapid = vec![Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, -2.0), Point3::new(10.0, 0.0, -2.0), None)];
    assert!(!accept_band_retry(&[], &main_crossed, &level_rapid, &p), "N03: level rapid in stock must be rejected");

    // N06: plunge starting at -2.0 down to -5.5 (depth 3.5 <= stepdown 4.0) MUST be accepted.
    let mid_plunge = vec![Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, -2.0), Point3::new(0.0, 0.0, -5.5), Some(200.0))];
    assert!(accept_band_retry(&[], &main_plunge, &mid_plunge, &p), "N06: mid-depth plunge <= stepdown must be accepted");

    // N08: sloped cut descending 0.0 -> -4.0 opens its low end at (1, 0) to -4.0 so a
    // subsequent flat cut at -7.8 (3.8 <= stepdown 4.0) over (1, 0) MUST be accepted.
    let sloped_prior = vec![feed(0.0, 0.0, 0.0, 1.0, 0.0, -4.0)];
    let cut_over_low = vec![feed(1.0, 0.0, -7.8, 1.0, 0.0, -7.8)];
    assert!(accept_band_retry(&sloped_prior, &main_crossed, &cut_over_low, &p), "N08: low end of sloped cut must be recorded");

    // N09: prior_moves cut at -4.0 opens the path so a retry at -6.0 (depth 2.0 <= stepdown 4.0) MUST be accepted.
    let flat_prior = vec![feed(0.0, 0.0, -4.0, 10.0, 0.0, -4.0)];
    let cut_over_prior = vec![feed(0.0, 0.0, -6.0, 10.0, 0.0, -6.0)];
    assert!(accept_band_retry(&flat_prior, &main_crossed, &cut_over_prior, &p), "N09: prior moves must be read into opened");

    // Rim sliver (BLOCKER 1): a flat feed shifted 0.07 mm off a prior cut at -4.0 cuts a
    // narrow crumb of uncut stock (0.0) at -7.0 (7.0 > stepdown 4.0) and MUST be rejected.
    let rim_sliver = vec![feed(2.0, 0.07, -7.0, 8.0, 0.07, -7.0)];
    assert!(!accept_band_retry(&flat_prior, &main_crossed, &rim_sliver, &p), "0.07 mm rim sliver must be rejected");
}

/// Pin `standing_sound` at the sloped-feed check (`contour_helix_retry.rs`):
/// a 0.01 mm shift (< `OPEN_INSET` 0.02 mm, > `CHORD` 0.005 mm) off a prior cut at Z-4
/// leaves a narrow rim sliver of uncut stock at Z 0. `standing` ignores it and accepts,
/// whereas `standing_sound(..., SLOPED_STOCK_ERODE)` MUST reject it.
#[test]
fn sloped_standing_sound_rejects_narrow_rim_sliver() {
    let p = helix_params();
    let feed = |x0, y0, z0, x1, y1, z1| {
        Move::new(MoveKind::Feed, Point3::new(x0, y0, z0), Point3::new(x1, y1, z1), Some(800.0))
    };
    let main_crossed = vec![
        feed(0.0, 0.0, -2.0, 10.0, 0.0, -2.0),
        feed(5.0, -5.0, -2.0, 5.0, 5.0, -2.0),
    ];
    let flat_prior = vec![feed(0.0, 0.0, -4.0, 10.0, 0.0, -4.0)];
    let sloped_sliver = vec![feed(2.0, 0.01, -5.0, 8.0, 0.01, -7.0)];
    assert!(
        !accept_band_retry(&flat_prior, &main_crossed, &sloped_sliver, &p),
        "sloped 0.01 mm rim sliver must be rejected by standing_sound"
    );
}

/// Pin `standing_sound` at the plunge check (`contour_helix_retry.rs`):
/// a plunge shifted 0.01 mm (< `OPEN_INSET` 0.02 mm, > `CHORD` 0.005 mm) off a prior cut
/// at Z-4 hits uncut rim stock at Z 0. `standing` ignores it and accepts,
/// whereas `standing_sound(..., SLOPED_STOCK_ERODE)` MUST reject it.
#[test]
fn plunge_standing_sound_rejects_narrow_rim_sliver() {
    let p = helix_params();
    let feed = |x0, y0, z0, x1, y1, z1| {
        Move::new(MoveKind::Feed, Point3::new(x0, y0, z0), Point3::new(x1, y1, z1), Some(800.0))
    };
    let main_plunge = vec![Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, -2.0), Some(200.0))];
    let flat_prior = vec![feed(0.0, 0.0, -4.0, 10.0, 0.0, -4.0)];
    let plunge_sliver = vec![Move::new(MoveKind::Plunge, Point3::new(5.0, 0.01, 0.0), Point3::new(5.0, 0.01, -7.0), Some(200.0))];
    assert!(
        !accept_band_retry(&flat_prior, &main_plunge, &plunge_sliver, &p),
        "plunge 0.01 mm rim sliver must be rejected by standing_sound"
    );
}

/// Pin deterministic step-budget exhaustion (`SHOULD-FIX 1`):
/// a stock-safe retry that passes under the full budget MUST be rejected cleanly
/// when the step budget runs out, preserving `main`'s path.
#[test]
fn exhausted_retry_budget_rejects_retry_and_preserves_main_path() {
    let p = helix_params();
    let feed = |x0, y0, z0, x1, y1, z1| {
        Move::new(MoveKind::Feed, Point3::new(x0, y0, z0), Point3::new(x1, y1, z1), Some(800.0))
    };
    let main_crossed = vec![
        feed(0.0, 0.0, -2.0, 10.0, 0.0, -2.0),
        feed(5.0, -5.0, -2.0, 5.0, 5.0, -2.0),
    ];
    let flat_prior = vec![feed(0.0, 0.0, -4.0, 10.0, 0.0, -4.0)];
    let cut_over_prior = vec![feed(0.0, 0.0, -6.0, 10.0, 0.0, -6.0)];
    assert!(accept_band_retry(&flat_prior, &main_crossed, &cut_over_prior, &p), "full budget must accept");
    assert!(
        !accept_band_retry_with_budget(&flat_prior, &main_crossed, &cut_over_prior, &p, 2),
        "exhausted step budget must reject retry"
    );
}

/// Deep multi-level job (D10, stepdown 1 mm, bottom -60 mm, two islands = 60 levels)
/// must stay bounded by the deterministic step budget instead of stalling (#9118).
#[test]
fn deep_two_island_job_stays_bounded_by_step_budget() {
    let outer = Loop::new(
        [(-50.0, -50.0), (50.0, -50.0), (50.0, 50.0), (-50.0, 50.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
    )
    .unwrap();
    let island1 = Loop::new(
        [(-22.0, -10.0), (-22.0, 10.0), (-6.0, 10.0), (-6.0, -10.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
    )
    .unwrap();
    let island2 = Loop::new(
        [(6.0, -10.0), (6.0, 10.0), (22.0, 10.0), (22.0, -10.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
    )
    .unwrap();
    let region = Region::new(vec![outer, island1, island2]).unwrap();
    let mut p = helix_params();
    p.tool_diameter = 10.0;
    p.stepdown = 1.0;
    p.bottom_z = -60.0;
    p.helix_radius = 5.0;
    p.links.approach.helix_min_radius = 2.0;
    let t = crate::machining2d::contour(&region, &p).expect("deep two-island contour");
    assert!(t.is_chained() && t.all_finite(), "deep job must remain chained and finite");
}
