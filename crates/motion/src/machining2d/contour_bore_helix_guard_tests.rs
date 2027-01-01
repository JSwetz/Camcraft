use super::*;
use crate::approach::Approach;
use crate::cl::{ArcMove, ArcPlane};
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

fn helix_params(lead: Lead) -> ContourParams {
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
        lead,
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

fn block_all_e2_directions(b: &mut PathBuilder, feed: f64, z0: f64, z1: f64) {
    for (x0, y0, x1, y1) in [
        (-18.0, 0.5, 18.0, 0.5),
        (18.0, -0.5, -18.0, -0.5),
        (0.5, -18.0, 0.5, 18.0),
        (-0.5, 18.0, -0.5, -18.0),
    ] {
        b.push(MoveKind::Rapid, Point3::new(x0, y0, z0), None);
        b.push(MoveKind::Feed, Point3::new(x1, y1, z1), Some(feed));
    }
}

#[test]
fn accept_band_retry_rejects_unsafe_retry_even_when_main_band_is_unsafe() {
    let p = helix_params(Lead::None);
    let feed = |x0, y0, z0, x1, y1, z1| {
        Move::new(MoveKind::Feed, Point3::new(x0, y0, z0), Point3::new(x1, y1, z1), Some(800.0))
    };
    let unsafe_main = vec![Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 5.0), Point3::new(0.0, 0.0, -6.0), None)];

    // Even when `main_band` has a rapid into stock, a retry with a rapid into stock
    // MUST be rejected (no boolean shortcut).
    let retry_rapid = vec![Move::new(MoveKind::Rapid, Point3::new(5.0, 5.0, 5.0), Point3::new(5.0, 5.0, -6.0), None)];
    assert!(!accept_band_retry(&[], &unsafe_main, &retry_rapid, &p));

    // A sloped feed (e.g. ramp/helix/sloped link) deeper than one stepdown MUST be rejected.
    let retry_sloped = vec![feed(0.0, 0.0, -3.5, 10.0, 0.0, -5.5)];
    assert!(!accept_band_retry(&[], &unsafe_main, &retry_sloped, &p));

    // A flat feed arc whose straight chord is opened (-4.0) while the true arc
    // swings into uncut stock at -5.0 (> stepdown 4.0) MUST be rejected.
    let chord_prior = vec![feed(-6.0, 0.0, -4.0, 6.0, 0.0, -4.0)];
    let mut arc_mv = feed(5.0, 0.0, -5.0, -5.0, 0.0, -5.0);
    arc_mv.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    assert!(!accept_band_retry(&chord_prior, &unsafe_main, &[arc_mv], &p));

    // A Plunge deeper than one stepdown MUST be rejected even when plunge count matches `main_band`.
    let plunge_main = vec![Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, -2.0), Some(200.0))];
    let retry_deep_plunge = vec![Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, -6.0), Some(200.0))];
    assert!(!accept_band_retry(&[], &plunge_main, &retry_deep_plunge, &p));

    // A sliver (0.15 mm outside a prior cut at -4.0) cut by a link at -4.717 mm MUST be rejected.
    let prior = vec![feed(-20.0, 0.0, -4.0, 20.0, 0.0, -4.0)];
    let retry_sliver = vec![feed(-10.0, 0.15, -4.717, 10.0, 0.15, -4.717)];
    assert!(!accept_band_retry(&prior, &unsafe_main, &retry_sliver, &p));

    // A clean retry IS accepted even when `main_band` had an unsafe move.
    let retry_clean = vec![feed(0.0, 0.0, -3.0, 10.0, 0.0, -3.0)];
    assert!(accept_band_retry(&[], &unsafe_main, &retry_clean, &p));
}

