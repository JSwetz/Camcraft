//! #7778: V2 2D Contour comparison laws that read the stock that stays for
//! radial stock to leave, floor stock, holding tabs and the finish sequence.
//! Provenance: our own tests over the roughed round pocket of `planner_compare`.

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, pocket_block, wall_point};
use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::machining2d::{ContourFinish, Lead, Side, TAB_RIDE_LIFT};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const R_TOOL: f64 = 3.0;

fn floor_pick(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[2] > 0.5 && (fa.offset - FLOOR).abs() < 1e-6)
        .map(|fa| fa.id)
        .expect("the floor face");
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }])
}

/// The roughed round pocket with configurable roughing radial leave and floor
/// stock, plus one 2D Contour edited by `edit`.
fn setup_job(rough_leave: f64, rough_floor: f64, edit: impl Fn(&mut OpParams)) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", pocket_block()));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
    let src = floor_pick(&world);
    let mut rough = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, floor_stock, stepdown, stock_to_leave, stepover, .. } = &mut rough {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*floor_stock, *stepdown, *stock_to_leave, *stepover) = (rough_floor, 5.0, rough_leave, 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Op0", TOOL, src.clone(), rough).expect("rough"));
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate roughing"));

    let mut contour = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut contour {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    edit(&mut contour);
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, src, contour).expect("contour"));
    (world, h)
}

fn generate_both(rough_leave: f64, rough_floor: f64, edit: impl Fn(&mut OpParams) + Copy) -> ((World, Toolpath), (World, Toolpath)) {
    let run = |v2| {
        let (world, mut h) = setup_job(rough_leave, rough_floor, edit);
        set_planner_choice(&world, v2);
        h.execute(&world, GenerateOperation::new(&world, OP).unwrap_or_else(|e| panic!("V2 {v2}: {e}")));
        let e = model::find_by_name(&world, OP).expect("op");
        let path = model::toolpath_of(&world, &e).expect("path").path.clone();
        (world, path)
    };
    (run(false), run(true))
}

