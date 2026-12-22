//! #7780: V2 2D Contour sources, Boundary settings and 'Do not touch' items,
//! against the old planner on roughed round pockets and DXF sketches.
//! Provenance: our own tests over plane geometry and ASCII DXF fixtures.

use std::path::PathBuf;

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, floor_cuts, pocket_block, pocket_job, to_segment, wall_point};
use camcraft_app::commands::{
    AddTool, CreateOperation, DxfOptions, EditOperationParams, GenerateOperation, History, ImportDxf, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::geometry::feature::{self, FaceKind};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{
    self, AreaControls, BoundaryMode, BoundaryShape, ChainSide, DoNotTouch, ExtraBoundary, FeatureSel, GeoSel, Height,
    OpParams, OpType, OpenBoundary, SrcRef,
};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn dxf_temp(tag: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-7780-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join(format!("{tag}.dxf"));
    std::fs::write(&path, text).expect("write dxf");
    path
}

/// #7780: closed inside DXF sketch walls plan on both V1 and V2 with zero
/// gouge and zero rest when roughed first; open sketch chains and outside
/// sketch chains are refused by name on V2.
#[test]
fn v2_contour_plans_closed_inside_dxf_sketch_and_refuses_open_or_outside() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
               0\nCIRCLE\n8\npocket\n10\n0\n20\n0\n40\n15\n\
               0\nLINE\n8\nopen\n10\n-10\n20\n0\n11\n10\n21\n0\n\
               0\nENDSEC\n0\nEOF\n";
    let path = dxf_temp("sketch", dxf);
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
    h.execute(&world, ImportDxf::new(&world, None, &path, &DxfOptions::default()).expect("import dxf"));
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));

    let sketch_name = model::named_entities(&world)
        .into_iter()
        .map(|(n, _)| n)
        .find(|n| n != "Stock" && n != TOOL)
        .expect("sketch entity");
    let pocket_src = SrcRef::Selection(vec![GeoSel { entity: sketch_name.clone(), feature: FeatureSel::SketchLayer("pocket".into()) }]);
    let open_src = SrcRef::Selection(vec![GeoSel { entity: sketch_name, feature: FeatureSel::SketchLayer("open".into()) }]);

    // Rough the closed round sketch with a 2D Pocket leaving 0.2 on the wall.
    let mut rough = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, .. } = &mut rough {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *stock_to_leave, *stepover) = (5.0, 0.2, 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Op0", TOOL, pocket_src.clone(), rough).expect("rough"));
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate rough"));

    let mut cp = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut cp {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, pocket_src, cp).expect("contour"));
    let e = model::find_by_name(&world, OP).expect("op");
    let base = model::operation_of(&world, &e).expect("operation");

    set_planner_choice(&world, false);
    assert!(operation::generate(&world, &base, OP).is_ok(), "v1 plans closed inside sketch");

    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 plans closed inside sketch"));
    let v2_path = model::toolpath_of(&world, &e).expect("cached").path.clone();
    let cuts = floor_cuts(&v2_path);
    assert!(!cuts.is_empty(), "v2 cuts the sketch circle");
    let (min_x, max_x) = cuts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
    let (min_y, max_y) = cuts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    let (cx, cy) = (0.5 * (min_x + max_x), 0.5 * (min_y + max_y));
    let max_r = cuts.iter().map(|p| (p.0 - cx).hypot(p.1 - cy)).fold(0.0_f64, f64::max);
    assert!(max_r <= POCKET_R - 3.0 + 0.005, "no gouge on sketch wall: {max_r}");
    let sim = simulate_document(&world).expect("sim");
    assert_eq!(sim.dev.gouge_cells, 0, "zero gouge cells in stock sim");

    // Outside sketch chain is refused by name on V2.
    let mut outside = base.clone();
    if let OpParams::Contour { side, .. } = &mut outside.params {
        *side = Side::Outside;
    }
    let Err(why) = operation::generate(&world, &outside, OP) else { panic!("outside sketch must be refused on V2") };
    assert!(why.to_string().contains("outside contour"), "{why}");

    // Open sketch chain is refused by name on V2.
    let mut open = base;
    open.src = open_src;
    let Err(why) = operation::generate(&world, &open, OP) else { panic!("open sketch chain must be refused on V2") };
    assert!(why.to_string().contains("open chains"), "{why}");
}

