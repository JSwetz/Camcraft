//! #7782 end-to-end pinning laws for V2 2D Contour cleared material:
//! larger flat end mill, bullnose, ball nose, and carried earlier setups
//! (co-axial accepted; non-carried "Its own stock" and flipped setups
//! refused). Provenance: our own tests over a round pocket in a 40x40x8
//! block.

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, cached, floor_cuts, floor_pick, pocket_block, pocket_job, to_segment, wall_point};
use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, PatternKind};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::milling_cutter::{DiameterBasis, IndexableFacts};
use camcraft_app::tools::{ToolKind, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const V2_NOT_ROUGHED: &str = "V2 contour needs the wall roughed first";

fn to_the_wall(path: &Toolpath, z: f64) {
    let cuts = floor_cuts(path);
    assert!(!cuts.is_empty(), "must cut at Z{z}");
    let wall = |i: usize| (wall_point(POCKET_R, i, z), wall_point(POCKET_R, i + 1, z));
    let nearest = cuts
        .iter()
        .map(|&p| (0..FACETS).map(|i| to_segment(p, wall(i).0, wall(i).1)).fold(f64::INFINITY, f64::min))
        .fold(f64::INFINITY, f64::min);
    assert!(nearest >= 3.0 - 0.005, "gouge: {nearest}");
    for i in 0..FACETS {
        let w = wall_point(POCKET_R, i, z);
        let near = cuts.iter().map(|p| (p.0 - w.x).hypot(p.1 - w.y)).fold(f64::INFINITY, f64::min);
        assert!(near <= 3.0 + 0.01, "rest at {w:?}: {near}");
    }
}

/// #7782: a larger flat end mill (10 mm) roughing a round pocket clears the
/// wall for the 6 mm V2 2D Contour.
#[test]
fn v2_contour_reads_cleared_material_from_a_larger_flat_end_mill() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some("EM-1000-4FL"), pocket_block());
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("larger flat clears round pocket"));
    let path = cached(&world).expect("path");
    to_the_wall(&path, FLOOR);
}

/// Helper: pocket roughed by `rough_tool` down to `rough_bottom`, followed by
/// a 6 mm V2 2D Contour at `contour_bottom`.
fn pocket_with_depths(rough_tool: &str, rough_bottom: f64, contour_bottom: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    for name in [TOOL, rough_tool] {
        if camcraft_app::model::find_by_name(&world, name).is_none() {
            let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
            h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
        }
    }
    h.execute(&world, ImportModel::from_mesh("part", pocket_block()));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
    let src = floor_pick(&world);
    let mut rp = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, .. } = &mut rp {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(rough_bottom));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *stock_to_leave, *stepover) = (10.0, 0.2, 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Op0", rough_tool, src.clone(), rp).expect("rough"));
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate rough"));

    let mut cp = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut cp {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(contour_bottom), 10.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, src, cp).expect("contour"));
    (world, h)
}

/// #7782: a bullnose (BB-1000-R1, corner 1 mm) clears the wall at Z = FLOOR + 1
/// when it roughed down to FLOOR, and is refused at Z = FLOOR where its 1 mm
/// corner fillet leaves uncut material on the wall.
#[test]
fn v2_contour_reads_bullnose_above_corner_and_refuses_at_fillet() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    // Contour at FLOOR + 1.0 (dz = 1.0 >= corner 1.0): full radius cleared -> plans.
    let (world, mut h) = pocket_with_depths("BB-1000-R1", FLOOR, FLOOR + 1.0);
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("bullnose clears above corner"));
    assert!(cached(&world).is_some());

    // Contour at FLOOR (dz = 0.0 < corner 1.0): fillet left on wall -> refused.
    let (world, _h) = pocket_with_depths("BB-1000-R1", FLOOR, FLOOR);
    set_planner_choice(&world, true);
    let err = GenerateOperation::new(&world, OP).err().expect("bullnose fillet must be refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");
}

