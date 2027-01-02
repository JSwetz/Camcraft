//! #5013: the replay turns the tool as the machine does. Our own paths over our
//! own timeline.

use crate::cl::tilt_chain::Chain;
use crate::cl::{angles_to_axis, axis_to_angles, Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::sim::{script, RotRate, Script, Traverse};

/// The tool axis of a machine that turns A alone.
fn round(a: f64) -> [f64; 3] {
    let (s, c) = a.to_radians().sin_cos();
    [0.0, -s, c]
}

fn between(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    dot.clamp(-1.0, 1.0).acos().to_degrees()
}

fn path(kind: MoveKind, axes: &[[f64; 3]]) -> Toolpath {
    let at = |k: usize| Point3::new(k as f64, 0.0, 20.0);
    let feed = (kind != MoveKind::Rapid).then_some(600.0);
    Toolpath::new(axes.iter().enumerate().map(|(k, axis)| Move::new(kind, at(k), at(k + 1), feed).with_axis(*axis)).collect())
}

fn rates(chain: Chain) -> Traverse {
    let r = RotRate { normal: Some(900.0), rapid: Some(1800.0) };
    Traverse { rot: [r, r, RotRate::default()], chain, ..Traverse::default() }
}

/// The pair on ±`stroke`, B on A or A on B, each rotary in the head.
fn head(b_on_a: bool, stroke: f64) -> Chain {
    let rotary = |name: &str, dir: [f64; 3], parent: Option<&str>| {
        serde_json::json!({ "name": name, "direction": dir, "travel": [-stroke, stroke], "turnsPart": false, "parent": parent })
    };
    let (a, b) = if b_on_a { (None, Some("A")) } else { (Some("B"), None) };
    Chain::from_rotaries(&serde_json::json!([rotary("A", [1.0, 0.0, 0.0], a), rotary("B", [0.0, 1.0, 0.0], b)]))
}

/// The frames of segment `i`, its two ends too.
fn frames(sc: &Script, i: usize) -> Vec<[f64; 3]> {
    let start = if i == 0 { 0.0 } else { sc.cum[i - 1] };
    (0..=40).map(|k| sc.at(start + sc.segs[i].secs * f64::from(k) / 40.0).axis).collect()
}

/// The case of the issue: two poses on both sides of the tool along -Y. Their
/// canonical letters have B 0 and B 180, and the tool turns by 8 degrees.
#[test]
fn a_small_turn_over_the_pole_does_not_swing_the_long_way() {
    let (from, to) = (round(86.0), round(94.0));
    let far = (axis_to_angles(from)[1] - axis_to_angles(to)[1]).abs();
    assert!((far - 180.0).abs() < 1e-6, "the canonical B lies half a turn apart: {far}");
    for kind in [MoveKind::Feed, MoveKind::Rapid] {
        let sc = script([("P", &path(kind, &[from, to]))], &rates(Chain::default()));
        for axis in frames(&sc, 1) {
            let off = between(axis, from) + between(axis, to);
            assert!(off < 8.0 + 1e-3, "{kind:?}: the tool leaves the way by {} degrees", off - 8.0);
        }
    }
}

/// Twice round the bar on one rotary, the pole in one of the poses with a B of
/// float dust: the tool stays in the plane of the turn, and goes on evenly.
#[test]
fn a_rotary_pass_turns_evenly_all_the_way_round() {
    for kind in [MoveKind::Feed, MoveKind::Rapid] {
        for step in [3.75, 30.0, 75.0] {
            let n = (720.0 / step) as usize;
            let axes: Vec<_> = (1..=n).map(|k| round(step * k as f64)).map(|[_, y, z]| [1e-17, y, z]).collect();
            let sc = script([("P", &path(kind, &axes))], &rates(Chain::default()));
            for i in 0..n {
                let mut last = round(step * i as f64);
                for axis in frames(&sc, i) {
                    assert!(axis[0].abs() < 1e-9, "{kind:?}, step {step}, move {i}: out of the plane, {axis:?}");
                    assert!(between(last, axis) < step / 40.0 + 1e-3, "{kind:?}, step {step}, move {i}: a jump of {}", between(last, axis));
                    last = axis;
                }
            }
        }
    }
}

/// On a machine with the pair the replay shows the words of the program: here A has to
/// go back by nearly a whole turn at its stop, and the picture shows it.
#[test]
fn a_tilting_head_shows_the_turn_that_the_program_makes() {
    // The joints [A, 10] of a head whose A carries B.
    let pose = |a: f64| crate::cl::tilt_chain::chain_axis([a, 10.0]);
    let sc = script([("P", &path(MoveKind::Rapid, &[60.0, 120.0, 176.0, 184.0].map(pose)))], &rates(head(true, 178.0)));
    let words: Vec<_> = sc.segs.iter().map(|s| s.rot.expect("solved").1).collect();
    assert!((words[2][0] - 176.0).abs() < 0.01 && (words[3][0] - words[2][0]).abs() > 150.0, "{words:?}");
    let half = [0, 1].map(|k| (words[2][k] + words[3][k]) / 2.0);
    let mid = frames(&sc, 3)[20];
    assert!(between(mid, crate::cl::tilt_chain::chain_axis(half)) < 1e-3, "half way: {mid:?}");
    assert!(between(mid, pose(180.0)) > 60.0, "not the short way");
}

/// A machine with these rotaries: name, parent, and if it turns the part. Each one
/// turns 2000 degrees a minute.
fn machine(rotaries: &[(&str, Option<&str>, Option<bool>)]) -> Traverse {
    let of = |&(name, parent, part): &(&str, Option<&str>, Option<bool>)| {
        let direction = [f64::from(name == "A"), f64::from(name == "B"), f64::from(name == "C")];
        serde_json::json!({ "letter": name, "direction": direction, "turnsPart": part, "parent": parent, "speeds": { "normal": 2000.0, "rapid": 2000.0 } })
    };
    let rotaries: Vec<_> = rotaries.iter().map(of).collect();
    Traverse::from_machine(&serde_json::json!({ "kinematics": { "static": { "rotaries": rotaries } } }))
}

const TOOL: Option<bool> = Some(false);
const PART: Option<bool> = Some(true);

/// Two cuts of posted programs: `B-176.979` to `B178.588` on a head with C and B, and
/// `B177.477` to `B-179.159`. The control turns B by 355.6 and 356.6 degrees, the tool
/// up over the part. The replay must show that and its time, not a turn of 4 degrees.
#[test]
fn a_machine_with_b_and_no_a_shows_the_long_turn_of_the_program() {
    for (from, to) in [(-176.979, 178.588), (177.477, -179.159)] {
        for tr in [machine(&[("C", None, TOOL), ("B", Some("C"), TOOL)]), machine(&[("B", None, TOOL)]), machine(&[("B", None, PART)])] {
            let axes = [from, to].map(|b| angles_to_axis([0.0, b, 0.0]).expect("a direction"));
            for kind in [MoveKind::Feed, MoveKind::Rapid] {
                let sc = script([("P", &path(kind, &axes))], &tr);
                let turn = &sc.segs[1];
                assert!((turn.abc.0[1] - from).abs() < 1e-6 && (turn.abc.1[1] - to).abs() < 1e-6, "{kind:?}: {:?}", turn.abc);
                assert!((turn.secs - (to - from).abs() / 2000.0 * 60.0).abs() < 1e-6, "{kind:?}: {} s", turn.secs);
                assert!(frames(&sc, 1)[20][2] > 0.99, "{kind:?}: half way the tool stands up");
            }
        }
    }
}

/// Only a program for a lone A table takes the short way. No machine has no program,
/// and the replay takes the short way there too.
#[test]
fn only_no_machine_and_a_lone_a_table_take_the_short_way() {
    let (a, b, c) = (("A", None, PART), ("B", None, PART), ("C", None, PART));
    let short = [("no machine", Traverse::from_machine(&serde_json::Value::Null)), ("no rotary", machine(&[])), ("A table", machine(&[a])), ("A, not stated", machine(&[("A", None, None)]))];
    let long = [("A head", machine(&[("A", None, TOOL)])), ("B table", machine(&[b])), ("A and C", machine(&[a, c])), ("B and C", machine(&[b, c])), ("A and B, no nest", machine(&[("A", None, None), ("B", None, None)]))];
    // The canonical letters go from [86, 0] to [86, 180].
    let path = path(MoveKind::Feed, &[round(86.0), round(94.0)]);
    for (is_short, machines) in [(true, &short[..]), (false, &long[..])] {
        for (what, tr) in machines {
            let [a, b, _] = script([("P", &path)], tr).segs[1].abc.1;
            let want = if is_short { [94.0, 0.0] } else { [86.0, 180.0] };
            assert!((a - want[0]).abs() < 1e-6 && (b - want[1]).abs() < 1e-6, "{what}: A{a} B{b}");
        }
    }
}

/// The time is the time of the turn that is shown: 8 degrees, not half a turn.
#[test]
fn a_small_turn_over_the_pole_takes_a_short_time() {
    for (kind, rate) in [(MoveKind::Feed, 900.0), (MoveKind::Rapid, 1800.0)] {
        let sc = script([("P", &path(kind, &[round(86.0), round(94.0)]))], &rates(Chain::default()));
        assert!((sc.segs[1].secs - 8.0 / rate * 60.0).abs() < 1e-6, "{kind:?}: {} s", sc.segs[1].secs);
    }
}

/// On a head whose B carries A the letters are the joints: half way both have made
/// half of their turn.
#[test]
fn a_head_with_b_outside_turns_its_letters() {
    let pose = |a: f64, b: f64| angles_to_axis([a, b, 0.0]).expect("a direction");
    for kind in [MoveKind::Feed, MoveKind::Rapid] {
        let sc = script([("P", &path(kind, &[pose(20.0, 30.0), pose(60.0, 100.0)]))], &rates(head(false, 360.0)));
        let mid = sc.at(sc.cum[0] + sc.segs[1].rl / 2.0).axis;
        assert!(between(mid, pose(40.0, 65.0)) < 1e-3, "{kind:?}: {mid:?}");
    }
}

/// A pose of a head whose A carries B has two pairs of joints. The program takes the
/// pair next to the held one: B goes on past 90, and A does not turn by 180.
#[test]
fn a_tilting_head_keeps_the_branch_that_it_holds() {
    let joints = [[60.0, 80.0], [60.0, 100.0], [70.0, 110.0]];
    for kind in [MoveKind::Feed, MoveKind::Rapid] {
        let sc = script([("P", &path(kind, &joints.map(crate::cl::tilt_chain::chain_axis)))], &rates(head(true, 360.0)));
        for (seg, want) in sc.segs.iter().zip(joints) {
            let [a, b, _] = seg.rot.expect("solved").1;
            assert!((a - want[0]).abs() < 0.01 && (b - want[1]).abs() < 0.01, "{kind:?}: A{a} B{b} for {want:?}");
        }
    }
}

/// The letters go on through the way between two operations and through a move that
/// cannot be read, so the next move turns from where the last one ended.
#[test]
fn the_letters_go_on_from_move_to_move() {
    let one = path(MoveKind::Feed, &[round(86.0), round(94.0)]);
    let lost = Move::new(MoveKind::Feed, Point3::new(f64::NAN, 0.0, 0.0), Point3::new(0.0, 0.0, 30.0), Some(600.0)).with_axis(round(20.0));
    let mut moves = path(MoveKind::Feed, &[round(94.0), round(98.0)]).moves;
    moves.insert(1, lost);
    let sc = script([("one", &one), ("two", &Toolpath::new(moves))], &rates(Chain::default()));
    assert_eq!(sc.connectors, [2]);
    for pair in sc.segs.windows(2) {
        assert_eq!(pair[0].abc.1, pair[1].abc.0);
    }
    assert!((sc.segs[4].abc.1[0] - 94.0).abs() < 1e-6, "a lost move does not turn: {:?}", sc.segs[4].abc);
    assert!((sc.segs[5].secs - 4.0 / 900.0 * 60.0).abs() < 1e-6, "{} s", sc.segs[5].secs);
}

/// Each move ends in the pose that the path states, on every kind of machine.
#[test]
fn every_move_ends_in_its_own_pose() {
    let axes: Vec<_> = (0..400)
        .map(|k| {
            let (a, b) = (f64::from(k) * 37.7 % 360.0 - 180.0, f64::from(k) * 71.3 % 360.0 - 180.0);
            angles_to_axis([a, b, 0.0]).expect("a direction")
        })
        .collect();
    for (what, chain) in [("no pair", Chain::default()), ("B on A", head(true, 360.0)), ("A on B", head(false, 360.0))] {
        let sc = script([("P", &path(MoveKind::Rapid, &axes))], &rates(chain));
        for (i, want) in axes.iter().enumerate() {
            let end = frames(&sc, i)[40];
            assert!(between(end, *want) < 2e-3, "{what}, move {i}: {end:?} for {want:?}");
        }
    }
}
