//! #9352: a pass link inside one level must not rapid into the corner rest
//! that Blend turns left. Job 225 of the review of #9244, every input fixed.
//!
//! Provenance: the job and the test of comment 8298323376 on the issue; our own shapes.

use camcraft_motion::approach::Approach;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::feed_start::FeedStart;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, cube};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{PocketParams, PocketStrategy, pocket};
use camcraft_motion::verify::{Mode, ThinStock, ToolGeom, VerifyContext, Warning, verify};

fn rect(x: f64, y: f64) -> Loop {
    Loop::new(vec![Point2::new(-x, -y), Point2::new(x, -y), Point2::new(x, y), Point2::new(-x, y)]).unwrap()
}

#[test]
fn a_pass_link_does_not_rapid_into_the_blend_corner() {
    let outline = rect(17.919820394962418, 11.865532117690737);
    let island = rect(4.408293023231787, 3.9843517690863615);
    let region = Region::new(vec![outline, island]).unwrap();
    let p = PocketParams {
        links: Links {
            level: Link::Retract,
            pass: Link::Clearance,
            transition: Some(Entry3D::Arc),
            approach: Approach {
                plunge_height: 1.0,
                feed_start: FeedStart::Auto,
                center_cutting: true,
                ..Links::PLANAR.approach
            },
            ..Links::PLANAR
        },
        tool_diameter: 6.0,
        stepover: 2.4000000000000004,
        stock_to_leave: 0.0,
        clearance_z: 35.0,
        retract_z: Some(26.0),
        top_z: 25.0,
        bottom_z: 12.0,
        stepdown: 3.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: false,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Arc,
        helix_radius: 1.6902710557475382,
        optimal_load: 0.4,
        blend_turns: true,
        blend_radius: Some(2.4000000000000004),
    };
    let path = pocket(&region, &p).expect("the job generates");

    // The stock block: X -40..40, Y -40..40, Z 0..25.
    let block = cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, 25.0));
    let tool = ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 3.0,
        shank_len: 30.0,
        holder_radius: 20.0,
        holder_len: 40.0,
    };
    let cx = VerifyContext {
        region: &region,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: 25.0,
        clearance_z: 35.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        plunge_stepdown: Some(3.0),
        thin_stock: Some(ThinStock { facets: &block.facets, missed: None, center_cutting: true }),
        ..Default::default()
    };
    let bad: Vec<String> = verify(&path, &cx)
        .iter()
        .filter_map(|w| match w {
            Warning::RapidInStock { at } => Some(format!("RapidInStock at move {at}: {:?}", path.moves.get(*at))),
            _ => None,
        })
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
