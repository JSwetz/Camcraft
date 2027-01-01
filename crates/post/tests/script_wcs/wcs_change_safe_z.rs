//! #10000: Mill posts with no lift to a machine safe Z refuse a change of work
//! offset inside one program. Posts that cannot lift at all name "One file per
//! setup" only (not `safe_retract`). Posts that support `safeRetractZ` refuse
//! when no safe Z is stated, naming both `safe_retract` and "One file per
//! setup". The way-across lift at `safeRetractZ` belongs to #10014.
//!
//! Provenance: our synthetic two-offset stream (G54 then G55, second part at
//! X40 Y10); requirements from issue #10000 and PR #10023 scope decision.

use std::path::PathBuf;

use camcraft_post::cl::{MoveKind, PathBuilder};
use camcraft_post::geometry::Point3;
use camcraft_post::post::{Dump, cnc, dump, engine};
use serde_json::{Value, json};

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

fn machine(safe_z: Option<f64>) -> Value {
    let mut m: Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine");
    let obj = m.as_object_mut().expect("object");
    match safe_z {
        Some(z) => {
            obj.insert("safeRetractZ".into(), json!(z));
        }
        None => {
            obj.remove("safeRetractZ");
        }
    }
    m
}

fn two_ops(off1: u32, off2: u32, pause: bool) -> String {
    let mut b1 = PathBuilder::new(Point3::new(0.0, 0.0, 46.0));
    b1.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 46.0), None);
    b1.push(MoveKind::Feed, Point3::new(0.0, 0.0, 15.0), Some(500.0));
    b1.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 46.0), None);
    let p1 = b1.finish();

    let mut b2 = PathBuilder::new(Point3::new(40.0, 10.0, 10.0));
    b2.push(MoveKind::Rapid, Point3::new(40.0, 10.0, 10.0), None);
    b2.push(MoveKind::Feed, Point3::new(40.0, 10.0, 0.0), Some(500.0));
    b2.push(MoveKind::Rapid, Point3::new(40.0, 10.0, 10.0), None);
    let p2 = b2.finish();

    let mut all = Vec::new();
    for (idx, (op, off, path)) in [("Cut1", off1, &p1), ("Cut2", off2, &p2)].into_iter().enumerate() {
        let (clearance, stock_top) = if idx == 0 { (46.0, 20.0) } else { (10.0, 5.0) };
        let d = Dump {
            op_name: op, tool_number: 1, tool_name: "EM6", tool_kind: "flat",
            tool_diameter: 6.0, rpm: 4000.0, clearance_z: clearance, retract_z: clearance,
            stock_top_z: stock_top, origin: [0.0, 0.0, 0.0],
            ..Default::default()
        };
        let mut r = dump(path, &d);
        r.retain(|v| !matches!(v, cnc::Record::Param { name, .. } if name == "WorkOffset"));
        r.insert(0, cnc::Record::Param { name: "WorkOffset".into(), value: json!(off) });
        if idx == 0 && pause {
            r.push(cnc::Record::Param { name: "AfterOp".into(), value: json!("stop") });
        }
        all.extend(r);
    }
    cnc::serialize(&all)
}

fn run(stem: &str, m: &Value, off1: u32, off2: u32, pause: bool, options: &Value) -> engine::PostOutput {
    engine::run_with(&read(&format!("assets/posts/{stem}.cps")), m, &two_ops(off1, off2, pause), options)
        .unwrap_or_else(|why| panic!("{stem}: {why}"))
}

fn has_both_refusal(out: &engine::PostOutput) -> bool {
    out.warnings
        .iter()
        .any(|w| w.contains("safe_retract") && w.contains("One file per setup"))
}

fn has_one_file_only_refusal(out: &engine::PostOutput) -> bool {
    out.warnings
        .iter()
        .any(|w| w.contains("One file per setup") && !w.contains("safe_retract"))
}

fn cut2_slice(program: &str) -> &str {
    let idx = program.find("Cut2").or_else(|| program.find("CUT2")).unwrap_or(0);
    let start = program[..idx].rfind('\n').map_or(0, |i| i + 1);
    &program[start..]
}

#[test]
fn posts_with_safe_z_support_refuse_only_without_safe_z() {
    let posts = ["linuxcnc", "tormach", "mach3", "grbl", "grblhal", "fluidnc", "tinyg", "sinumerik-810m"];
    for stem in posts {
        for pause in [false, true] {
            let no_z = run(stem, &machine(None), 1, 2, pause, &Value::Null);
            assert!(
                has_both_refusal(&no_z),
                "{stem} pause={pause}: expected refusal naming safe_retract and One file per setup, got {:?}",
                no_z.warnings
            );
            let with_z = run(stem, &machine(Some(0.0)), 1, 2, pause, &Value::Null);
            assert!(
                !has_both_refusal(&with_z) && !has_one_file_only_refusal(&with_z),
                "{stem} pause={pause}: unexpected WCS refusal with safeRetractZ: {:?}",
                with_z.warnings
            );
            // Same offset: no WCS-change refusal either way.
            let same = run(stem, &machine(None), 1, 1, pause, &Value::Null);
            assert!(
                !has_both_refusal(&same) && !has_one_file_only_refusal(&same),
                "{stem} pause={pause}: unexpected refusal on same offset: {:?}",
                same.warnings
            );
        }
    }
}

