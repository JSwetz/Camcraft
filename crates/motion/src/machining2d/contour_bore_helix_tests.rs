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
fn opened_orbit_is_reused_on_lower_level() {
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
    helix_closed(&mut b, e2, Point2::new(-3.0, 0.0), 1.0, -4.0, 1.0, p.feed, false);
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
    assert!(dist(c, Point2::new(-3.0, 0.0)) <= 1e-6, "lower level must reuse opened orbit (-3, 0), got {c:?}");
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
    // Ring 0's own earlier move crosses main_site (center (3, 0), CW) at (3.1, 2.998, -0.2765).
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
fn helix_arc_sense_governs_crossing_with_other_ring() {
    let center = square_region(20.0);
    let cert = Cert::Region(&center);
    let legal = Legal { region: &center, inside: true, air_left: Some(true) };
    let e2 = Point2::new(0.0, 0.0);
    let lvl = Lvl { cen: &cert, passes: &[], pass: &[e2], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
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
    // Ring 0 crosses (3, 3) at Z = -0.25: CW main_site (3, 0) passes (3, 3) at
    // Z = -0.25 (true crossing -> must move); CCW passes (3, 3) at Z = -2.75
    // (2.5 mm apart -> must keep main_site (3, 0)).
    for (helix_cw, must_keep_main) in [(true, false), (false, true)] {
        let p = helix_params(helix_cw);
        let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
            .with_entry(p.entry, p.helix_radius)
            .with_links_and_feed_start(p.links, p.helix_radius);
        let mut b = PathBuilder::new(Point3::new(3.1, 4.0, -0.275));
        b.push(MoveKind::Feed, Point3::new(3.1, 2.0, -0.278), Some(p.feed));
        let spans = [(0usize, 0..b.moves_len())];
        let eng = Engage { p: &p, center: &center, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[], ring_spans: &spans, ring: 1 };
        let n0 = b.moves_len();
        let res = helix_onto(&mut b, &eng, &step, &lvl, &[], &|r| 2.0 * r, e2, 1.0);
        assert!(res.is_some());
        let c = last_helix_center(&b.moves()[n0..]);
        let kept_main = dist(c, Point2::new(3.0, 0.0)) <= 1e-6;
        assert_eq!(kept_main, must_keep_main, "helix_cw={helix_cw}: center={c:?}");
    }
}
