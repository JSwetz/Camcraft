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

fn helix_params(helix_cw: bool) -> ContourParams {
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
            approach: Approach { center_cutting: true, helix_cw, plunge_height: 1.0, ..Approach::DEFAULT },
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

#[test]
fn opened_orbit_is_reused_on_lower_level_without_false_radius_note() {
    let center = square_region(20.0);
    let p = helix_params(true);
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 1.0));
    // Ring 1 opened a column at center (-3, 0) on prev_z = -4 (not main_site (3, 0)).
    // Slight lattice perturbation (2.99998) must NOT trigger "fits only under its radius".
    helix_closed(&mut b, e2, Point2::new(-2.99998, 0.0), 1.0, -4.0, 1.0, p.feed, false);
    let spans = [(1usize, 0..b.moves_len())];
    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
    let step = BoreStep {
        arm: Entry3D::Helix,
        pitch: 0.0,
        e2,
        z: -8.0,
        prev_z: -4.0,
        tz: 5.0,
        first: false,
        opened: true,
        uncut: None,
        rzi: 1,
        shallow: false,
    };
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: -4.0, lift_mat_top: -4.0 };
    let n0 = b.moves_len();
    let res = helix_onto(&mut b, &eng, &step, &lvl, &[], &|r| 2.0 * r, e2, -3.0);
    assert!(res.is_some());
    let c = last_helix_center(&b.moves()[n0..]);
    assert!(dist(c, Point2::new(-2.99998, 0.0)) <= 1e-4, "lower level must reuse opened orbit, got {c:?}");
    let path = b.finish();
    assert!(
        !path.notes.iter().any(|n| n.contains("fits only under its radius")),
        "lattice-rounded orbit must not emit false under-radius note: {:?}",
        path.notes
    );
}

#[test]
fn own_ring_earlier_moves_are_excluded_from_other() {
    let center = square_region(20.0);
    let p = helix_params(true);
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);
    let mut b = PathBuilder::new(Point3::new(3.1, 4.0, -0.275));
    // Ring 0's own earlier move crosses main_site (center (3, 0)).
    b.push(MoveKind::Feed, Point3::new(3.1, 2.0, -0.278), Some(p.feed));
    let spans = [(0usize, 0..b.moves_len())];
    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans, ring: 0 };
    let step = BoreStep {
        arm: Entry3D::Helix,
        pitch: 0.0,
        e2,
        z: -4.0,
        prev_z: 15.0,
        tz: 5.0,
        first: false,
        opened: false,
        uncut: None,
        rzi: 1,
        shallow: false,
    };
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
    let n0 = b.moves_len();
    let res = helix_onto(&mut b, &eng, &step, &lvl, &[], &|r| 2.0 * r, e2, 1.0);
    assert!(res.is_some());
    let c = last_helix_center(&b.moves()[n0..]);
    assert!(dist(c, Point2::new(3.0, 0.0)) <= 1e-6, "own ring moves must not displace main_site (3, 0), got {c:?}");
}

#[test]
fn top_level_moves_away_from_other_ring_overlap_with_no_plunge() {
    let center = square_region(20.0);
    let p = helix_params(true);
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);
    let mut b = PathBuilder::new(Point3::new(3.1, 4.0, -2.0));
    // Ring 0's feed overlaps main_site (center (3, 0)) in XY over the band depth.
    b.push(MoveKind::Feed, Point3::new(3.1, 2.0, -2.5), Some(p.feed));
    let spans = [(0usize, 0..b.moves_len())];
    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
    let step = BoreStep {
        arm: Entry3D::Helix,
        pitch: 0.0,
        e2,
        z: -4.0,
        prev_z: 15.0,
        tz: 5.0,
        first: false,
        opened: false,
        uncut: None,
        rzi: 0,
        shallow: false,
    };
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
    let n0 = b.moves_len();
    let res = helix_onto(&mut b, &eng, &step, &lvl, &[], &|r| 2.0 * r, e2, 1.0);
    assert!(res.is_some());
    let cand = &b.moves()[n0..];
    let c = last_helix_center(cand);
    assert!(dist(c, Point2::new(3.0, 0.0)) > 1e-3, "top level must move off overlapping main_site (3, 0), got {c:?}");
    assert!(!cand.iter().any(|mv| mv.kind == MoveKind::Plunge), "replacement must not emit a Plunge");
}

#[test]
fn lower_level_below_stock_keeps_main_site_instead_of_unopened_replacement() {
    let center = square_region(20.0);
    let p = helix_params(true);
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);
    let mut b = PathBuilder::new(Point3::new(3.1, 4.0, -5.0));
    b.push(MoveKind::Feed, Point3::new(3.1, 2.0, -6.0), Some(p.feed));
    let spans = [(0usize, 0..b.moves_len())];
    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
    let step = BoreStep {
        arm: Entry3D::Helix,
        pitch: 0.0,
        e2,
        z: -8.0,
        prev_z: -4.0,
        tz: 5.0,
        first: false,
        opened: false,
        uncut: None,
        rzi: 1,
        shallow: false,
    };
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: -4.0, lift_mat_top: -4.0 };
    let n0 = b.moves_len();
    // `from = -3.0` is below stock top (0.0): must NOT jump to an unopened replacement site.
    let res = helix_onto(&mut b, &eng, &step, &lvl, &[], &|r| 2.0 * r, e2, -3.0);
    assert!(res.is_some());
    let c = last_helix_center(&b.moves()[n0..]);
    assert!(dist(c, Point2::new(3.0, 0.0)) <= 1e-6, "lower level below stock must keep main_site (3, 0), got {c:?}");
}

