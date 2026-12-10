//! Thread, cycle, nose-comp non-contour, M-code limit, and live-tool refusal tests (#6332).

use super::refusals::assert_refused;
use super::{cps, lathe_mch, param, run, simple_turn};
use camcraft_post::cl::{
    ArcPlane, Cycle, CycleKind, MoveKind, PathBuilder, ThreadCycle, ThreadHand,
};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{Dump, cnc, dump, engine};
use serde_json::json;

#[test]
fn refuses_thread_and_cycle_safety_violations() {
    let mch = lathe_mch();

    // Thread without encoder, in G96, and with S*lead > rapid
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
    let mut tp = b.finish();
    tp.threads.push(ThreadCycle {
        start,
        end: Point3::new(9.08, 0.0, -15.0),
        major_diameter: 20.0,
        minor_diameter: 18.16,
        lead: 4.0,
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
        last: 2,
    });
    let d_fast = Dump {
        op_name: "Thrd",
        tool_number: 1,
        tool_name: "T",
        rpm: 3500.0,
        wcs: 1,
        ..Dump::default()
    };
    let s_fast = cnc::serialize(&dump(&tp, &d_fast));
    assert_refused(
        &run(&mch, &s_fast, &json!({"useSpindleEncoder": "no"})),
        "spindle encoder",
    );
    assert_refused(&run(&mch, &s_fast, &json!({})), "exceeds axis rapid speed");
    let d_ok = Dump {
        op_name: "Thrd",
        tool_number: 1,
        tool_name: "T",
        rpm: 400.0,
        wcs: 1,
        ..Dump::default()
    };
    let s_ok = cnc::serialize(&dump(&tp, &d_ok));
    assert_refused(
        &run(
            &mch,
            &s_ok,
            &json!({"cycle99Iang": 40.0, "cycle99FlankAngle": 60.0}),
        ),
        "iang",
    );

    let mut recs_css = dump(
        &tp,
        &Dump {
            op_name: "Thrd",
            tool_number: 1,
            tool_name: "T",
            rpm: 400.0,
            wcs: 1,
            ..Dump::default()
        },
    );
    recs_css.insert(0, param("SurfaceSpeed", json!(150.0)));
    assert_refused(&run(&mch, &cnc::serialize(&recs_css), &json!({})), "g96");

    // Drilling refusals: off-centre, RTP <= RFP, zero peck, FRF out of range, CYCLE86,
    // CYCLE84 without pos spindle, CYCLE84 in G96, CYCLE840 without encoder & SDR=0.
    let make_cyc = |kind: CycleKind, x: f64, r: f64, hop: f64, peck: f64, css: bool| -> String {
        let mut pb = PathBuilder::new(Point3::new(15.0, 0.0, hop));
        pb.push(MoveKind::Rapid, Point3::new(x, 0.0, r), None);
        let fm = pb.moves_len();
        pb.push(MoveKind::Plunge, Point3::new(x, 0.0, -10.0), Some(500.0));
        pb.push(MoveKind::Rapid, Point3::new(x, 0.0, r), None);
        pb.push_cycle(Cycle {
            kind,
            xy: Point2::new(x, 0.0),
            r_z: r,
            bottom_z: -10.0,
            entry_z: 0.0,
            peck,
            dwell: 0.0,
            first_move: fm,
        });
        let mut recs = dump(
            &pb.finish(),
            &Dump {
                op_name: "C",
                tool_number: 1,
                tool_name: "D",
                rpm: 500.0,
                clearance_z: hop,
                retract_z: hop,
                wcs: 1,
                ..Dump::default()
            },
        );
        if css {
            recs.insert(0, param("SurfaceSpeed", json!(100.0)));
        }
        cnc::serialize(&recs)
    };
    assert_refused(
        &run(
            &mch,
            &make_cyc(CycleKind::Drill, 5.0, 2.0, 10.0, 0.0, false),
            &json!({}),
        ),
        "off the spindle axis",
    );
    assert_refused(
        &run(
            &mch,
            &make_cyc(CycleKind::Drill, 0.0, 5.0, 5.0, 0.0, false),
            &json!({}),
        ),
        "rtp",
    );
    assert_refused(
        &run(
            &mch,
            &make_cyc(CycleKind::Peck, 0.0, 2.0, 10.0, 0.0, false),
            &json!({}),
        ),
        "peck",
    );
    assert_refused(
        &run(
            &mch,
            &make_cyc(CycleKind::Peck, 0.0, 2.0, 10.0, 2.0, false),
            &json!({"cycle83Frf": 2.0}),
        ),
        "frf",
    );
    assert_refused(
        &run(
            &mch,
            &make_cyc(CycleKind::Bore, 0.0, 2.0, 10.0, 0.0, false),
            &json!({}),
        ),
        "cycle86",
    );
    assert_refused(
        &run(
            &mch,
            &make_cyc(CycleKind::Tap, 0.0, 2.0, 10.0, 0.0, false),
            &json!({"positionControlledSpindle": "no"}),
        ),
        "position-controlled spindle",
    );
    assert_refused(
        &run(
            &mch,
            &make_cyc(CycleKind::Tap, 0.0, 2.0, 10.0, 0.0, true),
            &json!({}),
        ),
        "g96",
    );
    assert_refused(
        &run(
            &mch,
            &make_cyc(CycleKind::FloatingTap, 0.0, 2.0, 10.0, 0.0, false),
            &json!({"useSpindleEncoder": "no", "cycle840Sdr": 0}),
        ),
        "sdr=3 or sdr=4",
    );

    // Non-contour blocks after G41/G42: >1 on 801T, >5 on 808D
    let non_contour_801 = format!(
        "{}\nfunction onOpen() {{ variant = \"801t\"; compOn = true; compNonContour = 0; block([\"G4\", \"F0.5\"], false); block([\"G4\", \"F0.5\"], false); }}\nfunction onClose() {{}}\n",
        cps()
    );
    assert_refused(
        &engine::run(&non_contour_801, &mch, "").expect("runs"),
        "more than 1 non-contour",
    );

    let non_contour_808 = format!(
        "{}\nfunction onOpen() {{ variant = \"808d\"; compOn = true; compNonContour = 0; for (var i = 0; i < 6; i++) block([\"G4\", \"F0.5\"], false); }}\nfunction onClose() {{}}\n",
        cps()
    );
    assert_refused(
        &engine::run(&non_contour_808, &mch, "").expect("runs"),
        "more than 5 non-contour",
    );

    // More than 5 M functions in a block
    let six_m = format!(
        "{}\nfunction onOpen() {{ variant = \"808d\"; block([\"M1\", \"M3\", \"M7\", \"M8\", \"M40\", \"M41\"]); }}\nfunction onClose() {{}}\n",
        cps()
    );
    assert_refused(
        &engine::run(&six_m, &mch, "").expect("runs"),
        "more than 5 m functions",
    );

    // Live tool / TRANSMIT / C-axis rotary move
    assert_refused(
        &run(
            &mch,
            &simple_turn(vec![param("Transmit", json!(true))]),
            &json!({}),
        ),
        "transmit",
    );
    let c_move = cnc::serialize(&[
        param("SpindleSpeed", json!(1000.0)),
        param("WorkOffset", json!(1)),
        cnc::Record::Tool {
            number: 1,
            name: "T1".into(),
        },
        cnc::Record::Section { begin: true },
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Rapid,
            x: 10.0,
            y: 0.0,
            z: 2.0,
            feed: None,
            center: None,
            ccw: false,
            plane: ArcPlane::Xz,
            abc: Some([0.0, 0.0, 45.0]),
        }),
        cnc::Record::Section { begin: false },
    ]);
    assert_refused(&run(&mch, &c_move, &json!({})), "c axis");
}