/// #7780: closed-region Boundary settings (offset, containment) plan on both
/// V1 and V2 with zero gouge; an open boundary is refused by name on V2.
#[test]
fn v2_contour_plans_boundary_offset_and_refuses_open_boundary() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (w_ref, _) = pocket_job(None, pocket_block());
    let base_e = model::find_by_name(&w_ref, OP).expect("op");
    let base = model::operation_of(&w_ref, &base_e).expect("operation");
    let part_e = model::find_by_name(&w_ref, "part").expect("part");
    let part_mesh = camcraft_app::geometry::Mesh::from_facets(model::facets_of(&w_ref, &part_e).expect("facets").to_vec());

    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, camcraft_app::commands::ImportModel::from_mesh("part", part_mesh));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));

    let offset_area = AreaControls { offset: -2.0, ..AreaControls::default() };
    let mut rough = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, .. } = &mut rough {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *stock_to_leave, *stepover) = (5.0, 0.2, 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Op0", TOOL, base.src.clone(), rough.clone()).expect("rough"));
    h.execute(&world, EditOperationParams::with_area(&world, "Op0", rough, offset_area.clone()).expect("area"));
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("gen rough"));

    h.execute(&world, CreateOperation::new(&world, OP, TOOL, base.src.clone(), base.params.clone()).expect("contour"));
    h.execute(&world, EditOperationParams::with_area(&world, OP, base.params.clone(), offset_area).expect("area"));

    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    set_planner_choice(&world, false);
    assert!(operation::generate(&world, &op, OP).is_ok(), "v1 plans offset contour");

    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 plans offset contour"));
    let v2_path = model::toolpath_of(&world, &e).expect("path").path.clone();
    let cuts = floor_cuts(&v2_path);
    let target_r = POCKET_R - 2.0;
    let max_r = cuts.iter().map(|p| p.0.hypot(p.1)).fold(0.0_f64, f64::max);
    assert!(max_r <= target_r - 3.0 + 0.005, "stays inside offset wall R={target_r}: {max_r}");
    let sim = simulate_document(&world).expect("sim");
    assert_eq!(sim.dev.gouge_cells, 0, "zero gouge cells");

    // Open boundary is refused by name on V2.
    let part_ent = model::find_by_name(&world, "part").expect("part");
    let feats = model::features_of(&world, &part_ent).expect("features");
    let chain_id = feature::chains(&feats)
        .into_iter()
        .find(|c| {
            let pts = feature::chain_points(&feats, c);
            pts.len() >= 2 && pts.iter().all(|p| (p[2] - 8.0).abs() < 1e-3)
        })
        .expect("horizontal top chain")
        .id;
    let mut open_op = op.clone();
    open_op.area = AreaControls {
        open: Some(OpenBoundary {
            picks: vec![GeoSel { entity: "part".into(), feature: FeatureSel::Chain(chain_id) }],
            side: ChainSide::Inside,
        }),
        ..AreaControls::default()
    };
    let Err(why) = operation::generate(&world, &open_op, OP) else { panic!("open boundary must be refused on V2") };
    assert!(why.to_string().contains("open boundary"), "{why}");

    // A Limit boundary that encloses the whole pocket plans cleanly on V2.
    let mut lim_ok = op.clone();
    lim_ok.area.extra.push(ExtraBoundary { mode: BoundaryMode::Limit, shape: BoundaryShape::Silhouette });
    if let Err(e) = operation::generate(&world, &lim_ok, OP) {
        panic!("V2 plans Limit enclosing the whole ring: {e}");
    }

    // A Limit boundary that cuts a ring open is refused by name on V2.
    let mut lim_cut = op;
    lim_cut.area.extra.push(ExtraBoundary { mode: BoundaryMode::Limit, shape: BoundaryShape::Stock });
    let Err(why) = operation::generate(&world, &lim_cut, OP) else {
        panic!("Limit cutting a ring open must be refused on V2");
    };
    assert!(why.to_string().contains("open chains"), "{why}");
}