#[test]
fn opened_reuse_checks_link_and_flat_feed_depth() {
    let center = square_region(20.0);
    let p = helix_params(Lead::None);
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);

    // Ring 1 opened a column at d = (-10, 0), c = (-7, 0) down to prev_z = -4.
    let mut b = PathBuilder::new(Point3::new(-10.0, 0.0, 1.0));
    helix_closed(&mut b, Point2::new(-10.0, 0.0), Point2::new(-7.0, 0.0), 1.0, -4.0, 1.0, p.feed, false);
    let spans = [(1usize, 0..b.moves_len())];
    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
    let step = BoreStep { arm: Entry3D::Helix, e2, z: -8.0, prev_z: -4.0, tz: 5.0, opened: true, rzi: 1, ..Default::default() };

    // 1. Blocked link (`links_to == false`) must reject reuse of (-7, 0).
    let passes = [vec![Point2::new(-5.0, -5.0), Point2::new(-5.0, 5.0)]];
    let lvl_blocked = Lvl { cen: &cert, passes: &passes, pass: &[e2], walk: None, mat_top: -4.0, lift_mat_top: -4.0 };
    let mut b1 = b.clone();
    let n0 = b1.moves_len();
    helix_onto(&mut b1, &eng, &step, &lvl_blocked, &[], &|r| 2.0 * r, e2, -3.0);
    let c1 = last_helix_center(&b1.moves()[n0..]);
    assert!(dist(c1, Point2::new(-7.0, 0.0)) > 1e-3, "blocked link must reject opened orbit reuse, got {c1:?}");

    // 2. Clear link (`links_to == true`) across uncut stock at Z-8 (> stepdown 4) must reject reuse via `cand_flat_feeds_within_step`.
    let lvl_clear = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: -4.0, lift_mat_top: -4.0 };
    let mut b2 = b;
    let n0 = b2.moves_len();
    helix_onto(&mut b2, &eng, &step, &lvl_clear, &[], &|r| 2.0 * r, e2, -3.0);
    let c2 = last_helix_center(&b2.moves()[n0..]);
    assert!(dist(c2, Point2::new(-7.0, 0.0)) > 1e-3, "deep flat link must reject opened orbit reuse, got {c2:?}");
}

#[test]
fn ring_orbit_searches_current_level_tail_past_ring_spans() {
    let center = square_region(20.0);
    let p = helix_params(Lead::None);
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);

    let mut b = PathBuilder::new(Point3::new(10.0, 10.0, 1.0));
    b.push(MoveKind::Feed, Point3::new(12.0, 10.0, -4.0), Some(p.feed));
    let spans = [(0usize, 0..b.moves_len())];
    // Ring 1's earlier helix at (-3, 0) lies in `b.moves()[tail_start..]` (not yet in `ring_spans`).
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 1.0), None);
    helix_closed(&mut b, e2, Point2::new(-3.0, 0.0), 1.0, -4.0, 1.0, p.feed, false);

    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
    let step = BoreStep { arm: Entry3D::Helix, e2, z: -8.0, prev_z: -4.0, tz: 5.0, opened: true, rzi: 1, ..Default::default() };
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: -4.0, lift_mat_top: -4.0 };
    let n0 = b.moves_len();
    helix_onto(&mut b, &eng, &step, &lvl, &[], &|r| 2.0 * r, e2, -3.0);
    let c = last_helix_center(&b.moves()[n0..]);
    assert!(dist(c, Point2::new(-3.0, 0.0)) <= 1e-6, "must find opened orbit in current tail, got {c:?}");
}

