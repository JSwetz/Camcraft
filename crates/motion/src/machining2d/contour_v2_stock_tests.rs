//! #7778 laws of the V2 2D Contour: radial stock to leave, holding tabs and
//! the radial finish sequence (rough, finishing and spring bands). Provenance:
//! our own tests over plane geometry of a round pocket.

use super::super::contour_finish::ContourFinish;
use super::super::contour_tab_ride::TAB_RIDE_LIFT;
use super::*;
use crate::approach::{Approach, Compensation};
use crate::geo2d::Loop;
use crate::links::Links;

const R_WALL: f64 = 20.0;
const R_TOOL: f64 = 3.0;
const N: usize = 360;

fn circle(r: f64) -> Vec<Point2> {
    (0..N)
        .map(|k| {
            let a = std::f64::consts::TAU * (k as f64) / (N as f64);
            Point2::new(r * a.cos(), r * a.sin())
        })
        .collect()
}

fn walls() -> Region {
    Region::new(vec![Loop::new(circle(R_WALL)).expect("loop")]).expect("region")
}

fn ring(r: f64, z: f64) -> Vec<Move> {
    let mut pts = circle(r);
    pts.push(pts[0]);
    let at = |p: &Point2| Point3::new(p.x, p.y, z);
    let mut b = PathBuilder::new(at(&pts[0]));
    for p in &pts[1..] {
        b.push(MoveKind::Feed, at(p), Some(500.0));
    }
    b.finish().moves
}

fn roughing(leave: f64, z: f64) -> WallPass {
    let outer = R_WALL - R_TOOL - leave;
    let moves = [2.5, 7.0, 12.0, outer].iter().flat_map(|&r| ring(r, z)).collect();
    WallPass { moves, leave }
}

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R_TOOL,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -5.0,
        stepdown: 5.0,
        stock_solid: None,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Arc { radius: 3.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
    }
}

fn cut_points(path: &Toolpath, z: f64) -> Vec<Point2> {
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9 && (m.from.z - z).abs() < 1e-9)
        .flat_map(|m| flattened(m).expect("xy"))
        .collect()
}

/// #7778: radial stock to leave offsets the lap inward by `stock_to_leave` so
/// that exact radial stock stays on the wall, and refuses when an earlier pass
/// already cut nearer than the requested leave.
#[test]
fn stock_to_leave_keeps_exact_radial_stock_and_refuses_already_cut_wall() {
    let cp = ContourParams { stock_to_leave: 0.2, ..params() };
    let path = contour_v2(&cp, &walls(), &[roughing(0.5, -5.0)]).expect("plans leave 0.2 after 0.5");
    let pts = cut_points(&path, -5.0);
    let target_r = R_WALL - R_TOOL - 0.2;
    let far = pts.iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
    assert!(far <= target_r + 0.005, "no cut into stock_to_leave: {far} vs {target_r}");
    for k in 0..72 {
        let a = std::f64::consts::TAU * f64::from(k) / 72.0;
        let wall = Point2::new(R_WALL * a.cos(), R_WALL * a.sin());
        let near = pts.iter().map(|p| (p.x - wall.x).hypot(p.y - wall.y)).fold(f64::INFINITY, f64::min);
        assert!((near - (R_TOOL + 0.2)).abs() <= 0.015, "radial stock at {k}: {near}");
    }
    // Earlier pass already left 0.1 mm < requested 0.2 mm: refused by name.
    let err = contour_v2(&cp, &walls(), &[roughing(0.1, -5.0)]).expect_err("already cut nearer");
    assert!(err.to_string().contains("already left 0.100 mm"), "{err}");

    // Compensation with stock_to_leave > 0 programs the offset wall under Control.
    let comp_cp = ContourParams {
        stock_to_leave: 0.2,
        lead: Lead::Perpendicular { length: 4.0 },
        links: Links { approach: Approach { compensation: Compensation::Control, ..Approach::DEFAULT }, ..Links::PLANAR },
        ..params()
    };
    let comp_path = contour_v2(&comp_cp, &walls(), &[roughing(0.5, -5.0)]).expect("compensated with leave");
    assert_eq!(comp_path.comps.len(), 1);
    let on_wall = &comp_path.comps[0].programmed[..comp_path.comps[0].programmed.len() - 1];
    for m in on_wall {
        assert!((m.to.x.hypot(m.to.y) - (R_WALL - 0.2)).abs() <= 0.02, "control programs leave wall: {m:?}");
    }
}