#[test]
fn falls_back_to_main_site_when_all_sites_cross_other_ring() {
    let center = square_region(20.0);
    let mut p = helix_params(true);
    p.links.approach.helix_min_radius = 3.0;
    // Active lead prevents off-seam `dive_room` from qualifying as a replacement,
    // forcing `helix_onto` to fall back to `main_site` when all 8 directions cross.
    p.lead = Lead::Perpendicular { length: 3.0 };
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);
    // Ring 0's feeds cross all 8 directions around e2 and the floor center.
    let mut b = PathBuilder::new(Point3::new(-18.0, 0.5, -2.0));
    b.push(MoveKind::Feed, Point3::new(18.0, 0.5, -2.0), Some(p.feed));
    b.push(MoveKind::Feed, Point3::new(18.0, -0.5, -2.0), Some(p.feed));
    b.push(MoveKind::Feed, Point3::new(-18.0, -0.5, -2.0), Some(p.feed));
    b.push(MoveKind::Feed, Point3::new(0.5, -18.0, -2.0), Some(p.feed));
    b.push(MoveKind::Feed, Point3::new(0.5, 18.0, -2.0), Some(p.feed));
    b.push(MoveKind::Feed, Point3::new(-0.5, 18.0, -2.0), Some(p.feed));
    b.push(MoveKind::Feed, Point3::new(-0.5, -18.0, -2.0), Some(p.feed));
    let spans = [(0usize, 0..b.moves_len())];
    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
    let step = BoreStep {
        arm: Entry3D::Helix,
        pitch: 0.0,
        e2,
        z: -4.0,
        prev_z: 15.0,
        tz: 5.0,
        first: false,
        opened: false,
        uncut: None,
        rzi: 0,
        shallow: false,
    };
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
    let n0 = b.moves_len();
    let res = helix_onto(&mut b, &eng, &step, &lvl, &[], &|r| 2.0 * r, e2, 1.0);
    assert!(res.is_some());
    let c = last_helix_center(&b.moves()[n0..]);
    assert!(dist(c, Point2::new(3.0, 0.0)) <= 1e-6, "must fall back to main_site (3, 0), got {c:?}");
}

#[test]
fn may_helix_cross_and_accept_band_retry_guards() {
    let mut p = helix_params(true);
    assert!(may_helix_cross(2, &p));
    assert!(!may_helix_cross(1, &p));
    p.side = Side::Outside;
    assert!(!may_helix_cross(2, &p));
    p.side = Side::Inside;
    p.entry = Entry3D::Ramp;
    assert!(may_helix_cross(2, &p));
    p.links.transition = Some(Entry3D::Ramp);
    assert!(!may_helix_cross(2, &p));

    let feed = |x0, y0, z0, x1, y1, z1| {
        Move::new(MoveKind::Feed, Point3::new(x0, y0, z0), Point3::new(x1, y1, z1), Some(800.0))
    };
    let clean = vec![feed(0.0, 0.0, -2.0, 10.0, 0.0, -2.0)];
    let crossed = vec![feed(0.0, 0.0, -2.0, 10.0, 0.0, -2.0), feed(5.0, -5.0, -2.0, 5.0, 5.0, -2.0)];
    let prior = vec![feed(5.0, -5.0, -2.0, 5.0, 5.0, -2.0)];
    let with_plunge = vec![Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, -2.0), Some(200.0))];
    let deep_rapid = vec![Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, -2.0), None)];
    let deep_feed = vec![feed(0.0, 0.0, -6.0, 10.0, 0.0, -6.0)];

    assert!(accept_band_retry(&[], &crossed, &clean, &p));
    assert!(!accept_band_retry(&[], &crossed, &crossed, &p));
    assert!(!accept_band_retry(&prior, &crossed, &clean, &p));
    assert!(!accept_band_retry(&[], &crossed, &with_plunge, &p));
    assert!(!accept_band_retry(&[], &clean, &deep_rapid, &p));
    assert!(!accept_band_retry(&[], &clean, &deep_feed, &p));
}

#[test]
fn replacement_skips_off_seam_when_lead_active_and_skips_prior_overlap() {
    let center = square_region(20.0);
    let mut p = helix_params(true);
    p.lead = Lead::Perpendicular { length: 3.0 };
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_links_and_feed_start(p.links, p.helix_radius);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);
    let mut b = PathBuilder::new(Point3::new(3.1, 4.0, -2.0));
    b.push(MoveKind::Feed, Point3::new(3.1, 2.0, -2.5), Some(p.feed));
    let spans = [(0usize, 0..b.moves_len())];
    // Prior feed crosses the (-3, 0) orbit; replacement must pick an on-seam
    // site that clears both `other` and `prior` (never an off-seam `along` site).
    let prior = [Move::new(MoveKind::Feed, Point3::new(-3.1, -4.0, -2.0), Point3::new(-3.1, 4.0, -2.0), Some(p.feed))];
    let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &prior, ring_spans: &spans, ring: 1 };
    let step = BoreStep { arm: Entry3D::Helix, pitch: 0.0, e2, z: -4.0, prev_z: 15.0, tz: 5.0, first: false, opened: false, uncut: None, rzi: 0, shallow: false };
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
    let n0 = b.moves_len();
    let res = helix_onto(&mut b, &eng, &step, &lvl, &[Point2::new(10.0, 10.0)], &|r| 2.0 * r, e2, 1.0);
    let (start, _) = res.expect("replacement emitted");
    assert_eq!(start, e2, "active lead must keep replacement closing on e2");
    let c = last_helix_center(&b.moves()[n0..]);
    assert!(dist(c, Point2::new(3.0, 0.0)) > 1e-3 && dist(c, Point2::new(-3.0, 0.0)) > 1e-3, "must clear both other and prior, got {c:?}");
}