#[test]
fn replacement_checks_lead_link_prior_other_and_stock_guards() {
    let center = square_region(20.0);
    let e2 = Point2::new(0.0, 0.0);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let along = [Point2::new(10.0, 0.0)];

    // 1. Active lead skips off-seam `along` site even when all 8 on-seam sites are blocked, falling back to main_site (3, 0).
    let p_lead = helix_params(Lead::Perpendicular { length: 3.0 });
    let m_lead = Motion::new(p_lead.clearance_z, Some(p_lead.retract_z), p_lead.feed, p_lead.plunge_feed)
        .with_entry(p_lead.entry, p_lead.helix_radius)
        .with_links_and_feed_start(p_lead.links, p_lead.helix_radius);
    let mut b = PathBuilder::new(Point3::new(-18.0, 0.5, -1.5));
    block_all_e2_directions(&mut b, p_lead.feed, -1.5, -2.5);
    let spans = [(0usize, 0..b.moves_len())];
    let eng = Engage { p: &p_lead, center: &center, cert: &cert, plan: &[], m: &m_lead, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
    let step = BoreStep { arm: Entry3D::Helix, e2, z: -4.0, prev_z: 15.0, tz: 5.0, ..Default::default() };
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
    let n0 = b.moves_len();
    helix_onto(&mut b, &eng, &step, &lvl, &along, &|r| 2.0 * r, e2, 1.0);
    assert!(dist(last_helix_center(&b.moves()[n0..]), Point2::new(3.0, 0.0)) <= 1e-6);

    // 2. With Lead::None, blocked link (`!links_to`) skips off-seam `along` site (and blocked dive_room), falling back to (3, 0).
    let p_none = helix_params(Lead::None);
    let m_none = Motion::new(p_none.clearance_z, Some(p_none.retract_z), p_none.feed, p_none.plunge_feed)
        .with_entry(p_none.entry, p_none.helix_radius)
        .with_links_and_feed_start(p_none.links, p_none.helix_radius);
    let mut b = PathBuilder::new(Point3::new(-18.0, 0.5, -1.5));
    block_all_e2_directions(&mut b, p_none.feed, -1.5, -2.5);
    // Block dive_room centroids in (-20..20) square too.
    b.push(MoveKind::Rapid, Point3::new(-18.0, 6.67, -1.5), None);
    b.push(MoveKind::Feed, Point3::new(18.0, 6.67, -2.5), Some(p_none.feed));
    b.push(MoveKind::Rapid, Point3::new(18.0, -6.67, -1.5), None);
    b.push(MoveKind::Feed, Point3::new(-18.0, -6.67, -2.5), Some(p_none.feed));
    let spans = [(0usize, 0..b.moves_len())];
    let passes = [vec![Point2::new(5.0, -5.0), Point2::new(5.0, 5.0)]];
    let lvl_block = Lvl { cen: &cert, passes: &passes, pass: &[e2], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
    let eng = Engage { p: &p_none, center: &center, cert: &cert, plan: &[], m: &m_none, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
    let n0 = b.moves_len();
    helix_onto(&mut b, &eng, &step, &lvl_block, &along, &|r| 2.0 * r, e2, 1.0);
    assert!(dist(last_helix_center(&b.moves()[n0..]), Point2::new(3.0, 0.0)) <= 1e-6);

    // 3. Full-band orbit check against `prior` and `other` at a deeper Z (-6.0..-6.5, outside cand's [1, -4]).
    let mut b_base = PathBuilder::new(Point3::new(3.1, 4.0, -2.0));
    b_base.push(MoveKind::Feed, Point3::new(3.1, -4.0, -2.5), Some(p_none.feed));
    let span0 = b_base.moves_len();
    let deep_cross = Move::new(MoveKind::Feed, Point3::new(-3.1, 4.0, -6.0), Point3::new(-3.1, -4.0, -6.5), Some(p_none.feed));
    // 3a. In `prior`:
    let mut b3a = b_base.clone();
    let spans3a = [(0usize, 0..span0)];
    let eng3a = Engage { p: &p_none, center: &center, cert: &cert, plan: &[], m: &m_none, legal: &legal, prior: &[deep_cross], ring_spans: &spans3a, ring: 1 };
    let n0 = b3a.moves_len();
    helix_onto(&mut b3a, &eng3a, &step, &lvl, &[], &|r| 2.0 * r, e2, 1.0);
    let c3a = last_helix_center(&b3a.moves()[n0..]);
    assert!(dist(c3a, Point2::new(3.0, 0.0)) > 1e-3 && dist(c3a, Point2::new(-3.0, 0.0)) > 1e-3, "must clear deep prior at -6, got {c3a:?}");
    // 3b. In `other`:
    let mut b3b = b_base;
    b3b.push(MoveKind::Rapid, Point3::new(-3.1, 4.0, -6.0), None);
    b3b.push(MoveKind::Feed, Point3::new(-3.1, -4.0, -6.5), Some(p_none.feed));
    let spans3b = [(0usize, 0..b3b.moves_len())];
    let eng3b = Engage { p: &p_none, center: &center, cert: &cert, plan: &[], m: &m_none, legal: &legal, prior: &[], ring_spans: &spans3b, ring: 1 };
    let n0 = b3b.moves_len();
    helix_onto(&mut b3b, &eng3b, &step, &lvl, &[], &|r| 2.0 * r, e2, 1.0);
    let c3b = last_helix_center(&b3b.moves()[n0..]);
    assert!(dist(c3b, Point2::new(3.0, 0.0)) > 1e-3 && dist(c3b, Point2::new(-3.0, 0.0)) > 1e-3, "must clear deep other at -6, got {c3b:?}");

    // 4. Link crossing (`moves_cross_prior(&cand, prior)` and `(&cand, b.moves())`) skips `along` site (10, 0).
    let mut b4 = PathBuilder::new(Point3::new(-18.0, 0.5, -1.5));
    block_all_e2_directions(&mut b4, p_none.feed, -1.5, -2.5);
    b4.push(MoveKind::Rapid, Point3::new(-18.0, 6.67, -1.5), None);
    b4.push(MoveKind::Feed, Point3::new(18.0, 6.67, -2.5), Some(p_none.feed));
    b4.push(MoveKind::Rapid, Point3::new(18.0, -6.67, -1.5), None);
    b4.push(MoveKind::Feed, Point3::new(-18.0, -6.67, -2.5), Some(p_none.feed));
    let link_cross = Move::new(MoveKind::Feed, Point3::new(5.0, -2.0, -4.0), Point3::new(5.0, 2.0, -4.0), Some(p_none.feed));
    // 4a. Link crosses `prior`:
    let mut b4a = b4.clone();
    let spans4a = [(0usize, 0..b4a.moves_len())];
    let eng4a = Engage { p: &p_none, center: &center, cert: &cert, plan: &[], m: &m_none, legal: &legal, prior: &[link_cross], ring_spans: &spans4a, ring: 1 };
    let n0 = b4a.moves_len();
    helix_onto(&mut b4a, &eng4a, &step, &lvl, &along, &|r| 2.0 * r, e2, 1.0);
    assert!(dist(last_helix_center(&b4a.moves()[n0..]), Point2::new(3.0, 0.0)) <= 1e-6);
    // 4b. Link crosses `b.moves()`:
    let mut b4b = b4;
    b4b.push(MoveKind::Rapid, Point3::new(5.0, -2.0, -4.0), None);
    b4b.push(MoveKind::Feed, Point3::new(5.0, 2.0, -4.0), Some(p_none.feed));
    let spans4b = [(0usize, 0..b4b.moves_len())];
    let eng4b = Engage { p: &p_none, center: &center, cert: &cert, plan: &[], m: &m_none, legal: &legal, prior: &[], ring_spans: &spans4b, ring: 1 };
    let n0 = b4b.moves_len();
    helix_onto(&mut b4b, &eng4b, &step, &lvl, &along, &|r| 2.0 * r, e2, 1.0);
    assert!(dist(last_helix_center(&b4b.moves()[n0..]), Point2::new(3.0, 0.0)) <= 1e-6);

    // 5. Stock check (`!cand_safe_in_stock`): deep flat link (10, 0)->(0, 0) at Z-8 (> stepdown 4) is rejected.
    let mut b5 = PathBuilder::new(Point3::new(-18.0, 0.5, -1.5));
    block_all_e2_directions(&mut b5, p_none.feed, -1.5, -2.5);
    b5.push(MoveKind::Rapid, Point3::new(-18.0, 6.67, -1.5), None);
    b5.push(MoveKind::Feed, Point3::new(18.0, 6.67, -2.5), Some(p_none.feed));
    b5.push(MoveKind::Rapid, Point3::new(18.0, -6.67, -1.5), None);
    b5.push(MoveKind::Feed, Point3::new(-18.0, -6.67, -2.5), Some(p_none.feed));
    let spans5 = [(0usize, 0..b5.moves_len())];
    let eng5 = Engage { p: &p_none, center: &center, cert: &cert, plan: &[], m: &m_none, legal: &legal, prior: &[], ring_spans: &spans5, ring: 1 };
    let step_deep = BoreStep { arm: Entry3D::Helix, e2, z: -8.0, prev_z: 15.0, tz: 5.0, ..Default::default() };
    let n0 = b5.moves_len();
    helix_onto(&mut b5, &eng5, &step_deep, &lvl, &along, &|r| 2.0 * r, e2, 1.0);
    assert!(dist(last_helix_center(&b5.moves()[n0..]), Point2::new(3.0, 0.0)) <= 1e-6);
}

#[test]
fn run_with_helix_retry_guards_acceptance_and_propagates_retry_state() {
    use super::super::contour_band::prepare_band;
    use super::super::contour_avoid_emit::{AvoidSink, emit_band_avoid};
    use super::super::contour_avoid_stock::standing;
    use super::super::contour_depth::Ladder;
    use camcraft_sim::verify::{AvoidItem, AvoidSpec, Cutter};
    use crate::geometry::Triangle;
    use crate::tools::ToolGeom;

    let mut p = helix_params(Lead::Perpendicular { length: 3.0 });
    p.climb = false;
    p.helix_radius = 6.0;
    p.links.approach.helix_min_radius = 1.0;

    let rect = |x0: f64, y0: f64, x1: f64, y1: f64, ccw: bool| {
        let mut pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Point2::new(x, y)).to_vec();
        if !ccw {
            pts.reverse();
        }
        Loop::new(pts).unwrap()
    };
    let region = Region::new(vec![rect(-20.0, -20.0, 20.0, 20.0, true), rect(2.0, 2.0, 12.0, 12.0, false)]).unwrap();
    let band = prepare_band(&region, &p).unwrap();

    // 1. `run_with_helix_retry`: when `accept_band_retry` rejects a retry that differs from `main_band`,
    //    `b` and `state` MUST keep `main_band` (never accept an unproved retry).
    let mut b_rej = PathBuilder::new(Point3::new(0.0, 0.0, p.clearance_z));
    let mut state_rej = 10usize;
    let push_crossing = |b: &mut PathBuilder| {
        b.push(MoveKind::Rapid, Point3::new(-5.0, 0.0, -2.0), None);
        b.push(MoveKind::Feed, Point3::new(5.0, 0.0, -2.0), Some(800.0));
        b.push(MoveKind::Rapid, Point3::new(0.0, 5.0, -2.0), None);
        b.push(MoveKind::Feed, Point3::new(0.0, -5.0, -2.0), Some(800.0));
    };
    run_with_helix_retry(&mut b_rej, &band, &p, &mut state_rej, |b, st, avoid_other| {
        if !avoid_other {
            push_crossing(b);
            *st = 20;
        } else {
            // Crossing cleared, but cuts 6 mm (> stepdown 4): MUST be rejected!
            b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 1.0), None);
            b.push(MoveKind::Feed, Point3::new(5.0, 0.0, -6.0), Some(800.0));
            *st = 30;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(state_rej, 20, "rejected retry must keep main_band state");
    assert_eq!(b_rej.moves().len(), 4, "rejected retry must keep main_band moves");

    // 2. `run_with_helix_retry`: when `accept_band_retry` accepts, `b` and `state` MUST take the retry.
    let mut b_ok = PathBuilder::new(Point3::new(0.0, 0.0, p.clearance_z));
    let mut state_ok = 10usize;
    run_with_helix_retry(&mut b_ok, &band, &p, &mut state_ok, |b, st, avoid_other| {
        if !avoid_other {
            push_crossing(b);
            *st = 20;
        } else {
            b.push(MoveKind::Rapid, Point3::new(5.0, 0.0, 1.0), None);
            b.push(MoveKind::Feed, Point3::new(10.0, 0.0, -2.0), Some(800.0));
            *st = 30;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(state_ok, 30, "accepted retry must propagate retry state");
    assert_eq!(b_ok.moves().len(), 2, "accepted retry must propagate retry moves");

    // 3. `emit_band_avoid` with a 2-level crossing band + `AvoidSink`: `sink.opened` must reflect the
    //    retry's moved Ring 1 helix (not `main_band`'s old helix site).
    let mut p_avoid = p;
    p_avoid.climb = true;
    let band_avoid = prepare_band(&region, &p_avoid).unwrap();
    let lad_avoid = Ladder::uniform(&[-4.0, -8.0], band_avoid.loops.len());
    let cutter = Cutter::flat(&ToolGeom {
        radius: 3.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 14.0, holder_len: 20.0,
    });
    let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| Triangle::new(Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]), Point3::new(c[0], c[1], c[2]));
    let avoid = AvoidSpec {
        items: vec![AvoidItem { label: "far".into(), tris: vec![tri([30.0, 30.0, -5.0], [34.0, 30.0, -5.0], [34.0, 34.0, 1.0])], edges: vec![] }],
        cutter,
        clearance: 0.5,
    };
    let mut b_retry = PathBuilder::new(Point3::new(0.0, 0.0, p_avoid.clearance_z));
    let mut sink_retry = AvoidSink::default();
    emit_band_avoid(&mut b_retry, &band_avoid, &p_avoid, &lad_avoid, None, None, &avoid, &mut sink_retry).unwrap();
    let ends: Vec<Point2> = b_retry
        .moves()
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z && (m.to.z - (-4.0)).abs() <= 1e-6)
        .map(|m| Point2::new(m.to.x, m.to.y))
        .collect();
    assert!(ends.len() >= 2, "expected helices for both rings at Z-4: {ends:?}");
    let moved_pt = *ends.last().unwrap();
    assert!(!sink_retry.first_entry);
    assert!(
        standing(&sink_retry.opened, 0.0, -3.5, 3.0, &[&[moved_pt, moved_pt]]) < -1.0,
        "sink.opened must record the retry's moved helix at {moved_pt:?}"
    );
}
