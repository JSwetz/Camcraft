//! The Circular's exit point at the post (#3325): each exit ray of a flat
//! Circular posts. On `main` of 2027-01-01 the post held 21 of 24 rays,
//! because the last ring ran on over its own circle. A module of the
//! `start_exit_shared` suite.

use super::*;

/// The circle of the record in mm, or the same job in inch sizes.
struct Job {
    inch: bool,
    stock: [f64; 2],
    center: [f64; 2],
    radius: f64,
    mill: f64,
    stepover: f64,
    bottom: f64,
}

const MM: Job = Job { inch: false, stock: [40.0, 10.0], center: [2.0, 3.0], radius: 10.0, mill: 6.0, stepover: 2.0, bottom: 2.0 };
const IN: f64 = 25.4;
/// A 1.6 in block, a 0.4 in radius, a 1/4 in mill, a 0.08 in stepover.
const INCH: Job = Job {
    inch: true,
    stock: [1.6 * IN, 0.4 * IN],
    center: [0.08 * IN, 0.12 * IN],
    radius: 0.4 * IN,
    mill: 0.25 * IN,
    stepover: 0.08 * IN,
    bottom: 0.08 * IN,
};

const MILL: &str = "EM-0600-4FL";

fn must(s: &mut Server, name: &str, args: Value) -> Value {
    let (err, r) = call(s, name, args);
    assert!(!err, "{name}: {r}");
    r
}

/// A document with the stock, the mill and a Circular with no point.
fn server(j: &Job, side: &str, climb: bool) -> Server {
    let mut s = Server::new();
    if j.inch {
        must(&mut s, "set_units", json!({ "unit": "inch" }));
    }
    must(&mut s, "set_stock", json!({ "box": { "dx": j.stock[0], "dy": j.stock[0], "dz": j.stock[1] } }));
    must(&mut s, "add_tool", json!({ "catalog": MILL }));
    if j.inch {
        must(&mut s, "edit_tool", json!({ "name": MILL, "patch": { "diameter": j.mill } }));
    }
    must(&mut s, "add_operation", json!({ "kind": "Circular", "tool": MILL, "name": "Cir" }));
    must(&mut s, "edit_operation", json!({ "name": "Cir", "params": {
        "center": j.center, "radius": j.radius, "pass_start": side, "stepover": j.stepover,
        "stepdown": j.stock[1], "climb": climb, "entry": "plunge",
        "top_z": j.stock[1], "bottom_z": j.bottom, "clearance_z": j.stock[1] + 15.0
    } }));
    s
}

/// The point on the ray at `deg`, half way out to the rim.
fn on_ray(j: &Job, deg: f64) -> [f64; 2] {
    let t = deg.to_radians();
    [j.center[0] + 0.5 * j.radius * t.cos(), j.center[1] + 0.5 * j.radius * t.sin()]
}

/// The rays (degrees) whose job does not post, with the first words of the
/// answer. `start` is the ray of a start point.
fn held(j: &Job, side: &str, climb: bool, start: Option<f64>) -> Vec<String> {
    let dir = tempfile::tempdir().expect("a temp folder");
    let mut s = server(j, side, climb);
    let mut out = Vec::new();
    for k in 0..24 {
        let deg = 15.0 * f64::from(k);
        let mut picks = json!({ "exit": [on_ray(j, deg)] });
        if let Some(a) = start {
            picks["start"] = json!([on_ray(j, a)]);
        }
        must(&mut s, "edit_operation", json!({ "name": "Cir", "params": { "picks": picks } }));
        let file = dir.path().join(format!("{k}.nc"));
        let (bad, r) = call(&mut s, "generate", json!({}));
        let (bad, r) = if bad { (bad, r) } else { call(&mut s, "post", json!({ "post": "Fanuc", "output": file.display().to_string() })) };
        if bad {
            out.push(format!("{deg}: {}", r["content"][0]["text"].as_str().unwrap_or_default().chars().take(160).collect::<String>()));
            continue;
        }
        let nc = std::fs::read_to_string(&file).expect("the program");
        assert!(nc.contains(if j.inch { "G20" } else { "G21" }), "the unit word: {nc:.200}");
    }
    out
}

fn each_ray_posts(j: &Job) {
    let mut all = Vec::new();
    for side in ["inside", "outside"] {
        for climb in [true, false] {
            for start in [None, Some(90.0)] {
                all.extend(held(j, side, climb, start).into_iter().map(|h| format!("{side} climb {climb} start {start:?}, exit {h}")));
            }
        }
    }
    assert!(all.is_empty(), "{} of 192 jobs are held:\n{}", all.len(), all.join("\n"));
}

#[test]
fn each_exit_ray_of_a_circular_posts_in_mm() {
    each_ray_posts(&MM);
}

#[test]
fn each_exit_ray_of_a_circular_posts_in_inch() {
    each_ray_posts(&INCH);
}

/// A circle of one ring whose helix winds against the cut, with the exit ray
/// opposite the start ray: the one job posts in each turned work frame.
#[test]
fn the_opposite_exit_ray_posts_at_each_yaw_of_the_work_frame() {
    let job = Job { radius: 4.5, ..MM };
    let dir = tempfile::tempdir().expect("a temp folder");
    let mut s = server(&job, "inside", true);
    must(&mut s, "edit_operation", json!({ "name": "Cir", "params": {
        "entry": "helix", "helix_radius": 0.5, "links": { "approach": { "helix_cw": true } }
    } }));
    let mut held = Vec::new();
    for yaw in [0.0_f64, 30.0, 90.0, -45.0, 121.7] {
        if yaw != 0.0 {
            let half = (0.5 * yaw).to_radians();
            must(&mut s, "set_wcs", json!({ "origin": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, half.sin(), half.cos()] }));
        }
        for k in 0..16 {
            let deg = 22.5 * f64::from(k);
            let picks = json!({ "start": [on_ray(&job, deg)], "exit": [on_ray(&job, deg + 180.0)] });
            must(&mut s, "edit_operation", json!({ "name": "Cir", "params": { "picks": picks } }));
            let (bad, r) = call(&mut s, "generate", json!({}));
            let file = dir.path().join("yaw.nc");
            let (bad, r) = if bad { (bad, r) } else { call(&mut s, "post", json!({ "post": "Fanuc", "output": file.display().to_string() })) };
            if bad {
                held.push(format!("yaw {yaw} start {deg}: {:.200}", r["content"][0]["text"].as_str().unwrap_or_default()));
            }
        }
    }
    assert!(held.is_empty(), "{} of 80 jobs are held:\n{}", held.len(), held.join("\n"));
}