/// #7782: a ball nose (BN-0600, radius 3 mm) in a 3D Pocket is read by
/// `wall_passes` as `WallTool::Ball`, claims zero radius at its tip (Z = FLOOR),
/// and is read at full radius above `FLOOR + 3`.
#[test]
fn v2_contour_reads_ballnose_from_pocket3d_and_refuses_at_tip() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let build = |contour_bottom: f64| {
        let world = new_world();
        let mut h = History::default();
        for name in [TOOL, "BN-0600"] {
            let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
            h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
        }
        h.execute(&world, ImportModel::from_mesh("part", pocket_block()));
        let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
        let mut rp = operation::seed_params(OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, .. } = &mut rp {
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
            *retract_z = Some(Height::fixed(10.0));
            (*stepdown, *stock_to_leave, *stepover) = (10.0, 0.2, 2.0);
        }
        h.execute(&world, CreateOperation::new(&world, "Op0", "BN-0600", SrcRef::Entity("part".into()), rp).expect("rough"));
        h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate rough"));
        let src = floor_pick(&world);
        let mut cp = operation::seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut cp {
            (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(contour_bottom), 10.0);
            (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
        }
        h.execute(&world, CreateOperation::new(&world, OP, TOOL, src, cp).expect("contour"));
        world
    };

    // At Z = FLOOR (dz = 0.0): ball tip has zero horizontal radius -> no cuts clear inside the walls.
    let world = build(FLOOR);
    set_planner_choice(&world, true);
    let err = GenerateOperation::new(&world, OP).err().expect("ballnose tip must be refused").to_string();
    assert!(err.contains(V2_NOT_ROUGHED) && err.contains("no earlier operation clears inside the walls"), "{err}");

    // At Z = FLOOR + 3.0 (dz = 3.0 >= R): ball pass IS read at full radius (reaches finish stage,
    // not rejected as missing cuts).
    let world = build(FLOOR + 3.0);
    set_planner_choice(&world, true);
    if let Err(e) = GenerateOperation::new(&world, OP) {
        let msg = e.to_string();
        assert!(!msg.contains("no earlier operation clears inside the walls"), "ball pass was ignored: {msg}");
    }
}

/// Helper: two-setup job where Setup1 roughs the pocket and Setup2 runs the
/// V2 2D Contour, with configurable stock source and alignment on Setup2.
fn two_setup_job(source: StockSource, align: Option<Location>) -> (World, History) {
    setup_job(source, align, false)
}

/// [`two_setup_job`]; with `third`, Setup2 holds no operation and the contour
/// is in Setup3, made from Setup2 and carried from it.
fn setup_job(source: StockSource, align: Option<Location>, third: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", pocket_block()));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock1"));
    let src = floor_pick(&world);
    let mut rp = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, .. } = &mut rp {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *stock_to_leave, *stepover) = (5.0, 0.2, 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Op0", TOOL, src.clone(), rp).expect("rough"));
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate rough"));

    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if let Some(loc) = align {
        h.execute(&world, AlignPartToSetup::new(&world, "Setup2", Some(loc)).expect("align"));
    }
    if let Ok(cmd) = SetSetupStockSource::new(&world, "Setup2", source) {
        h.execute(&world, cmd);
    }
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock2"));
    if third {
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
        if let Ok(cmd) = SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious) {
            h.execute(&world, cmd);
        }
    }
    let mut cp = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut cp {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, src, cp).expect("contour"));
    (world, h)
}

/// #7782: an earlier setup's pass is read when Setup2 carries stock from
/// Setup1 with the same +Z axis (identity or 90-degree Z-turn), and refused
/// when Setup2 uses its own stock or flips upside down.
#[test]
fn v2_contour_reads_carried_coaxial_setup_and_refuses_own_or_flipped_setup() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");

    // 1. Carried co-axial setup (same hold, FromPrevious): plans cleanly.
    let (world, mut h) = two_setup_job(StockSource::FromPrevious, None);
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("carried co-axial setup clears"));
    to_the_wall(&cached(&world).expect("path"), FLOOR);

    // 2. Carried setup rotated 90 deg about +Z: still co-axial (+Z -> +Z) -> plans cleanly.
    let rot90z = Location {
        pos: Point3::new(0.0, 0.0, 0.0),
        rot: [0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2],
    };
    let (world, mut h) = two_setup_job(StockSource::FromPrevious, Some(rot90z));
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("carried 90-deg Z setup clears"));
    to_the_wall(&cached(&world).expect("path"), FLOOR);

    // 3. Own stock (not carried): Setup1's cuts are on another blank -> refused.
    let (world, _h) = two_setup_job(StockSource::Own, None);
    set_planner_choice(&world, true);
    let err = GenerateOperation::new(&world, OP).err().expect("own stock must refuse Setup1 cuts");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");

    // 4. Flipped upside down (180 deg about X): +Z -> -Z, not co-axial -> refused.
    let flip_x = Location { pos: Point3::new(0.0, 0.0, 8.0), rot: [1.0, 0.0, 0.0, 0.0] };
    let (world, _h) = two_setup_job(StockSource::FromPrevious, Some(flip_x));
    set_planner_choice(&world, true);
    let err = GenerateOperation::new(&world, OP).err().expect("flipped setup must be refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");
}

