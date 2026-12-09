//! #6131: Detect holes groups holes by diameter and hole type (through,
//! blind, counterbored, tapped) and creates one Drill, Tap or Thread
//! operation per group in one undoable action.
//!
//! Gate map: covers camcraft_motion::drilling::group,
//! app::operation::hole_groups, app::mcp::edit.

use super::{tmp_dir, Client};
use serde_json::json;
use std::f64::consts::TAU;
use std::fmt::Write as _;

fn push_tri(out: &mut String, a: [f64; 3], b: [f64; 3], c: [f64; 3]) {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
    let _ = writeln!(out, "facet normal {} {} {}", n[0] / len, n[1] / len, n[2] / len);
    out.push_str("  outer loop\n");
    for v in [a, b, c] {
        let _ = writeln!(out, "    vertex {} {} {}", v[0], v[1], v[2]);
    }
    out.push_str("  endloop\nendfacet\n");
}

fn push_ring_walls(out: &mut String, pts: &[(f64, f64)], z0: f64, z1: f64) {
    let n = pts.len();
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % n];
        let a = [x0, y0, z0];
        let b = [x1, y1, z0];
        let c = [x1, y1, z1];
        let d = [x0, y0, z1];
        push_tri(out, a, b, c);
        push_tri(out, a, c, d);
    }
}

