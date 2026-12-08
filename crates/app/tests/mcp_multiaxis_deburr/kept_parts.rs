//! #5823: Multi-Axis Deburr judges other kept parts with the solid law
//! instead of refusing any second part.
//!
//! Case A (`drawn`): the brick with the picked corner already chamfered
//! 1.0 mm wide. The posed chamfer mill clears it during generation,
//! verification and live post re-judge.
//!
//! Case B (`riser`): a 0.5 mm cube placed 30 mm up the middle cut move's
//! posed axis from the tip and 3.5 mm to its side (inside the Ø8 shank,
//! missed if read upright). Generation convicts the shank hit and post
//! refuses by name, both when present at generation and when added after
//! caching.

use super::*;
use std::f64::consts::FRAC_1_SQRT_2;

fn write_stl(path: &std::path::Path, solid: &str, tris: &[[Point3; 3]]) {
    let mut s = format!("solid {solid}\n");
    for tri in tris {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in tri {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str(&format!("endsolid {solid}\n"));
    std::fs::write(path, s).expect("write stl");
}

/// Brick X -20..20, Y -20..20, Z 0..10 with the (+20, +20) vertical
/// corner chamfered 1.0 mm wide.
fn import_drawn(c: &mut Client, dir: &std::path::Path) {
    let c0 = 20.0 - FRAC_1_SQRT_2;
    let ring = [
        (-20.0, -20.0),
        (20.0, -20.0),
        (20.0, c0),
        (c0, 20.0),
        (-20.0, 20.0),
    ];
    let pt = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut tris = Vec::new();
    for i in 1..(ring.len() - 1) {
        tris.push([pt(ring[0], 0.0), pt(ring[i + 1], 0.0), pt(ring[i], 0.0)]);
        tris.push([pt(ring[0], 10.0), pt(ring[i], 10.0), pt(ring[i + 1], 10.0)]);
    }
    for i in 0..ring.len() {
        let j = (i + 1) % ring.len();
        let (bi, bj) = (pt(ring[i], 0.0), pt(ring[j], 0.0));
        let (ti, tj) = (pt(ring[i], 10.0), pt(ring[j], 10.0));
        tris.push([bi, bj, tj]);
        tris.push([bi, tj, ti]);
    }
    let path = dir.join("drawn.stl");
    write_stl(&path, "drawn", &tris);
    c.ok("import_model", json!({ "name": "drawn", "path": path.display().to_string() }));
}

/// Read the midpoint tip and posed tool axis of the first tilted cut move
/// of `M1` on the clear source job.
fn tilted_cut_pose(c: &mut Client, dir: &std::path::Path) -> (Point3, [f64; 3]) {
    use camcraft_app::{cl::MoveKind, commands, model, project, world};
    let saved = dir.join("pose_probe.camcraft");
    c.ok("save_project", json!({ "path": saved.display().to_string() }));
    let w = world::new_world();
    project::load(&w, &saved).expect("load probe project");
    let mut history = commands::History::default();
    history.execute(&w, commands::GenerateOperation::new(&w, "M1").expect("generate probe"));
    let e = model::find_by_name(&w, "M1").expect("M1");
    let tp = model::toolpath_of(&w, &e).expect("M1 toolpath");
    let m = tp
        .path
        .moves
        .iter()
        .find(|m| m.kind != MoveKind::Rapid && m.axis.is_some_and(|a| a[2] < 0.99))
        .expect("a tilted cutting move on the vertical corner");
    let mid = Point3::new(
        0.5 * (m.from.x + m.to.x),
        0.5 * (m.from.y + m.to.y),
        0.5 * (m.from.z + m.to.z),
    );
    (mid, m.axis.expect("tilted axis"))
}

/// A 0.5 mm cube placed 30 mm up `axis` from `tip` and 3.5 mm to its side,
/// square to `axis` and level: inside the Ø8 shank, above the 10 mm flutes,
/// below the holder, and missed if the move were read upright.
fn import_riser(c: &mut Client, dir: &std::path::Path, tip: Point3, axis: [f64; 3]) {
    let horiz = axis[0].hypot(axis[1]);
    assert!(horiz > 0.1, "cut move must be tilted: {axis:?}");
    let side = [axis[1] / horiz, -axis[0] / horiz, 0.0];
    let center = Point3::new(
        tip.x + 30.0 * axis[0] + 3.5 * side[0],
        tip.y + 30.0 * axis[1] + 3.5 * side[1],
        tip.z + 30.0 * axis[2] + 3.5 * side[2],
    );
    // Upright shank radius is 4.0 mm; riser sits well outside it in XY.
    assert!(
        (center.x - tip.x).hypot(center.y - tip.y) > 10.0,
        "riser must miss the upright shank: tip={tip:?} center={center:?}"
    );
    let mesh = cube(
        Point3::new(center.x - 0.25, center.y - 0.25, center.z - 0.25),
        Point3::new(center.x + 0.25, center.y + 0.25, center.z + 0.25),
    );
    let tris: Vec<[Point3; 3]> = mesh.facets.iter().map(|t| [t.a, t.b, t.c]).collect();
    let path = dir.join("riser.stl");
    write_stl(&path, "riser", &tris);
    c.ok("import_model", json!({ "name": "riser", "path": path.display().to_string() }));
}

/// Pick the vertical corner chain at X +20, Y +20 on `part`.
fn pick_positive_corner(c: &mut Client) {
    let features = c.ok("list_features", json!({ "model": "part", "kinds": ["chains"] }));
    let chain = features["chains"]
        .as_array()
        .expect("chains list")
        .iter()
        .find(|ch| {
            let at = |k: &str| {
                ch[k].as_array().is_some_and(|p| {
                    p.len() == 3
                        && p[0].as_f64().is_some_and(|x| (x - 20.0).abs() < 0.1)
                        && p[1].as_f64().is_some_and(|y| (y - 20.0).abs() < 0.1)
                })
            };
            at("start") && at("end")
        })
        .expect("vertical corner chain at (+20, +20)");
    let id = chain["id"].as_str().expect("chain id").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": "M1",
        "picks": [{ "model": "part", "id": id }],
    }));
}

