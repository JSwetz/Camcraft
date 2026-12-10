//! Dialect pinning suite for Siemens Sinumerik 801T / 808D turning post
//! (`assets/posts/sinumerik-lathe.cps`) - issue #6332.
//!
//! Provenance: Sinumerik 801 Operation and Programming Turning (A5E00702070, 11/2005),
//! Sinumerik 808D Programming and Operating Manual Turning (6FC5398-5DP10-0BA7, 07/2018),
//! Sinumerik 808D ADVANCED ISO Turning/Milling (12/2018).

mod dry_run;
mod refusals;
mod refusals_cycles;

use camcraft_post::cl::{
    ArcPlane, CompSide, Cycle, CycleKind, MoveKind, PathBuilder, ThreadCycle, ThreadHand,
};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{Dump, ProgramId, cnc, dump, engine};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub(super) fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

pub(super) fn cps() -> String {
    std::fs::read_to_string(repo("assets/posts/sinumerik-lathe.cps")).expect("sinumerik-lathe.cps")
}

pub(super) fn lathe_mch() -> Value {
    json!({
        "name": "SINUMERIK LATHE",
        "kind": "lathe",
        "units": "mm",
        "spindleMax": 4000.0,
        "rapidRate": 12000.0,
        "feedRateMax": 4000.0,
        "rigidTapping": true,
        "safeRetractZ": 0.0,
        "coolants": [{ "name": "Flood", "mCode": "M8" }],
        "capabilities": {
            "toolChangeMode": "direct",
            "toolChangeFixedPoint": 1,
            "spindleEncoder": true,
            "positionControlledSpindle": true
        }
    })
}

pub(super) fn param(name: &str, value: Value) -> cnc::Record {
    cnc::Record::Param {
        name: name.into(),
        value,
    }
}

pub(super) fn mv(kind: MoveKind, x: f64, z: f64, feed: Option<f64>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
        kind,
        x,
        y: 0.0,
        z,
        feed,
        center: None,
        ccw: false,
        plane: ArcPlane::Xz,
        abc: None,
    })
}

pub(super) fn run(mch: &Value, stream: &str, opts: &Value) -> engine::PostOutput {
    engine::run_with(&cps(), mch, stream, opts).expect("engine runs")
}

pub(super) fn run_id(
    mch: &Value,
    stream: &str,
    opts: &Value,
    id: &ProgramId,
) -> engine::PostOutput {
    engine::run_program_with(&cps(), mch, stream, opts, id).expect("engine runs")
}

pub(super) fn simple_turn(extra: Vec<cnc::Record>) -> String {
    let mut recs = vec![
        param("OperationName", json!("Face1")),
        param("SpindleSpeed", json!(1200.0)),
        param("WorkOffset", json!(1)),
    ];
    recs.extend(extra);
    recs.push(cnc::Record::Tool {
        number: 1,
        name: "CNMG".into(),
    });
    recs.push(cnc::Record::Section { begin: true });
    recs.push(mv(MoveKind::Rapid, 22.0, 2.0, None));
    recs.push(mv(MoveKind::Feed, 0.0, 0.0, Some(240.0)));
    recs.push(mv(MoveKind::Rapid, 22.0, 2.0, None));
    recs.push(cnc::Record::Section { begin: false });
    cnc::serialize(&recs)
}

