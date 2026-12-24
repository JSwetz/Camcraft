//! #2588: a drill of a sim job is cut with its point cone, through each canned cycle of a
//! posted program, and judged as a drill.
//!
//! Gate map: covers camcraft-simview src/check/job, src/check/cutter.rs and src/play_seed.rs.
//!
//! Provenance: the jobs of `job.rs`; the point cone of a twist drill, `r / tan(angle / 2)`
//! long, is handbook geometry; the cycles are the RS-274/NGC G73, G81 and G83.

use camcraft_simview::check::args::{parse, Parsed};
use camcraft_simview::play_seed::seed;

use super::job::{job, nc, run, tool, Job};

const HOLDER: &str = r#""holder":{"segments":[{"height_mm":50,"dia_lower_mm":40,"dia_upper_mm":40}]}"#;
const DRILL: &str = r#""kind":"drill","tip_angle_deg":118,"#;

/// T2 is a 6 mm tool of `kind`, T3 a 1 mm end mill that probes what T2 left.
fn drilled(kind: &str) -> Job {
    let t2 = tool("2", 6.0, 0.0, &format!(r#",{kind}"stickout_mm":20,{HOLDER}"#));
    let t3 = tool("3", 1.0, 0.0, &format!(r#","kind":"end_mill","stickout_mm":20,{HOLDER}"#));
    Job { tools: vec![t2, t3], solids: vec![], ..job() }
}

/// One hole at X0 Y0 to Z-6 in the 10 mm stock (top Z0), then `after`.
fn hole(spindle: &str, cycle: &str, after: &str) -> String {
    format!("G21 G90 G17\nG54\nT2 M6\n{spindle}\nG0 X0. Y0.\nG0 Z10.\n{cycle}\nG80\nG0 Z10.\n{after}M30\n")
}

const G81: &str = "G99 G81 X0. Y0. Z-6. R1. F100.";
const CYCLES: [&str; 4] = [
    G81,
    "G98 G81 X0. Y0. Z-6. R1. F100.",
    "G99 G73 X0. Y0. Z-6. R1. Q2. F100.",
    "G99 G83 X0. Y0. Z-6. R1. Q2. F100.",
];

/// A rapid of T3 down to Z`z` at X`x`.
fn probe(x: f64, z: f64) -> String {
    format!("T3 M6\nS8000 M3\nG0 X{x:.1} Y0.\nG0 Z{z:.1}\nG0 Z10.\n")
}

fn judged(job: Job, program: &str) -> (Option<i32>, String) {
    run(&job.write(), program, &[])
}

#[test]
fn each_canned_cycle_cuts_the_hole_and_the_drill_leaves_it_clear() {
    for cycle in CYCLES {
        // Down the axis to 1 mm over the drilled depth: air only where the cycle cut.
        let (_, out) = judged(drilled(DRILL), &hole("S3000 M3", cycle, &probe(0.0, -5.0)));
        assert!(out.contains("PASS        stock: ") && !out.contains("FAIL"), "{cycle}: {out}");
        let (code, out) = judged(drilled(DRILL), &hole("S3000 M3", "", &probe(0.0, -5.0)));
        assert_eq!(code, Some(2), "{out}");
        assert!(out.contains("the rapid runs T3 through material"), "{out}");
        assert!(!out.contains("tools.json states no tool kind"), "{out}");
        assert!(out.contains("T2: a drill with a 118 degree point, cut with its cone"), "{out}");
    }
}

#[test]
fn the_cone_at_the_hole_bottom_is_material_that_a_flat_end_would_remove() {
    // The cone of a 118 degree point stands at Z-4.8 at X2: the flank of the 1 mm tool is
    // in it at Z-5.5 and clear of it at Z-4.4.
    let body = |z| hole("S3000 M3", G81, &probe(2.0, z));
    let (code, out) = judged(drilled(DRILL), &body(-5.5));
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("the rapid runs T3 through material"), "{out}");
    let (_, out) = judged(drilled(DRILL), &body(-4.4));
    assert!(out.contains("PASS        stock: ") && !out.contains("FAIL"), "{out}");
    // Read as a flat end (no kind stated), the same program passes: the note says why.
    let (_, out) = judged(drilled(""), &body(-5.5));
    assert!(out.contains("PASS        stock: ") && !out.contains("FAIL"), "{out}");
    assert!(out.contains("tools.json states no tool kind for T2: judged as"), "{out}");
}

#[test]
fn a_rapid_of_the_drill_that_leaves_its_cone_is_still_found() {
    // Sideways at the hole bottom.
    let (code, out) = judged(drilled(DRILL), &hole("S3000 M3", G81, "G0 Z-6.\nG0 X1.\nG0 Z10.\n"));
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("line 11: the rapid runs T2 through material"), "{out}");
    // Down into uncut stock and straight up out of it: both moves are named.
    let (code, out) = judged(drilled(DRILL), &hole("S3000 M3", G81, "G0 X20.\nG0 Z-6.\nG0 Z10.\n"));
    assert_eq!(code, Some(2), "{out}");
    for line in [11, 12] {
        assert!(out.contains(&format!("line {line}: the rapid runs T2 through material")), "{out}");
    }
}

#[test]
fn a_rapid_back_down_the_hole_reads_the_full_disc() {
    // Real steel fits there, but only the straight way out is read with the cone.
    let (code, out) = judged(drilled(DRILL), &hole("S3000 M3", G81, "G0 Z1.\nG0 Z-5.\nG0 Z10.\n"));
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("line 11: the rapid runs T2 through material"), "{out}");
    assert!(!out.contains("line 12: the rapid"), "{out}");
}

#[test]
fn a_drill_keeps_its_full_diameter_above_its_point() {
    // Fed in from beside the stock at Z-6: the drill clears everything over its point.
    let cycle = "G0 X-45. Z10.\nG0 Z-6.\nS3000 M3\nG1 X-10. F100.\nG0 Z10.";
    let (_, out) = judged(drilled(DRILL), &hole("S3000 M3", cycle, &probe(-20.0, -3.0)));
    assert!(out.contains("PASS        stock: ") && !out.contains("FAIL"), "{out}");
}

#[test]
fn a_stopped_spindle_while_drilling_is_found_and_a_return_down_the_hole_is_not_a_cut() {
    for cycle in CYCLES {
        let (code, out) = judged(drilled(DRILL), &hole("M5", cycle, ""));
        assert_eq!(code, Some(2), "{cycle}: {out}");
        assert!(out.contains("the spindle is stopped while T2 cuts stock"), "{cycle}: {out}");
    }
    // The point seats in its own cone: a touch below the stock resolution, not a proved cut.
    let (_, out) = judged(drilled(DRILL), &hole("S3000 M3", G81, "M5\nG0 Z1.\nG1 Z-6. F100.\nG0 Z10.\n"));
    assert!(out.contains("NOT JUDGED  spindle: ") && !out.contains("FAIL        spindle"), "{out}");
}

#[test]
fn the_play_seed_cuts_a_drill_with_its_cone() {
    let dir = drilled(DRILL).write();
    let file = nc(&hole("S3000 M3", G81, &probe(0.0, -5.0)));
    let raw: Vec<String> = [file.as_str(), "--job", &dir, "--dialect", "fanuc"].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
    let played = seed(&a).expect("a box stock plays");
    let shapes: Vec<(bool, Option<f64>)> = played.inputs.ops.iter().map(|o| (o.drill, o.cone)).collect();
    let cot = 1.0 / 59.0_f64.to_radians().tan();
    let [(true, Some(c)), (false, None)] = shapes[..] else { panic!("{shapes:?}") };
    assert!((c - cot).abs() < 1e-12, "{c}");
}