fn cuts_at_z(path: &Toolpath, z: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-6 && (m.from.z - z).abs() < 1e-6) {
        let Some(arc) = &m.arc else {
            out.push((m.to.x, m.to.y));
            continue;
        };
        let c = arc.center;
        let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
        let a1 = (m.to.y - c.y).atan2(m.to.x - c.x);
        let tau = std::f64::consts::TAU;
        let sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
        let r = (m.from.x - c.x).hypot(m.from.y - c.y);
        for k in 0..=120 {
            let a = a0 + sweep * f64::from(k) / 120.0;
            out.push((c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    out
}

/// #7778: radial stock to leave leaves exact radial stock on the wall on both
/// planners, with zero gouge cells in stock simulation and positive rest stock
/// remaining on the wall.
#[test]
fn v2_contour_stock_to_leave_leaves_exact_radial_stock_with_zero_gouge() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let leave = 0.2;
    let ((w1, p1), (w2, p2)) = generate_both(0.5, 0.0, |p| {
        if let OpParams::Contour { stock_to_leave, .. } = p {
            *stock_to_leave = leave;
        }
    });
    for (tag, world, path) in [("v1", &w1, &p1), ("v2", &w2, &p2)] {
        let deepest = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        let cuts = cuts_at_z(path, deepest);
        let max_r = cuts.iter().map(|q| q.0.hypot(q.1)).fold(0.0_f64, f64::max);
        let target = POCKET_R - R_TOOL - leave;
        assert!((max_r - target).abs() <= 0.015, "{tag}: max centre radius {max_r} vs {target}");
        let sim = simulate_document(world).expect("sim");
        assert_eq!(sim.dev.gouge_cells, 0, "{tag}: zero gouge cells");
        assert!(sim.dev.rest_cells > 0 && sim.dev.max_rest >= leave - 0.15, "{tag}: radial stock stays (max_rest={})", sim.dev.max_rest);
    }
}

/// #7778: floor stock raises the planned bottom Z by `floor_stock` on both
/// planners, leaving exact axial stock above the pocket floor with zero gouge.
#[test]
fn v2_contour_floor_stock_leaves_exact_axial_stock_above_floor() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let fstock = 0.5;
    let ((w1, p1), (w2, p2)) = generate_both(0.2, fstock, |p| {
        if let OpParams::Contour { floor_stock, .. } = p {
            *floor_stock = fstock;
        }
    });
    for (tag, world, path) in [("v1", &w1, &p1), ("v2", &w2, &p2)] {
        let min_z = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!((min_z - (FLOOR + fstock)).abs() <= 1e-6, "{tag}: min feed Z {min_z} vs {}", FLOOR + fstock);
        let sim = simulate_document(world).expect("sim");
        assert_eq!(sim.dev.gouge_cells, 0, "{tag}: zero gouge cells");
        assert!((sim.dev.max_rest - fstock).abs() <= 0.1, "{tag}: floor stock stays (max_rest={})", sim.dev.max_rest);
    }
}

/// #7778: holding tabs cut the whole ring at `tab_top`, ride over each tab
/// below `tab_top`, preserve uncut tab material on the wall, and produce zero
/// gouge cells in stock simulation on both planners.
#[test]
fn v2_contour_tabs_preserve_tab_stock_below_tab_top_with_zero_gouge() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let tab_h = 2.0;
    let tab_top = FLOOR + tab_h;
    let ((w1, p1), (w2, p2)) = generate_both(0.4, 0.0, |p| {
        if let OpParams::Contour { tab_count, tab_width, tab_height, .. } = p {
            (*tab_count, *tab_width, *tab_height) = (3, 4.0, tab_h);
        }
    });
    for (tag, world, path) in [("v1", &w1, &p1), ("v2", &w2, &p2)] {
        // Tab-top level is cut whole all round.
        let top = cuts_at_z(path, tab_top);
        assert!(!top.is_empty(), "{tag}: tab top level cut");
        // Ride moves appear at tab_top + TAB_RIDE_LIFT.
        let ride = cuts_at_z(path, tab_top + TAB_RIDE_LIFT);
        assert!(!ride.is_empty(), "{tag}: rides over tabs at Z{}", tab_top + TAB_RIDE_LIFT);
        // Bottom level leaves uncut tab bridges along the wall while cutting between them.
        let bot = cuts_at_z(path, FLOOR);
        let mut uncut = 0usize;
        let mut cut = 0usize;
        for i in 0..FACETS {
            let w = wall_point(POCKET_R, i, FLOOR);
            let near = bot.iter().map(|q| (q.0 - w.x).hypot(q.1 - w.y)).fold(f64::INFINITY, f64::min);
            if near > R_TOOL + 0.1 {
                uncut += 1;
            } else if near <= R_TOOL + 0.02 {
                cut += 1;
            }
        }
        assert!(uncut >= 8 && cut >= 30, "{tag}: tabs leave uncut bridges ({uncut}) and cut walls ({cut})");
        let sim = simulate_document(world).expect("sim");
        assert_eq!(sim.dev.gouge_cells, 0, "{tag}: zero gouge cells");
        assert!(sim.dev.rest_cells > 0 && sim.dev.max_rest >= 0.25, "{tag}: tab stock stays (max_rest={})", sim.dev.max_rest);
    }
}

/// #7778: the finish sequence plans rough, finishing and spring bands in order
/// with the finish feed override, removes all wall stock cleanly down to the
/// wall, and produces zero gouge cells on both planners.
#[test]
fn v2_contour_finish_sequence_removes_stock_in_band_order_with_zero_gouge() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let fin = ContourFinish { allowance: 0.3, passes: 2, spring_passes: 1 };
    let ((w1, p1), (w2, p2)) = generate_both(0.5, 0.0, |p| {
        if let OpParams::Contour { finish, finish_feed, feed, .. } = p {
            *feed = 600.0;
            *finish = Some(fin);
            *finish_feed = Some(300.0);
        }
    });
    for (tag, world, path) in [("v1", &w1, &p1), ("v2", &w2, &p2)] {
        let rough_r = path
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.feed == Some(600.0) && (m.to.z - FLOOR).abs() < 1e-6)
            .map(|m| m.to.x.hypot(m.to.y))
            .fold(0.0_f64, f64::max);
        let fin_r = path
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.feed == Some(300.0) && (m.to.z - FLOOR).abs() < 1e-6)
            .map(|m| m.to.x.hypot(m.to.y))
            .fold(0.0_f64, f64::max);
        assert!((rough_r - (POCKET_R - R_TOOL - 0.3)).abs() <= 0.02, "{tag}: rough band radius {rough_r}");
        assert!((fin_r - (POCKET_R - R_TOOL)).abs() <= 0.02, "{tag}: finish band radius {fin_r}");
        let sim = simulate_document(world).expect("sim");
        assert_eq!(sim.dev.gouge_cells, 0, "{tag}: zero gouge cells");
        assert!(sim.dev.max_rest <= 0.15, "{tag}: wall stock cleared (max_rest={})", sim.dev.max_rest);
    }
}