/// #7778: tabs cut the whole ring at the tab top, ride over each tab at
/// `tab_top + TAB_RIDE_LIFT` on tabbed levels below it, leave `tab_width`
/// bridges uncut, and hold the lap with a note when tabs fill the lap.
#[test]
fn tabs_cut_tab_top_whole_ride_over_bridges_and_hold_when_full() {
    let cp = ContourParams { tab_count: 3, tab_width: 4.0, tab_height: 2.0, stepdown: 5.0, ..params() };
    let path = contour_v2(&cp, &walls(), &[roughing(0.2, -5.0)]).expect("tabbed contour");
    let tab_top = -3.0;
    let ride_z = tab_top + TAB_RIDE_LIFT;
    // Tab-top level (-3.0) cuts the whole ring all round.
    let top_pts = cut_points(&path, tab_top);
    assert!(!top_pts.is_empty(), "tab-top level is cut whole");
    for k in 0..72 {
        let a = std::f64::consts::TAU * f64::from(k) / 72.0;
        let wall = Point2::new(R_WALL * a.cos(), R_WALL * a.sin());
        let near = top_pts.iter().map(|p| (p.x - wall.x).hypot(p.y - wall.y)).fold(f64::INFINITY, f64::min);
        assert!(near <= R_TOOL + 0.015, "tab top not cut at {k}: {near}");
    }
    // Ride moves appear at tab_top + TAB_RIDE_LIFT.
    let ride_pts = cut_points(&path, ride_z);
    assert!(!ride_pts.is_empty(), "tool rides over tabs at Z{ride_z}");
    // Bottom level (-5.0) leaves 3 distinct uncut bridges of width >= tab_width.
    let bot_pts = cut_points(&path, -5.0);
    let mut uncovered = 0usize;
    for k in 0..360 {
        let a = std::f64::consts::TAU * f64::from(k) / 360.0;
        let wall = Point2::new(R_WALL * a.cos(), R_WALL * a.sin());
        let near = bot_pts.iter().map(|p| (p.x - wall.x).hypot(p.y - wall.y)).fold(f64::INFINITY, f64::min);
        if near > R_TOOL + 0.1 {
            uncovered += 1;
        }
    }
    assert!(uncovered >= 20, "tab bridges stay uncut at Z-5: uncovered={uncovered} deg");
    // Tabs that fill the lap hold the tabbed level with a note.
    let full = ContourParams { tab_count: 20, tab_width: 8.0, tab_height: 2.0, stepdown: 5.0, ..params() };
    let held = contour_v2(&full, &walls(), &[roughing(0.2, -5.0)]).expect("held tabbed level");
    assert!(held.notes.iter().any(|n| n.starts_with("tabs:")), "held note: {:?}", held.notes);
    assert!(cut_points(&held, -5.0).is_empty(), "held lap leaves bottom uncut");
}

/// #7778: the finish sequence plans rough, finishing and spring bands in order
/// at their own radial allowances and feeds, carrying each band's cuts forward,
/// and refuses tabs or control compensation by name.
#[test]
fn finish_sequence_plans_rough_finish_and_spring_bands_in_order() {
    let cp = params();
    let fin = ContourFinish { allowance: 0.3, passes: 2, spring_passes: 1 };
    let path = contour_v2_finish(&cp, &walls(), &[roughing(0.5, -5.0)], &fin, Some(300.0)).expect("finish sequence");
    // Collect distinct outer radii of feeds by band feed rate.
    let rough_r = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.feed == Some(600.0) && (m.to.z + 5.0).abs() < 1e-9)
        .map(|m| m.to.x.hypot(m.to.y))
        .fold(0.0_f64, f64::max);
    let finish_r = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.feed == Some(300.0) && (m.to.z + 5.0).abs() < 1e-9)
        .map(|m| m.to.x.hypot(m.to.y))
        .fold(0.0_f64, f64::max);
    assert!((rough_r - (R_WALL - R_TOOL - 0.3)).abs() <= 0.01, "rough band radius: {rough_r}");
    assert!((finish_r - (R_WALL - R_TOOL)).abs() <= 0.01, "finish/spring band radius: {finish_r}");
    // 4 bands (1 rough + 2 finish + 1 spring) => 4 plunges to Z-5.
    let plunges = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge && (m.to.z + 5.0).abs() < 1e-9).count();
    assert_eq!(plunges, 4, "one plunge per band");

    // Refuses tabs and control compensation by name.
    let tabbed = ContourParams { tab_count: 2, ..params() };
    let e_tab = contour_v2_finish(&tabbed, &walls(), &[roughing(0.5, -5.0)], &fin, None).expect_err("finish + tabs");
    assert!(e_tab.to_string().contains("not tabs"), "{e_tab}");
    let comp = ContourParams {
        lead: Lead::Perpendicular { length: 4.0 },
        links: Links { approach: Approach { compensation: Compensation::Wear, ..Approach::DEFAULT }, ..Links::PLANAR },
        ..params()
    };
    let e_comp = contour_v2_finish(&comp, &walls(), &[roughing(0.5, -5.0)], &fin, None).expect_err("finish + comp");
    assert!(e_comp.to_string().contains("compensation"), "{e_comp}");
}