#[test]
fn frame_safe_start_and_units_on_808d_and_801t() {
    let mch = lathe_mch();
    let id808 = ProgramId {
        comment: "PART_SHAFT_01".into(),
        ..Default::default()
    };
    let out808 = run_id(
        &mch,
        &simple_turn(vec![param("SetupName", json!("S1 %&'?!"))]),
        &json!({"variant": "808d"}),
        &id808,
    );
    assert!(out808.warnings.is_empty(), "{:?}", out808.warnings);
    let p = &out808.program;
    assert!(
        !p.contains('%')
            && !p.contains('&')
            && !p.contains('\'')
            && !p.contains('?')
            && !p.contains('!'),
        "{p}"
    );
    assert!(p.starts_with("; PART_SHAFT_01.MPF\n"), "{p}");
    assert!(p.contains("N10 G290\n"), "{p}");
    assert!(
        p.contains("N20 G18 G90 DIAMON G95 G40 G60 G710 G54\n"),
        "{p}"
    );
    assert!(p.contains("G75 FP=1 X=0 Z=0\n"), "{p}");
    assert!(p.contains("T1 D1\n"), "{p}");
    assert!(p.contains("X44.000 Z2.000"), "{p}");
    assert!(p.lines().last().unwrap().ends_with(" M2"), "{p}");
    assert!(!p.contains("M30"), "{p}");

    // Inch on 808D writes G700 and 4 decimal places.
    let out_in = run_id(
        &mch,
        &simple_turn(vec![]),
        &json!({"variant": "808d", "Units": "inch"}),
        &id808,
    );
    assert!(out_in.warnings.is_empty(), "{:?}", out_in.warnings);
    assert!(out_in.program.contains("G700 G54\n"), "{}", out_in.program);
    assert!(out_in.program.contains("X1.7323"), "{}", out_in.program);

    // 801T frame: 8-char name, no G290, G23, G71, G75 X0.000 Z0.000, M2, no $.
    let id801 = ProgramId {
        comment: "AB_123".into(),
        ..Default::default()
    };
    let out801 = run_id(
        &mch,
        &simple_turn(vec![param("SetupName", json!("COST $50"))]),
        &json!({"variant": "801t"}),
        &id801,
    );
    assert!(out801.warnings.is_empty(), "{:?}", out801.warnings);
    let p801 = &out801.program;
    assert!(p801.starts_with("; AB_123\n"), "{p801}");
    assert!(!p801.contains('$'), "801T forbids $: {p801}");
    assert!(!p801.contains("G290"), "{p801}");
    assert!(
        p801.contains("N10 G18 G90 G23 G95 G40 G60 G71 G54\n"),
        "{p801}"
    );
    assert!(p801.contains("G75 X0.000 Z0.000\n"), "{p801}");
    assert!(p801.lines().last().unwrap().ends_with(" M2"), "{p801}");
}

#[test]
fn motion_quadrant_cr_arcs_comp_css_and_m6_tool_change() {
    let mch = lathe_mch();
    // 180-degree XZ arc splits into two 90-degree CR= blocks; comp on/off in G1 with X and Z.
    let recs = vec![
        param("OperationName", json!("Finish")),
        param("SurfaceSpeed", json!(180.0)),
        param("MaxSpindleSpeed", json!(2500.0)),
        param("SpindleSpeed", json!(1500.0)),
        param("WorkOffset", json!(2)),
        cnc::Record::Tool {
            number: 3,
            name: "VNMG".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 5.0, None),
        cnc::Record::Comp {
            side: Some(CompSide::Left),
            radius_mm: 0.4,
            wear: true,
        },
        mv(MoveKind::Feed, 10.0, 0.0, Some(300.0)),
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Feed,
            x: 10.0,
            y: 0.0,
            z: -20.0,
            feed: Some(300.0),
            center: Some((10.0, -10.0)),
            ccw: false,
            plane: ArcPlane::Xz,
            abc: None,
        }),
        cnc::Record::Comp {
            side: None,
            radius_mm: 0.0,
            wear: false,
        },
        mv(MoveKind::Feed, 20.0, -20.0, Some(300.0)),
        cnc::Record::Section { begin: false },
    ];
    let out = run(
        &mch,
        &cnc::serialize(&recs),
        &json!({"variant": "808d", "toolChangeMode": "m6"}),
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let p = &out.program;
    assert!(p.contains("T3 D1 M6\n"), "{p}");
    assert!(p.contains("G96 S180 LIMS=2500\n"), "{p}");
    assert!(p.contains("G1 G41 X20.000 Z0.000 F0.200\n"), "{p}");
    assert_eq!(
        p.matches("CR=10.000").count(),
        2,
        "180-deg arc must split at quadrant:\n{p}"
    );
    assert!(
        !p.contains("CHF=") && !p.contains("RND=") && !p.contains("CHR="),
        "{p}"
    );
    assert!(p.contains("G1 G40 X40.000 Z-20.000 F0.200\n"), "{p}");
    assert!(p.contains("M5\n") && p.contains("G97\n"), "{p}");
}