fn corner_job(tag: &str) -> (Client, PathBuf) {
    let (mut c, dir) = job(tag);
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("load_machine", json!({ "builtin": "Tilt-head 5-axis" }));
    c.ok("edit_operation", json!({
        "name": "M1",
        "params": {
            "width": 1.0,
            "axis_mode": "axis5",
            "max_tilt_deg": 45.0,
            "clearance_z": 120.0,
            "top_z": 10.0,
            "bottom_z": 1.0,
        },
    }));
    pick_positive_corner(&mut c);
    (c, dir)
}

#[test]
fn clear_second_kept_part_generates_verifies_and_posts() {
    let (mut c, dir) = corner_job("5823-drawn-gen");
    import_drawn(&mut c, &dir);
    c.ok("generate", json!({ "name": "M1" }));
    let v = c.ok("verify", json!({ "name": "M1" }));
    assert_eq!(v["ok"], json!(true), "clear chamfered part verifies clean: {v}");
    assert_eq!(v["findings"], json!([]), "{v}");
    let out = dir.join("drawn.nc");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    assert_eq!(posted["ops"], json!(1), "{posted}");
    assert!(out.is_file());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn clear_second_kept_part_added_after_generation_posts() {
    let (mut c, dir) = corner_job("5823-drawn-cached");
    c.ok("generate", json!({ "name": "M1" }));
    import_drawn(&mut c, &dir);
    let out = dir.join("drawn_cached.nc");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    assert_eq!(posted["ops"], json!(1), "{posted}");
    assert!(out.is_file());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn posed_shank_hit_on_second_kept_part_convicts_and_refuses_post() {
    let (mut c, dir) = corner_job("5823-riser-gen");
    let (tip, axis) = tilted_cut_pose(&mut c, &dir);
    import_riser(&mut c, &dir, tip, axis);
    c.ok("generate", json!({ "name": "M1" }));
    let v = c.ok("verify", json!({ "name": "M1" }));
    assert_eq!(v["ok"], json!(false), "posed shank hit must fail verify: {v}");
    let findings = v["findings"].as_array().expect("findings array");
    assert!(
        findings.iter().any(|f| f["kind"] == json!("shank_hit") && f["blocks_post"] == json!(true)),
        "verify must convict the shank hit in riser: {v}"
    );
    let out = dir.join("riser.nc");
    let why = c.refused("post", json!({ "output": out.display().to_string() }));
    assert!(why.contains("M1"), "post refusal must name M1: {why}");
    assert!(!out.exists(), "convicted path must not write an NC file");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn posed_shank_hit_added_after_generation_refuses_cached_post_by_name() {
    let (mut c, dir) = corner_job("5823-riser-cached");
    let (tip, axis) = tilted_cut_pose(&mut c, &dir);
    c.ok("generate", json!({ "name": "M1" }));
    import_riser(&mut c, &dir, tip, axis);
    let out = dir.join("riser_cached.nc");
    let why = c.refused("post", json!({ "output": out.display().to_string() }));
    for want in ["M1", "now cuts part 'riser'", "shank"] {
        assert!(why.contains(want), "live re-judge refusal must name {want}: {why}");
    }
    assert!(!out.exists(), "cached path hitting riser must not write an NC file");
    let _ = std::fs::remove_dir_all(dir);
}