fn outer_wall_face(world: &World) -> GeoSel {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[0] > 0.9 && (fa.offset - 20.0).abs() < 1e-3)
        .map(|fa| fa.id)
        .expect("outer +X face at x=20");
    GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }
}

fn pocket_wall_face(world: &World) -> GeoSel {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[0] > 0.9 && (fa.offset + POCKET_R).abs() < 0.5)
        .or_else(|| f.faces.iter().find(|fa| !matches!(fa.kind, FaceKind::Planar)))
        .map(|fa| fa.id)
        .expect("pocket wall face");
    GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }
}

/// #7780: 'Do not touch' plans cleanly on V2 when clear of the pocket (zero
/// live_avoid_problems, zero gouge cells) and refuses by item name when the
/// protected face blocks the contour lap.
#[test]
fn v2_contour_plans_clear_do_not_touch_and_refuses_blocking_item() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some(TOOL), pocket_block());
    let outer = outer_wall_face(&world);
    let dnt_far = DoNotTouch { picks: vec![outer], clearance: 1.0 };
    h.execute(&world, camcraft_app::commands::SetOperationDoNotTouch::new(&world, OP, dnt_far).expect("dnt"));

    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 plans clear Do not touch"));
    let e = model::find_by_name(&world, OP).expect("op");
    let path = model::toolpath_of(&world, &e).expect("path").path.clone();
    let cuts = floor_cuts(&path);
    let wall = |i: usize| (wall_point(POCKET_R, i, FLOOR), wall_point(POCKET_R, i + 1, FLOOR));
    let nearest = cuts.iter().map(|&p| (0..FACETS).map(|i| to_segment(p, wall(i).0, wall(i).1)).fold(f64::INFINITY, f64::min)).fold(f64::INFINITY, f64::min);
    assert!(nearest >= 3.0 - 0.005, "no gouge: {nearest}");
    assert!(operation::avoid::live_avoid_problems(&world).is_empty(), "zero live Do not touch problems");
    let sim = simulate_document(&world).expect("sim");
    assert_eq!(sim.dev.gouge_cells, 0, "zero gouge cells");

    // Protecting the pocket wall itself blocks the lap: refused by item name on V2.
    let mut op = model::operation_of(&world, &e).expect("op");
    op.area.do_not_touch = DoNotTouch { picks: vec![pocket_wall_face(&world)], clearance: 1.0 };
    let Err(why) = operation::generate(&world, &op, OP) else { panic!("blocking Do not touch must be refused on V2") };
    assert!(why.to_string().contains("Do not touch"), "{why}");
}

/// #7780: whole-model, stock, and open-chain sources plan on V1 and stay
/// refused by name on V2 with recorded reasons.
#[test]
fn whole_model_stock_and_open_chain_sources_plan_on_v1_and_refuse_on_v2() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(Some(TOOL), pocket_block());
    let e = model::find_by_name(&world, OP).expect("op");
    let base = model::operation_of(&world, &e).expect("op");

    for (label, src) in [("whole model", SrcRef::Entity("part".into())), ("stock", SrcRef::Stock)] {
        let mut op = base.clone();
        op.src = src;
        if let OpParams::Contour { side, .. } = &mut op.params {
            *side = Side::Auto;
        }
        set_planner_choice(&world, false);
        assert!(operation::generate(&world, &op, OP).is_ok(), "{label}: v1 plans it");
        set_planner_choice(&world, true);
        let Err(why) = operation::generate(&world, &op, OP) else { panic!("{label}: V2 must refuse by name") };
        let text = why.to_string();
        assert!(text.contains("not a whole model") && text.contains("DEBUGGING V2 PATHS"), "{label}: {text}");
    }
}

