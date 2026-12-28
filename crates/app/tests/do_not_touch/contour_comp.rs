//! #9442: 2D Contour with Control or Wear compensation and a "Do not touch"
//! item over a rapid link must shift compensation span indexes when the link
//! expands into multiple moves.
//! Provenance: our own integration pin for #9442; no vendor material consulted.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetOperationDoNotTouch,
    SetStock, TagFixture,
};
use camcraft_app::geometry::{cube, feature, Point3};
use camcraft_app::links::{Approach, Compensation, Link, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::post::{cnc, engine};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

const OP: &str = "Contour1";

fn post_text(stem: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../assets/posts/{stem}.cps"));
    std::fs::read_to_string(path).expect("post script")
}

fn top_face_pick(entity: &str, lo: Point3, hi: Point3) -> GeoSel {
    let mesh = cube(lo, hi);
    let faces = feature::features_of_facets(&mesh.facets).faces;
    let top = faces
        .iter()
        .find(|f| {
            f.facets.iter().all(|&i| {
                let t = mesh.facets[i as usize];
                (t.a.z - hi.z).abs() < 1e-6
                    && (t.b.z - hi.z).abs() < 1e-6
                    && (t.c.z - hi.z).abs() < 1e-6
            })
        })
        .expect("top face");
    GeoSel { entity: entity.into(), feature: FeatureSel::Face(top.id) }
}

fn build_job(comp: Compensation, with_fixture: bool) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();

    let stock = SetStock::new(
        &world,
        StockShape::Box { dx: 100.0, dy: 100.0, dz: 5.0 },
        Default::default(),
    )
    .expect("box stock");
    h.execute(&world, stock);

    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("EM-0600-4FL");
    h.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));

    let a_lo = Point3::new(-30.0, -10.0, 0.0);
    let a_hi = Point3::new(-10.0, 10.0, 5.0);
    let b_lo = Point3::new(10.0, -10.0, 0.0);
    let b_hi = Point3::new(30.0, 10.0, 5.0);
    h.execute(&world, ImportModel::from_mesh("part_a", cube(a_lo, a_hi)));
    h.execute(&world, ImportModel::from_mesh("part_b", cube(b_lo, b_hi)));

    let top_picks = vec![
        top_face_pick("part_a", a_lo, a_hi),
        top_face_pick("part_b", b_lo, b_hi),
    ];

    let params = OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Perpendicular { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Clearance,
            pass: Link::Retract,
            approach: Approach { compensation: comp, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };

    let create = CreateOperation::new(
        &world,
        OP,
        "EM-0600-4FL",
        SrcRef::Selection(top_picks),
        params,
    )
    .expect("create contour");
    h.execute(&world, create);

    if with_fixture {
        let f_lo = Point3::new(-2.0, -25.0, 6.0);
        let f_hi = Point3::new(2.0, -17.0, 12.0);
        let f_mesh = cube(f_lo, f_hi);
        let f_faces = feature::features_of_facets(&f_mesh.facets).faces;
        h.execute(&world, ImportModel::from_mesh("fixture", f_mesh));
        h.execute(&world, TagFixture::new(&world, "fixture", None).expect("tag fixture"));
        let picks: Vec<GeoSel> = f_faces
            .iter()
            .map(|f| GeoSel { entity: "fixture".into(), feature: FeatureSel::Face(f.id) })
            .collect();
        let dnt = DoNotTouch { clearance: 1.0, picks };
        h.execute(
            &world,
            SetOperationDoNotTouch::new(&world, OP, dnt).expect("set do not touch"),
        );
    }

    h.execute(&world, GenerateOperation::new(&world, OP).expect("generate"));
    world
}

#[test]
fn contour_control_and_wear_comp_spans_shift_after_elevated_avoid_links() {
    for comp in [Compensation::Control, Compensation::Wear] {
        let plain = build_job(comp, false);
        let plain_op = model::find_by_name(&plain, OP).expect("plain op");
        let plain_cache = model::toolpath_of(&plain, &plain_op).expect("plain cache");
        assert!(plain_cache.warnings.is_empty(), "{comp:?} plain warnings: {:?}", plain_cache.warnings);
        assert_eq!(plain_cache.path.comps.len(), 4, "{comp:?} plain spans");

        let world = build_job(comp, true);
        let op = model::find_by_name(&world, OP).expect("op");
        let cache = model::toolpath_of(&world, &op).expect("cache");
        assert!(cache.warnings.is_empty(), "{comp:?} warnings: {:?}", cache.warnings);

        let path = &cache.path;
        assert_eq!(plain_cache.path.moves.len(), 60, "{comp:?}: baseline move count");
        assert_eq!(path.moves.len(), 64, "{comp:?}: fixture elevates two rapid links (+4 moves)");
        assert_eq!(path.comps.len(), 4, "{comp:?}: four comp spans expected");
        let spans: Vec<(usize, usize)> = path.comps.iter().map(|c| (c.first, c.last)).collect();
        assert_eq!(spans, vec![(3, 13), (20, 30), (35, 45), (52, 62)], "{comp:?}: shifted spans");

        for (i, span) in path.comps.iter().enumerate() {
            assert_eq!(span.wear, comp == Compensation::Wear, "{comp:?} span {i} wear flag");
            assert!(
                span.is_sane(&path.moves),
                "{comp:?} span {i} ({}..={}) is not sane on {}-move path",
                span.first,
                span.last,
                path.moves.len()
            );
            let engage = &path.moves[span.first];
            let cancel = &path.moves[span.last];
            assert_eq!(engage.kind, MoveKind::Feed, "{comp:?} span {i} must start on lead-in feed");
            assert_eq!(cancel.kind, MoveKind::Feed, "{comp:?} span {i} must end on lead-out feed");
            assert!(engage.arc.is_none(), "{comp:?} span {i} lead-in must be linear");
            assert!(cancel.arc.is_none(), "{comp:?} span {i} lead-out must be linear");
        }

        let stream = cnc::serialize(&posting::stream_records(&world).expect("records"));
        let out = engine::run(&post_text("fanuc"), &posting::machine_value(&world), &stream)
            .expect("fanuc post run");
        assert!(out.warnings.is_empty(), "{comp:?} post warnings: {:?}", out.warnings);

        let g41 = out.program.matches("G01 G41 ").count();
        let g42 = out.program.matches("G01 G42 ").count();
        let g40 = out.program.matches("G01 G40 ").count();
        assert_eq!(g41 + g42, 4, "{comp:?}: one G01 G41/G42 per span:\n{}", out.program);
        assert_eq!(g40, 4, "{comp:?}: one G01 G40 per span:\n{}", out.program);
        assert_eq!(
            out.program.matches("G41").count() + out.program.matches("G42").count(),
            4,
            "{comp:?}: G41/G42 must appear only on the four lead-in moves:\n{}",
            out.program
        );

        let mut nc = std::env::temp_dir();
        nc.push(format!("camcraft_issue_9442_{comp:?}_{}.nc", std::process::id()));
        let posted = posting::post_setup(&world, &nc).expect("post_setup must succeed");
        assert_eq!(posted.program, out.program);
        let _ = std::fs::remove_file(&nc);
    }
}