#[test]
fn posts_without_machine_lift_name_only_one_file_per_setup() {
    let posts: &[(&str, Value)] = &[
        ("carvera", Value::Null),
        ("richauto", json!({ "ReadG54": true })),
        ("sinumerik", Value::Null),
    ];
    for (stem, opts) in posts {
        for safe_z in [None, Some(0.0)] {
            for pause in [false, true] {
                let out = run(stem, &machine(safe_z), 1, 2, pause, opts);
                assert!(
                    has_one_file_only_refusal(&out),
                    "{stem} safe_z={safe_z:?} pause={pause}: expected One file per setup ONLY, got {:?}",
                    out.warnings
                );
                let same = run(stem, &machine(safe_z), 1, 1, pause, opts);
                assert!(
                    !has_one_file_only_refusal(&same) && !has_both_refusal(&same),
                    "{stem} safe_z={safe_z:?} pause={pause}: unexpected refusal on same offset: {:?}",
                    same.warnings
                );
            }
        }
    }
}

#[test]
fn sinumerik_810m_without_safe_z_gives_one_finding_and_no_section_two_moves() {
    let out = run("sinumerik-810m", &machine(None), 1, 2, false, &Value::Null);
    let wcs_hits: Vec<_> = out.warnings.iter().filter(|w| w.contains("work offset changed")).collect();
    assert_eq!(wcs_hits.len(), 1, "810m should emit one WCS-change refusal: {:?}", out.warnings);
    assert!(has_both_refusal(&out), "810m: {:?}", out.warnings);
    assert!(wcs_hits[0].contains("safe Z retract"), "810m: {:?}", out.warnings);
    assert!(
        !out.warnings.iter().any(|w| w.contains("before the first move")),
        "810m should not emit a second #10014 refusal: {:?}",
        out.warnings
    );
    let tail = cut2_slice(&out.program).to_uppercase();
    assert!(
        !tail.lines().any(|l| {
            let b = l.trim();
            b.starts_with("G0 ") || b.starts_with("G00 ") || b.starts_with("G1 ") || b.starts_with("G01 ")
        }),
        "810m must emit no moves in section 2 without safe Z retract\n{tail}"
    );
}

#[test]
fn posts_with_safe_z_follow_main_lift_then_xy_then_down() {
    let posts = ["linuxcnc", "tormach", "mach3", "grbl", "grblhal", "fluidnc", "tinyg", "sinumerik-810m"];
    for stem in posts {
        let out = run(stem, &machine(Some(0.0)), 1, 2, false, &Value::Null);
        assert!(
            !has_both_refusal(&out) && !has_one_file_only_refusal(&out),
            "{stem}: unexpected WCS refusal with safeRetractZ: {:?}",
            out.warnings
        );
        let tail = cut2_slice(&out.program).to_uppercase();
        let xy = tail.find("X40").unwrap_or_else(|| panic!("{stem}: missing X40 in Cut2\n{tail}"));
        let z10 = tail.find("Z10").unwrap_or_else(|| panic!("{stem}: missing Z10 in Cut2\n{tail}"));
        assert!(
            xy < z10,
            "{stem}: #10014 way-across must move XY before descending to Z10 in Cut2\n{tail}"
        );
    }
}

#[test]
fn heidenhain_iso_refuses_preset_change_naming_only_one_file_per_setup() {
    let mut m = machine(None);
    let obj = m.as_object_mut().expect("object");
    obj.insert("dialect".into(), json!("itnc530_340422"));
    obj.insert("cycle247".into(), json!("presetTable"));
    for pause in [false, true] {
        let out = run("heidenhain", &m, 1, 2, pause, &Value::Null);
        assert!(has_one_file_only_refusal(&out), "heidenhain pause={pause}: {:?}", out.warnings);
        let same = run("heidenhain", &m, 1, 1, pause, &Value::Null);
        assert!(!has_one_file_only_refusal(&same) && !has_both_refusal(&same), "heidenhain same pause={pause}: {:?}", same.warnings);
    }

    // Non-presetTable dialect should receive only the unsupported-G247 message, not a second WCS-change refusal.
    let mut m_old = machine(None);
    let obj = m_old.as_object_mut().expect("object");
    obj.insert(
        "controller".into(),
        json!({
            "identity": { "model": "iTNC 530", "nc_software": "340420-03" }
        }),
    );
    let old = run("heidenhain", &m_old, 1, 2, false, &Value::Null);
    assert!(!has_one_file_only_refusal(&old) && !has_both_refusal(&old), "datum dialect should not get duplicate WCS refusal: {:?}", old.warnings);
}

#[test]
fn gates_follow_posts_own_safe_z_convention_and_linuxcnc_none_message() {
    // Tormach named machine without safeRetractZ still lifts to Z0 via PathPilot
    // convention, so it must not emit a WCS safe_retract refusal.
    let mut tormach_m = machine(None);
    tormach_m.as_object_mut().expect("object").insert("name".into(), json!("Tormach 1100MX"));
    let t_out = run("tormach", &tormach_m, 1, 2, false, &Value::Null);
    assert!(
        !has_both_refusal(&t_out) && !has_one_file_only_refusal(&t_out),
        "Tormach convention Z0 lift should not refuse WCS change: {:?}",
        t_out.warnings
    );

    // sinumerik-810m without a machine document keeps its legacy Z0 lift, so it
    // must not emit a contradictory WCS safe_retract refusal alongside the lift.
    let s_out = run("sinumerik-810m", &Value::Null, 1, 2, false, &Value::Null);
    assert!(
        !has_both_refusal(&s_out) && !has_one_file_only_refusal(&s_out),
        "810m legacy Z0 lift without machine doc should not refuse WCS change: {:?}",
        s_out.warnings
    );

    // linuxcnc with retractMode == "none" must not tell the user to set safe_retract.
    let l_out = run("linuxcnc", &machine(Some(0.0)), 1, 2, false, &json!({ "retractMode": "none" }));
    assert!(
        has_one_file_only_refusal(&l_out),
        "linuxcnc retractMode=none should refuse without advising safe_retract: {:?}",
        l_out.warnings
    );
}