fn circle_cw(cx: f64, cy: f64, r: f64, segs: usize) -> Vec<(f64, f64)> {
    (0..segs)
        .map(|i| {
            let a = -TAU * (i as f64) / (segs as f64);
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// 100 x 80 x 10 mm plate with three hole diameters and three hole types:
/// - 2 x Ø6.0 mm through holes at (20, 20) and (20, 60)
/// - 2 x Ø6.6 mm counterbored holes (Ø11.0 mm counterbore z=6..10) at (50, 20) and (50, 60)
/// - 2 x Ø6.8 mm tapped holes (M8 x 1.25 tap drill) at (80, 20) and (80, 60)
fn three_type_plate_stl() -> String {
    let mut out = String::from("solid plate\n");
    push_ring_walls(&mut out, &[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0)], 0.0, 10.0);
    for cy in [20.0, 60.0] {
        // Through Ø6.0 mm
        push_ring_walls(&mut out, &circle_cw(20.0, cy, 3.0, 24), 0.0, 10.0);
        // Counterbored Ø6.6 mm bore + Ø11.0 mm counterbore
        push_ring_walls(&mut out, &circle_cw(50.0, cy, 3.3, 24), 0.0, 6.0);
        push_ring_walls(&mut out, &circle_cw(50.0, cy, 5.5, 24), 6.0, 10.0);
        // Tapped Ø6.8 mm (M8 x 1.25 tap drill)
        push_ring_walls(&mut out, &circle_cw(80.0, cy, 3.4, 24), 0.0, 10.0);
    }
    out.push_str("endsolid plate\n");
    out
}

fn setup_plate_client(tag: &str) -> (Client, String, std::path::PathBuf) {
    let dir = tmp_dir(tag);
    let stl = dir.join("plate.stl");
    std::fs::write(&stl, three_type_plate_stl()).expect("write plate stl");
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let model = c.ok("import_model", json!({ "path": stl }))["model"]
        .as_str()
        .expect("model name")
        .to_owned();
    c.ok("add_tool", json!({ "catalog": "DR-0600" }));
    c.ok("add_tool", json!({ "catalog": "DR-0660" }));
    c.ok("add_tool", json!({ "catalog": "TAP-M6" }));
    (c, model, dir)
}

#[test]
fn detect_holes_groups_plate_by_diameter_and_type_and_creates_one_op_per_group() {
    let (mut c, model, dir) = setup_plate_client("hole-groups-6131");

    // 1. Detect groups on the plate without creating operations yet.
    let scan = c.ok("detect_holes", json!({ "model": model }));
    assert_eq!(scan["hole_count"], json!(6), "{scan}");
    assert_eq!(scan["group_count"], json!(3), "{scan}");
    let groups = scan["groups"].as_array().expect("groups array");
    assert_eq!(groups.len(), 3, "{scan}");

    assert_eq!(groups[0]["hole_type"], json!("through"), "{scan}");
    assert!((groups[0]["diameter"].as_f64().unwrap() - 6.0).abs() < 0.05, "{scan}");
    assert_eq!(groups[0]["count"], json!(2), "{scan}");
    assert_eq!(groups[0]["suggested_operation"], json!("Drill"), "{scan}");

    assert_eq!(groups[1]["hole_type"], json!("counterbored"), "{scan}");
    assert!((groups[1]["diameter"].as_f64().unwrap() - 6.6).abs() < 0.05, "{scan}");
    assert_eq!(groups[1]["count"], json!(2), "{scan}");
    assert_eq!(groups[1]["suggested_operation"], json!("Drill"), "{scan}");

    assert_eq!(groups[2]["hole_type"], json!("tapped"), "{scan}");
    assert!((groups[2]["diameter"].as_f64().unwrap() - 6.8).abs() < 0.05, "{scan}");
    assert_eq!(groups[2]["count"], json!(2), "{scan}");
    assert_eq!(groups[2]["suggested_operation"], json!("Tap"), "{scan}");

    // 2. One action creates one operation for each group (one undo step).
    let made = c.ok("detect_holes", json!({ "model": model, "create": true }));
    let created = made["created"].as_array().expect("created array");
    assert_eq!(created.len(), 3, "{made}");
    assert_eq!(created[0]["kind"], json!("Drill"), "{made}");
    assert_eq!(created[0]["holes"], json!(2), "{made}");
    assert_eq!(created[1]["kind"], json!("Drill"), "{made}");
    assert_eq!(created[1]["holes"], json!(2), "{made}");
    assert_eq!(created[2]["kind"], json!("Tap"), "{made}");
    assert_eq!(created[2]["holes"], json!(2), "{made}");

    let job = c.ok("get_job", json!({}));
    let ops = job["operations"].as_array().expect("operations");
    assert_eq!(ops.len(), 3, "{job}");

    // One undo removes all three created operations.
    c.ok("undo", json!({}));
    let job_after_undo = c.ok("get_job", json!({}));
    assert_eq!(job_after_undo["operations"].as_array().expect("ops").len(), 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn detect_holes_uses_thread_op_for_tapped_group_and_filters_existing_op() {
    let dir = tmp_dir("hole-groups-thread-6131");
    let stl = dir.join("plate.stl");
    std::fs::write(&stl, three_type_plate_stl()).expect("write plate stl");
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let model = c.ok("import_model", json!({ "path": stl }))["model"]
        .as_str()
        .expect("model name")
        .to_owned();
    c.ok("add_tool", json!({ "catalog": "DR-0600" }));
    c.ok("add_tool", json!({ "catalog": "DR-0660" }));
    // Only a thread mill (no tap): tapped group defaults to Thread.
    c.ok("add_tool", json!({ "catalog": "TMS-0600-P050-150" }));

    let made = c.ok("detect_holes", json!({ "model": model, "create": true }));
    let created = made["created"].as_array().expect("created");
    assert_eq!(created.len(), 3, "{made}");
    assert_eq!(created[2]["hole_type"], json!("tapped"), "{made}");
    assert_eq!(created[2]["kind"], json!("Thread"), "{made}");

    // Existing operation mode supports diameter and hole_type filters.
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0600", "source": model, "name": "Filtered" }));
    let filtered = c.ok("detect_holes", json!({
        "name": "Filtered",
        "min_diameter": 5.9,
        "max_diameter": 6.1,
        "hole_type": "through"
    }));
    assert_eq!(filtered["holes"], json!(2), "{filtered}");

    let _ = std::fs::remove_dir_all(&dir);
}

