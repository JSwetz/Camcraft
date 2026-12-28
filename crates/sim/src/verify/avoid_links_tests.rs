//! Unit tests for move-index remapping in [`super::elevate_rapid_links`] (#9442).

use super::{AVOID_LINK_GAP, elevate_rapid_links};
use crate::cl::{
    CompSide, CompSpan, ContourRole, Cycle, CycleKind, EdgeBreak, MarkSet, Move, MoveKind,
    PlasmaCut, ProbeTouch, Signal, SignalSpan, ThreadCycle, ThreadHand, Toolpath, TorchDwell,
    TorchSpan,
};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::verify::{AVOID_PAD, AvoidItem, AvoidSpec, Cutter, ToolGeom};

fn barrier_spec() -> AvoidSpec {
    let mesh = cube(Point3::new(-2.0, -5.0, 6.0), Point3::new(2.0, 5.0, 12.0));
    let geom = ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 20.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    };
    AvoidSpec {
        items: vec![AvoidItem {
            label: "fixture".into(),
            tris: mesh.facets.to_vec(),
            edges: Vec::new(),
        }],
        cutter: Cutter::flat(&geom),
        clearance: 1.0,
    }
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn rapid(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Rapid, a, b, None)
}

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, Some(500.0))
}

#[test]
fn elevate_rapid_links_remaps_comp_spans_and_skips_rapid_inside_comp() {
    let span1_moves = vec![feed(p(-20.0, 0.0, 2.0), p(-15.0, 0.0, 2.0)), feed(p(-15.0, 0.0, 2.0), p(-10.0, 0.0, 2.0))];
    let span2_moves = vec![feed(p(10.0, 0.0, 2.0), p(15.0, 0.0, 2.0)), feed(p(15.0, 0.0, 2.0), p(20.0, 0.0, 2.0))];
    let mut path = Toolpath::new(vec![
        rapid(p(-20.0, 0.0, 8.0), p(-20.0, 0.0, 2.0)),
        span1_moves[0],
        span1_moves[1],
        rapid(p(-10.0, 0.0, 2.0), p(-10.0, 0.0, 8.0)),
        rapid(p(-10.0, 0.0, 8.0), p(10.0, 0.0, 8.0)), // index 4: lifted over barrier (+2 moves)
        rapid(p(10.0, 0.0, 8.0), p(10.0, 0.0, 2.0)),
        span2_moves[0],
        span2_moves[1],
    ]);
    path.comps = vec![
        CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first: 1, last: 2, programmed: span1_moves },
        CompSpan { side: CompSide::Left, radius: 3.0, wear: true, first: 6, last: 7, programmed: span2_moves },
    ];
    path.breaks = vec![EdgeBreak { edge: vec![p(-15.0, 0.0, 2.0), p(-10.0, 0.0, 2.0)], depth: 0.5, slope: 1.0, volume: None }];

    let notes = elevate_rapid_links(&mut path, &barrier_spec(), None, AVOID_PAD);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(path.moves.len(), 10);
    assert_eq!((path.comps[0].first, path.comps[0].last), (1, 2));
    assert_eq!((path.comps[1].first, path.comps[1].last), (8, 9));
    assert!(path.comps.iter().all(|c| c.is_sane(&path.moves)));
    assert_eq!(path.breaks.len(), 1);
    assert!(path.moves[5].from.z >= 12.0 + 1.0 + AVOID_LINK_GAP - 1e-6);

    // A rapid inside a CompSpan is never expanded, so programmed stays in agreement.
    let inside_moves = vec![
        feed(p(-15.0, 0.0, 8.0), p(-10.0, 0.0, 8.0)),
        rapid(p(-10.0, 0.0, 8.0), p(10.0, 0.0, 8.0)),
        feed(p(10.0, 0.0, 8.0), p(15.0, 0.0, 8.0)),
    ];
    let mut inside = Toolpath::new(inside_moves.clone());
    inside.comps = vec![CompSpan {
        side: CompSide::Left,
        radius: 3.0,
        wear: false,
        first: 0,
        last: 2,
        programmed: inside_moves,
    }];
    let _ = elevate_rapid_links(&mut inside, &barrier_spec(), None, AVOID_PAD);
    assert_eq!(inside.moves.len(), 3);
    assert!(inside.comps[0].is_sane(&inside.moves));
}

