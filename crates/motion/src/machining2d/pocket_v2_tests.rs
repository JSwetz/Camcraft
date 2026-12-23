//! #7786: the refusals of the V2 2D Pocket that read the walls: the count of
//! outlines, an island, a sharp corner and the outline that Auto cuts in
//! rows. The toolpath laws are in the app
//! (`view_prefs/planner_compare_pocket.rs`).

use super::*;
use crate::geo2d::Loop as Ring;
use crate::links::Links;

fn params(strategy: PocketStrategy) -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn circle(x: f64, r: f64) -> Vec<Point2> {
    (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(x + r * a.cos(), r * a.sin())).collect()
}

fn square(s: f64) -> Vec<Point2> {
    vec![Point2::new(-s, -s), Point2::new(s, -s), Point2::new(s, s), Point2::new(-s, s)]
}

fn refusal(strategy: PocketStrategy, loops: Vec<Vec<Point2>>) -> String {
    let walls = Region::new(loops.into_iter().map(|l| Ring::new(l).expect("loop")).collect()).expect("region");
    match pocket_v2(&params(strategy), &walls, &CornerRelief::default()) {
        Ok(path) => panic!("refused by name, got {} moves", path.moves.len()),
        Err(e) => e.to_string(),
    }
}

#[test]
fn walls_that_the_rings_do_not_plan_are_refused_by_name() {
    let ring = PocketStrategy::Waterline;
    let two = refusal(ring, vec![circle(-20.0, 15.0), circle(20.0, 15.0)]);
    assert!(two.contains("V2 pocket plans one pocket outline at a time"), "{two}");
    let island = refusal(ring, vec![circle(0.0, 15.0), circle(0.0, 4.0)]);
    assert!(island.contains("V2 pocket does not plan islands yet"), "{island}");
    let sharp = refusal(ring, vec![square(15.0)]);
    assert!(sharp.contains("V2 pocket is refused"), "{sharp}");
    let auto = refusal(PocketStrategy::Auto, vec![square(15.0)]);
    assert!(auto.contains("Auto picks Zigzag"), "{auto}");
}
