//! Unit tests of the flat Circular's helix entry (#5872).
//!
//! Provenance: our own tests; no vendor material consulted.

use super::*;
use crate::entry::Entry3D;
use crate::links::Links;

/// #5872 quick-pass fix: on `!inside_out` with `rings > 1`, calling
/// `plan_helix` on an inner ring (`rho < disk.radius`) must bound the
/// concentric fallback under `rho + stepover` so it does not propose a
/// link arc crossing the outer neighbor ring.
#[test]
fn plan_helix_bounds_concentric_fallback_inside_outer_neighbor_ring() {
    let disk = CircularDisk {
        center: Point2::new(0.0, 0.0),
        radius: 6.0,
        climb: true,
        stepover: 2.0,
        inside_out: false,
        rings: 3,
        exit: ExitLink::Plain,
    };
    let fixed = Motion::new(30.0, Some(25.0), 1000.0, 300.0)
        .with_entry(Entry3D::Helix, 5.0)
        .with_arc_radius(20.0)
        .with_links(Links::PLANAR, 5.0)
        .with_top(20.0);
    // Fixed r = 5.0 on inner ring rho = 2.0 fails direct (2*5 - 2 = 8 > 6)
    // and exceeds outer neighbor ring rho + stepover = 4.0, so it must refuse
    // rather than propose a crossing concentric link arc.
    assert!(plan_helix(&disk, Point2::new(2.0, 0.0), 17.0, 21.0, |_| 2.0, &fixed).is_err());

    // When shrinking is allowed (helix_min_radius = 1.0), plan_helix skips
    // the crossing r = 5.0 concentric candidate and picks a radius <= 4.0.
    let mut shrink_links = Links::PLANAR;
    shrink_links.approach.helix_min_radius = 1.0;
    let shrink = Motion::new(30.0, Some(25.0), 1000.0, 300.0)
        .with_entry(Entry3D::Helix, 5.0)
        .with_arc_radius(20.0)
        .with_links(shrink_links, 5.0)
        .with_top(20.0);
    let hel = plan_helix(&disk, Point2::new(2.0, 0.0), 17.0, 21.0, |_| 2.0, &shrink)
        .expect("smaller radius fits inside outer neighbor ring");
    assert!(
        hel.r <= 4.0 + 1e-9,
        "concentric fallback must not exceed outer neighbor ring 4.0, got r={}",
        hel.r
    );
}