#[test]
fn elevate_rapid_links_remaps_cycles_threads_probes_and_plasma() {
    let spec = barrier_spec();

    // Cycles: rapid between holes expands (+2 moves), second cycle shifts from 3 to 5.
    let mut cy_path = Toolpath::new(vec![
        rapid(p(-10.0, 0.0, 8.0), p(-10.0, 0.0, 5.0)),
        feed(p(-10.0, 0.0, 5.0), p(-10.0, 0.0, 0.0)),
        rapid(p(-10.0, 0.0, 8.0), p(10.0, 0.0, 8.0)), // lifted (+2)
        feed(p(10.0, 0.0, 5.0), p(10.0, 0.0, 0.0)),
    ]);
    cy_path.cycles = vec![
        Cycle { kind: CycleKind::Drill, xy: Point2::new(-10.0, 0.0), r_z: 5.0, bottom_z: 0.0, entry_z: 5.0, peck: 0.0, dwell: 0.0, first_move: 1, deep: None },
        Cycle { kind: CycleKind::Drill, xy: Point2::new(10.0, 0.0), r_z: 5.0, bottom_z: 0.0, entry_z: 5.0, peck: 0.0, dwell: 0.0, first_move: 3, deep: None },
    ];
    assert!(elevate_rapid_links(&mut cy_path, &spec, None, AVOID_PAD).is_empty());
    assert_eq!(cy_path.cycles[0].first_move, 1);
    assert_eq!(cy_path.cycles[1].first_move, 5);

    // Threads: both when a preceding rapid expands and when `moves[first]` itself expands.
    let mut th_path = Toolpath::new(vec![
        rapid(p(-10.0, 0.0, 8.0), p(10.0, 0.0, 8.0)), // index 0 = thread.first, lifted to 0..=2
        feed(p(10.0, 0.0, 8.0), p(10.0, 0.0, 2.0)),
        rapid(p(10.0, 0.0, 2.0), p(10.0, 0.0, 8.0)),
    ]);
    th_path.threads = vec![ThreadCycle {
        start: p(10.0, 0.0, 8.0),
        end: p(9.0, 0.0, 2.0),
        major_diameter: 20.0,
        minor_diameter: 18.0,
        lead: 1.5,
        height: 1.0,
        first_depth: 0.5,
        min_depth: 0.1,
        finish_allowance: 0.1,
        infeed_angle: 0.0,
        spring_passes: 0,
        alternating: false,
        repeat_each_depth: false,
        chip_break_dips: false,
        pull_out: 0.0,
        first: 0,
        last: 2,
        hand: ThreadHand::Right,
        start_in_air: true,
        taper: 0.0,
    }];
    assert!(elevate_rapid_links(&mut th_path, &spec, None, AVOID_PAD).is_empty());
    assert_eq!((th_path.threads[0].first, th_path.threads[0].last), (2, 4));
    assert!(th_path.threads[0].is_sane(&th_path.moves));

    // Probes: rapid before touch expands (+2), touch index shifts 1 -> 3 and stays sane.
    let mut pr_path = Toolpath::new(vec![
        rapid(p(-10.0, 0.0, 8.0), p(10.0, 0.0, 8.0)),
        feed(p(10.0, 0.0, 8.0), p(10.0, 0.0, 5.0)),
    ]);
    pr_path.probes = vec![ProbeTouch { index: 1, measure: Some(0), target: p(10.0, 0.0, 3.0) }];
    assert!(elevate_rapid_links(&mut pr_path, &spec, None, AVOID_PAD).is_empty());
    assert_eq!(pr_path.probes[0].index, 3);
    assert!(pr_path.probes[0].is_sane(&pr_path.moves));

    // Plasma: torch spans, signals, dwells, and marks (including a mark on an expanded rapid).
    let mut pl_path = Toolpath::new(vec![
        rapid(p(-10.0, 0.0, 8.0), p(10.0, 0.0, 8.0)), // index 0: lifted to 0..=2, marked at end (2)
        feed(p(10.0, 0.0, 8.0), p(15.0, 0.0, 8.0)),
        feed(p(15.0, 0.0, 8.0), p(20.0, 0.0, 8.0)),
    ]);
    pl_path.plasma = Some(PlasmaCut {
        kerf: 1.5,
        torches: vec![TorchSpan { contour: 0, role: ContourRole::Open, parent: None, on: 1, off: 2, small: None, tabbed: false }],
        signals: vec![SignalSpan { first: 1, last: 2, signal: Signal::ThcLock }],
        dwells: vec![TorchDwell { at: 2, secs: 0.25 }],
        marks: Some(MarkSet { dwell: 0.2, head: false, at: vec![0] }),
        ..PlasmaCut::default()
    });
    assert!(elevate_rapid_links(&mut pl_path, &spec, None, AVOID_PAD).is_empty());
    let pl = pl_path.plasma.as_ref().expect("plasma");
    assert_eq!((pl.torches[0].on, pl.torches[0].off), (3, 4));
    assert_eq!((pl.signals[0].first, pl.signals[0].last), (3, 4));
    assert_eq!(pl.dwells[0].at, 4);
    assert_eq!(pl.marks.as_ref().expect("marks").at, vec![2]);
    assert_eq!(pl_path.moves[2].to, p(10.0, 0.0, 8.0));
    assert!(pl.is_sane(&pl_path.moves));
}
