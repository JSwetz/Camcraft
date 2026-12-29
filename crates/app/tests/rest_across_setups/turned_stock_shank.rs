//! #9463: a clear shank or holder must not collide with the uncut stock
//! when the part and stock are turned to an odd angle in a second setup,
//! while a real shank or holder collision into the turned stock must still
//! be caught.
//!
//! Provenance: our own fixture reproducing issue #9463 (40x20x15 block in a
//! 42x22x16 stock, turned 45 degrees about X in Setup2, 5-Axis Parallel with
//! a 10 mm ball nose); no vendor material consulted.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, LoadMachine, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::parse_mch;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

fn ball_10(flute_len: f64, holder_d: f64) -> Tool {
    let base = catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-0600")
        .map(|(_, t)| t)
        .expect("BN-0600");
    Tool {
        diameter: 10.0,
        corner_r: 5.0,
        flute_len,
        shank_d: 10.0,
        shank_len: 45.0,
        holder_d,
        holder_len: 40.0,
        ..base
    }
}

const AB_TABLE_MCH: &str = "assets/machines/horizontal-ab-5axis-g550style.mch";
const TILTHEAD_MCH: &str = "assets/machines/tilthead.mch";

fn parallel5d_stock_shank_hits(
    stock_size: (f64, f64, f64),
    stock_z0: f64,
    deg: [f64; 3],
    second_setup: bool,
    tool: Tool,
    machine_rel: Option<&str>,
) -> Vec<Warning> {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 15.0));
    h.execute(&world, ImportModel::from_mesh("block", part));
    let (dx, dy, dz) = stock_size;
    let at = Location { pos: Point3::new(0.0, 0.0, stock_z0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let target = if second_setup {
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        "Setup2"
    } else {
        "Setup1"
    };
    if let Some(rel) = machine_rel {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let m = parse_mch(&text).unwrap_or_else(|e| panic!("{rel}: {e}"));
        h.execute(&world, LoadMachine::new(&world, rel.to_owned(), Some(m)).expect("mount"));
    }
    h.execute(&world, AlignPartToSetup::angles(&world, target, deg).expect("turn setup"));
    h.execute(&world, AddTool::new(&world, "BN-1000", tool).expect("add ball"));

    let mut params = seed_params(OpType::Parallel5D as usize);
    if let OpParams::Parallel5D { tolerance, stepover, .. } = &mut params {
        *tolerance = 0.05;
        *stepover = Some(8.0);
    }
    h.execute(
        &world,
        CreateOperation::new(&world, "P5", "BN-1000", SrcRef::Entity("block".into()), params)
            .expect("create P5"),
    );
    h.execute(&world, GenerateOperation::new(&world, "P5").expect("generate P5"));

    let e = model::find_by_name(&world, "P5").expect("P5 entity");
    let cached = model::toolpath_of(&world, &e).expect("P5 toolpath");
    // #9463 re-reads non-rapid feeds/plunges; #9729's leaning rapid 180-turn
    // law (`MoveKind::Rapid`) is orthogonal to `acquit_kerf_by_stock_top`.
    cached
        .warnings
        .into_iter()
        .filter(|w| match *w {
            Warning::ShankHit { at, part: false, .. } => cached
                .path
                .moves
                .get(at)
                .is_some_and(|m| m.kind != MoveKind::Rapid),
            _ => false,
        })
        .collect()
}

#[test]
fn turned_45_parallel5d_clear_shank_gives_no_uncut_stock_collision() {
    let hits = parallel5d_stock_shank_hits(
        (42.0, 22.0, 16.0),
        -0.5,
        [45.0, 0.0, 0.0],
        true,
        ball_10(15.0, 32.0),
        Some(AB_TABLE_MCH),
    );
    assert!(hits.is_empty(), "expected 0 uncut-stock ShankHit findings, got {}: {:?}", hits.len(), &hits[..hits.len().min(5)]);
}

#[test]
fn turned_30_single_setup_parallel5d_clear_shank_gives_no_uncut_stock_collision() {
    let hits = parallel5d_stock_shank_hits(
        (42.0, 22.0, 16.0),
        -0.5,
        [30.0, 0.0, 0.0],
        false,
        ball_10(15.0, 32.0),
        Some(AB_TABLE_MCH),
    );
    assert!(hits.is_empty(), "expected 0 uncut-stock ShankHit findings, got {}: {:?}", hits.len(), &hits[..hits.len().min(5)]);
}

/// With a tall raw stock (40 mm extra above the block) and a short 10 mm
/// flute, the shank genuinely enters the turned uncut stock and MUST still
/// be caught.
#[test]
fn turned_45_parallel5d_real_shank_collision_into_tall_stock_is_still_caught() {
    let hits = parallel5d_stock_shank_hits(
        (42.0, 22.0, 56.0),
        -0.5,
        [45.0, 0.0, 0.0],
        true,
        ball_10(10.0, 32.0),
        Some(AB_TABLE_MCH),
    );
    assert!(
        !hits.is_empty(),
        "real shank collision into tall turned stock must still be caught"
    );
}

/// PR #9673 SHOULD-FIX 1: in Setup 2 (carried stock from Setup 1) with a
/// short 14 mm stickout (flute 6, shank 8), the holder passes through the
/// empty corners of the upright bounding box around the 45-degree turned
/// stock. Re-reading against the proved carried turned stock solid clears
/// those >1,500 false corner findings, leaving only conservative modal-turn
/// findings kept by the proof.
#[test]
fn turned_45_setup2_short_stickout_clears_upright_box_corners() {
    let mut tool = ball_10(6.0, 32.0);
    tool.shank_len = 8.0;
    let hits = parallel5d_stock_shank_hits(
        (42.0, 22.0, 16.0),
        -0.5,
        [45.0, 0.0, 0.0],
        true,
        tool,
        Some(AB_TABLE_MCH),
    );
    assert!(
        hits.len() <= 60,
        "expected false upright-box corner findings cleared (was 1,615 before carried-solid re-read), got {}",
        hits.len()
    );
}

/// PR #9673 BLOCKER end-to-end: without a mounted canonical A/B-table or
/// lone-A machine (unstated machine or `tilthead.mch`), turning-move
/// convictions stay fail-closed in `GenerateOperation`.
#[test]
fn turned_45_setup2_without_canonical_machine_keeps_turning_hits() {
    let mut tool = ball_10(6.0, 32.0);
    tool.shank_len = 8.0;
    for machine in [None, Some(TILTHEAD_MCH)] {
        let hits = parallel5d_stock_shank_hits(
            (42.0, 22.0, 16.0),
            -0.5,
            [45.0, 0.0, 0.0],
            true,
            tool.clone(),
            machine,
        );
        assert!(
            hits.len() > 1000,
            "expected fail-closed turning hits without canonical machine ({machine:?}), got {}",
            hits.len()
        );
    }
}