fn shifted_block(dx: f64) -> camcraft_app::geometry::Mesh {
    let tris = pocket_block()
        .facets
        .iter()
        .map(|t| {
            let mv = |p: Point3| Point3::new(p.x + dx, p.y, p.z);
            camcraft_app::geometry::Triangle::new(mv(t.a), mv(t.b), mv(t.c))
        })
        .collect();
    camcraft_app::geometry::Mesh::from_facets(tris)
}

fn face_at_z(world: &World, entity: &str, z: f64) -> GeoSel {
    let e = model::find_by_name(world, entity).expect("entity");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[2].abs() > 0.5 && (fa.offset.abs() - z.abs()).abs() < 1e-3)
        .map(|fa| fa.id)
        .expect("planar face at z");
    GeoSel { entity: entity.into(), feature: FeatureSel::Face(id) }
}

/// #7780: a Limit boundary enclosing only one of two selected rings excludes
/// the outside ring on V2 so the toolpath stays strictly inside the Limit.
#[test]
fn v2_contour_limit_boundary_excludes_ring_outside_limit() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, camcraft_app::commands::ImportModel::from_mesh("left", shifted_block(-25.0)));
    h.execute(&world, camcraft_app::commands::ImportModel::from_mesh("right", shifted_block(25.0)));
    let at = Location { pos: Point3::new(-45.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 90.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));

    let both_floors = SrcRef::Selection(vec![face_at_z(&world, "left", FLOOR), face_at_z(&world, "right", FLOOR)]);
    let mut rough = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, .. } = &mut rough {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *stock_to_leave, *stepover) = (5.0, 0.2, 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Op0", TOOL, both_floors.clone(), rough).expect("rough"));
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("gen rough"));

    let mut cp = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut cp {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    let left_limit = AreaControls {
        extra: vec![ExtraBoundary { mode: BoundaryMode::Limit, shape: BoundaryShape::Picks(vec![face_at_z(&world, "left", 0.0)]) }],
        ..AreaControls::default()
    };
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, both_floors, cp.clone()).expect("contour"));
    h.execute(&world, EditOperationParams::with_area(&world, OP, cp, left_limit).expect("area"));

    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 plans limited contour"));
    let e = model::find_by_name(&world, OP).expect("op");
    let cuts = floor_cuts(&model::toolpath_of(&world, &e).expect("path").path);
    assert!(!cuts.is_empty(), "left ring is cut");
    assert!(cuts.iter().all(|&(x, _)| x < -5.0), "Limit excludes the right ring: max x = {:?}", cuts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max));
}

/// #7780: nested closed DXF sketch chains (R15 and R5, tool 6 mm, Side::Inside)
/// are refused by name on V2 because one Region would turn the inner chain into
/// a hole and cut it on its outside.
#[test]
fn v2_contour_refuses_nested_closed_dxf_sketch_chains() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
               0\nCIRCLE\n8\nnested\n10\n0\n20\n0\n40\n15\n\
               0\nCIRCLE\n8\nnested\n10\n0\n20\n0\n40\n5\n\
               0\nENDSEC\n0\nEOF\n";
    let path = dxf_temp("nested", dxf);
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
    h.execute(&world, ImportDxf::new(&world, None, &path, &DxfOptions::default()).expect("import dxf"));
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));

    let sketch_name = model::named_entities(&world)
        .into_iter()
        .map(|(n, _)| n)
        .find(|n| n != "Stock" && n != TOOL)
        .expect("sketch entity");
    let src = SrcRef::Selection(vec![GeoSel { entity: sketch_name, feature: FeatureSel::SketchLayer("nested".into()) }]);
    let mut cp = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut cp {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, src, cp).expect("contour"));
    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");

    set_planner_choice(&world, true);
    let Err(why) = operation::generate(&world, &op, OP) else {
        panic!("nested closed sketch chains must be refused on V2");
    };
    let text = why.to_string();
    assert!(text.contains("nest or overlap") && text.contains("DEBUGGING V2 PATHS"), "{text}");
}