#[test]
fn cycles_on_808d_and_g33_threading_with_g94_restoration() {
    let mch = lathe_mch();
    let cycle_cases: &[(CycleKind, f64, f64, &str)] = &[
        (
            CycleKind::Drill,
            0.0,
            0.0,
            "CYCLE81(10.000,2.000,0.000,-12.000)",
        ),
        (
            CycleKind::Spot,
            0.0,
            0.5,
            "CYCLE82(10.000,2.000,0.000,-12.000,,0.5)",
        ),
        (
            CycleKind::Peck,
            3.0,
            0.0,
            "CYCLE83(10.000,2.000,0.000,-12.000,,-1.000,,0,0,0,1,0,1,,0,0,0)",
        ),
        (
            CycleKind::Tap,
            0.0,
            0.0,
            "CYCLE84(10.000,2.000,0.000,-12.000,,0,3,,1.5,0,500,0,1,0,0,0,0,0)",
        ),
        (
            CycleKind::FloatingTap,
            0.0,
            0.0,
            "CYCLE840(10.000,2.000,0.000,-12.000,,0,0,3,0,,1.5,1)",
        ),
    ];
    for (kind, peck, dwell, expect) in cycle_cases {
        let mut b = PathBuilder::new(Point3::new(15.0, 0.0, 10.0));
        b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 2.0), None);
        let fm = b.moves_len();
        b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, -12.0), Some(750.0));
        b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 2.0), None);
        b.push_cycle(Cycle {
            kind: *kind,
            xy: Point2::new(0.0, 0.0),
            r_z: 2.0,
            bottom_z: -12.0,
            entry_z: 0.0,
            peck: *peck,
            dwell: *dwell,
            first_move: fm,
        });
        b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), None);
        let d = Dump {
            op_name: "Cyc",
            tool_number: 2,
            tool_name: "DRILL",
            rpm: 500.0,
            clearance_z: 10.0,
            retract_z: 10.0,
            top_z: 0.0,
            wcs: 1,
            ..Dump::default()
        };
        let out = run(
            &mch,
            &cnc::serialize(&dump(&b.finish(), &d)),
            &json!({"variant": "808d"}),
        );
        assert!(out.warnings.is_empty(), "{kind:?}: {:?}", out.warnings);
        assert!(
            out.program.contains(expect),
            "{kind:?}: expected {expect} in:\n{}",
            out.program
        );
    }

    // CYCLE99 on 808D + G33 with G94 configured (verifies switch to G95 and restore to G94).
    let mut b = PathBuilder::new(Point3::new(12.0, 0.0, 5.0));
    let start = Point3::new(11.0, 0.0, 2.0);
    b.push(MoveKind::Rapid, start, None);
    b.push(MoveKind::Feed, Point3::new(9.5, 0.0, 2.0), Some(600.0));
    b.push_arc(
        MoveKind::Feed,
        Point3::new(-9.5, 0.0, 1.0),
        Some(600.0),
        Point2::new(0.0, 0.0),
        false,
    );
    b.push_arc(
        MoveKind::Feed,
        Point3::new(9.5, 0.0, 0.0),
        Some(600.0),
        Point2::new(0.0, 0.0),
        false,
    );
    b.push(MoveKind::Feed, Point3::new(11.0, 0.0, 0.0), Some(600.0));
    let mut tp = b.finish();
    let last = tp.moves.len() - 1;
    tp.threads.push(ThreadCycle {
        start,
        end: Point3::new(9.08, 0.0, -15.0),
        major_diameter: 20.0,
        minor_diameter: 18.16,
        lead: 2.0,
        height: 0.92,
        first_depth: 0.3,
        min_depth: 0.08,
        finish_allowance: 0.05,
        infeed_angle: 0.0,
        spring_passes: 1,
        pull_out: 0.0,
        hand: ThreadHand::Right,
        alternating: false,
        repeat_each_depth: false,
        chip_break_dips: false,
        start_in_air: true,
        first: 0,
        last,
    });
    let d = Dump {
        op_name: "Thread",
        tool_number: 4,
        tool_name: "THRD",
        rpm: 400.0,
        wcs: 1,
        ..Dump::default()
    };
    let stream = cnc::serialize(&dump(&tp, &d));

    let out99 = run(
        &mch,
        &stream,
        &json!({"variant": "808d", "threadingMode": "cycle99"}),
    );
    assert!(out99.warnings.is_empty(), "{:?}", out99.warnings);
    assert!(
        out99.program.contains("CYCLE99(")
            && out99
                .program
                .contains(",300101,1,0,0,0,0,0,0,0,0,1,0,0,0,0)"),
        "{}",
        out99.program
    );

    let out33 = run(
        &mch,
        &stream,
        &json!({"variant": "801t", "feedMode": "g94"}),
    );
    assert!(out33.warnings.is_empty(), "{:?}", out33.warnings);
    assert!(out33.program.contains("G94"), "{}", out33.program);
    assert!(
        out33.program.contains("G95\n"),
        "must switch to G95 for G33:\n{}",
        out33.program
    );
    assert!(
        out33.program.contains("G33 Z0.000 K2.000\n"),
        "{}",
        out33.program
    );
    // Feed move after G33 must restore G94 and rewrite F.
    let g33_pos = out33.program.find("G33 Z0.000 K2.000").unwrap();
    assert!(
        out33.program[g33_pos..].contains("G94\n") && out33.program[g33_pos..].contains("F600.000"),
        "{}",
        out33.program
    );
}
