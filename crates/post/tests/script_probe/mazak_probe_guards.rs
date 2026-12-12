//! #4344, #4531 (item 5): the Mazak probe blocks. The `#3000` alarms use
//! numbers of 21 or more, so the control shows our message, and a G31
//! skip move (a touch or a protected positioning move) is never written
//! while cutter compensation is engaged.
//! Provenance: MAZATROL MATRIX EIA/ISO programming manual for machining
//! centres (#3000 alarm numbers 1-20 show a fixed system message; G31
//! with cutter compensation active is a program error, pdf p351), as the
//! audits of #4130 and #4531 read it; our recorded probe stream and an
//! original synthetic stream.
//! Gate map: covers assets/posts/mazak.cps (alarmUnless, onProbeMove,
//! onProbeGuard, onProbeResult), camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::post::engine;
use serde_json::Value;

const MAZAK: &str = include_str!("../../../../assets/posts/mazak.cps");

/// The number of each `#3000=n(TEXT)` alarm block, with its text.
fn alarms(program: &str) -> Vec<(u32, String)> {
    program
        .lines()
        .filter_map(|line| line.strip_prefix("#3000="))
        .map(|rest| {
            let (n, text) = rest.split_once('(').expect("an alarm carries its message");
            (n.parse().expect("a numeric alarm"), text.trim_end_matches(')').to_string())
        })
        .collect()
}

#[test]
fn mazak_probe_alarms_use_numbers_of_21_or_more() {
    let stream = std::fs::read_to_string(recorded::stream_path("probe")).expect("the recorded probe stream");
    let out = engine::run_with(MAZAK, &Value::Null, &stream, &Value::Null).expect("Mazak probe posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let found = alarms(&out.program);
    for kind in ["PROBE NO CONTACT", "PROBE HIT ON POSITIONING", "OUT OF TOLERANCE"] {
        assert!(found.iter().any(|(_, t)| t.contains(kind)), "the fixture writes a {kind} alarm:\n{}", out.program);
    }
    for (n, text) in &found {
        assert!(*n >= 21, "#3000={n} ({text}): alarm numbers 1-20 show a fixed system message, not ours:\n{}", out.program);
    }
    // Each kind keeps its own number, so the operator can tell them apart.
    for (n, text) in &found {
        for (m, other) in &found {
            let same_kind = |a: &str, b: &str| a.contains("OUT OF TOLERANCE") && b.contains("OUT OF TOLERANCE") || a == b;
            assert_eq!(n == m, same_kind(text, other), "#3000={n} ({text}) and #3000={m} ({other})");
        }
    }
}

/// A finishing contour that engages G41, then a probing touch while the
/// compensation is still engaged, then the cancel.
const COMP_THEN_TOUCH: &str = "; HSMW-CNC v1
PARAM OperationName Contour1
PARAM SpindleSpeed 3000.000000
PARAM ClearancePlane 20.000000
PARAM RetractPlane 5.000000
TOOL 1 MILL-6
SECTION
Rapid X 0 Y 0 Z 20000
Rapid X 0 Y 0 Z 5000
Feed X 0 Y 0 Z -1000 F 300000
COMP LEFT 3000
Feed X 10000 Y 0 Z -1000 F 300000
TOUCH 20000 0 -1000 EXPECT 15000 0 -1000 F 300000 M -
COMP OFF
Feed X 20000 Y 10000 Z -1000 F 300000
Rapid X 20000 Y 10000 Z 20000
ENDSECTION
";

/// The same, with a protected positioning move (`GUARD`, written as a
/// G31 skip block too, #174) where the touch was.
fn comp_then_guard() -> String {
    COMP_THEN_TOUCH.replace("TOUCH 20000 0 -1000 EXPECT 15000 0 -1000 F 300000 M -", "GUARD 20000 0 -1000 F 300000")
}

#[test]
fn mazak_g31_with_cutter_compensation_engaged_is_refused() {
    let guard = comp_then_guard();
    assert!(guard.contains("\nGUARD "), "{guard}");
    // Each kind of G31 block has its own refusal, named by its move.
    for (stream, what) in [(COMP_THEN_TOUCH, "a probing move"), (guard.as_str(), "a protected probe move")] {
        let out = engine::run_with(MAZAK, &Value::Null, stream, &Value::Null).expect("post engine");
        assert!(
            out.warnings.iter().any(|w| w.starts_with(what) && w.contains("G31") && w.contains("cutter compensation")),
            "{what}: a G31 skip block with G41/G42 active is a program error, refused by name: {:?}\n{}",
            out.warnings,
            out.program
        );
        let mut comp = false;
        let mut g31s = 0;
        for line in out.program.lines() {
            let words: Vec<&str> = line.split('(').next().unwrap_or("").split_whitespace().collect();
            if words.contains(&"G41") || words.contains(&"G42") {
                comp = true;
            }
            if words.contains(&"G40") {
                comp = false;
            }
            g31s += usize::from(words.contains(&"G31"));
            assert!(!(comp && words.contains(&"G31")), "{what}: G31 written under active compensation: `{line}`\n{}", out.program);
        }
        assert_eq!(g31s, 0, "{what}: the refused skip block is not written:\n{}", out.program);
    }
}