/// #7782: an indexable 10 mm EndMill with a 45-degree lead angle (7 mm tip,
/// APMX 1.5 mm) does not cut its stated diameter at the tip, so V2 contour at
/// the rough floor refuses it; the same job with a 90-degree cutter plans.
#[test]
fn v2_contour_refuses_lead_angle_below_90_and_plans_90_degree_indexable() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let build = |lead_angle_deg: f64, nominal_diameter: f64, diameter_basis: DiameterBasis| {
        let world = new_world();
        let mut h = History::default();
        let finish_tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, finish_tool).expect("finish tool"));
        let mut rough = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
        rough.kind = ToolKind::EndMill;
        rough.diameter = 10.0;
        rough.indexable = Some(IndexableFacts {
            nominal_diameter,
            max_diameter: 10.0,
            diameter_basis,
            lead_angle_deg: Some(lead_angle_deg),
            apmx: 1.5,
            max_ramp_angle_deg: None,
            insert_grade: None,
            body_material: None,
            occupied_seats: 2,
            engaged_edges_per_insert: 1,
        });
        h.execute(&world, AddTool::new(&world, "IDX-1000", rough).expect("indexable rough tool"));
        h.execute(&world, ImportModel::from_mesh("part", pocket_block()));
        let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
        let mut rp = operation::seed_params(OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, .. } = &mut rp {
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
            *retract_z = Some(Height::fixed(10.0));
            (*stepdown, *stock_to_leave, *stepover) = (1.5, 0.2, 2.0);
        }
        h.execute(&world, CreateOperation::new(&world, "Op0", "IDX-1000", SrcRef::Entity("part".into()), rp).expect("rough"));
        h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate rough"));
        let src = floor_pick(&world);
        let mut cp = operation::seed_params(OpType::Contour.ordinal());
        let rough_floor = FLOOR + 0.2;
        if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut cp {
            (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(rough_floor), 10.0);
            (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
        }
        h.execute(&world, CreateOperation::new(&world, OP, TOOL, src, cp).expect("contour"));
        (world, h)
    };

    // 45-degree lead angle (7 mm tip, 10 mm max): refused at rough floor.
    let (world, _h) = build(45.0, 7.0, DiameterBasis::Max);
    set_planner_choice(&world, true);
    let err = GenerateOperation::new(&world, OP).err().expect("45-degree lead angle must be refused");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");

    // 90-degree cutter (10 mm tip, 10 mm max): plans cleanly at rough floor.
    let (world, mut h) = build(90.0, 10.0, DiameterBasis::Nominal);
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("90-degree indexable cutter clears"));
    let path = cached(&world).expect("path");
    let rough_floor = FLOOR + 0.2;
    assert!(
        path.moves.iter().any(|m| m.kind == camcraft_app::cl::MoveKind::Feed && (m.to.z - rough_floor).abs() < 1e-6),
        "must cut at rough floor Z{rough_floor}"
    );
}

/// #8770: a setup with its own stock and no operation is on the way of the
/// stock. Setup3 is carried from its new block, which has no pocket.
#[test]
fn v2_contour_does_not_read_past_a_bare_setup_with_its_own_stock() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let rot90z = Location {
        pos: Point3::new(0.0, 0.0, 0.0),
        rot: [0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2],
    };
    let (world, _h) = setup_job(StockSource::Own, Some(rot90z), true);
    set_planner_choice(&world, true);
    let err = GenerateOperation::new(&world, OP).err().expect("Setup1 cuts are on the old block");
    assert!(err.to_string().contains(V2_NOT_ROUGHED), "{err}");
}

/// #9212: a roughing that copy 2 of the contour's pattern folder does not have
/// clears no wall. With the roughing in the folder too, the contour plans.
#[test]
fn v2_contour_in_a_folder_reads_only_a_roughing_that_each_copy_has() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 60.0 };
    let build = |members: &[&str]| {
        let (world, mut h) = pocket_job(Some(TOOL), pocket_block());
        let names = members.iter().map(|m| (*m).to_owned()).collect::<Vec<_>>();
        h.execute(&world, CreatePatternFolder::new(&world, &row, Default::default(), &names).expect("folder"));
        h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate rough"));
        set_planner_choice(&world, true);
        (world, h)
    };

    let (world, _h) = build(&[OP]);
    let err = GenerateOperation::new(&world, OP).err().expect("copy 2 is not roughed").to_string();
    assert!(err.contains("pattern folder"), "{err}");

    let (world, mut h) = build(&["Op0", OP]);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("each copy is roughed"));
    assert!(cached(&world).is_some());
}
