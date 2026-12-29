//! #9580: which closed chains stand inside a broken outline, so that their nesting is not sure.
//! Provenance: hand-built sketches of our own.

use super::common::*;
use camcraft_geometry::drawing::{Entity2D, LayeredEntity as LayeredPrimitive};
use camcraft_geometry::sketch_chains::{ChainOptions, Unsure, chain, unsure_roles};

/// The default join tolerance, in millimetres.
const TOL: f64 = 0.01;

/// The layers of the closed chains that are not sure, sorted.
fn unsure(input: &[LayeredPrimitive]) -> Vec<String> {
    let chains = chain(input, ChainOptions::default()).unwrap();
    let roles = unsure_roles(input, &chains, TOL);
    let mut out: Vec<String> = chains
        .closed
        .iter()
        .filter(|c| roles.of(c.id).is_some())
        .map(|c| c.layer.clone())
        .collect();
    out.sort();
    out
}

fn path(layer: &str, pts: &[(f64, f64)]) -> Vec<LayeredPrimitive> {
    pts.windows(2)
        .map(|w| line(layer, w[0].0, w[0].1, w[1].0, w[1].1))
        .collect()
}

/// The 100 x 80 plate on layer `outer`; its last side stops `gap` before the corner.
fn plate(gap: f64) -> Vec<LayeredPrimitive> {
    path(
        "outer",
        &[
            (0.0, 0.0),
            (100.0, 0.0),
            (100.0, 80.0),
            (0.0, 80.0),
            (0.0, gap),
        ],
    )
}

fn with(
    mut input: Vec<LayeredPrimitive>,
    more: impl IntoIterator<Item = LayeredPrimitive>,
) -> Vec<LayeredPrimitive> {
    input.extend(more);
    input
}

fn hole(x: f64, y: f64) -> LayeredPrimitive {
    circle("hole", x, y, 5.0)
}

/// `input` turned by `angle` about the origin, and moved.
fn turned(input: &[LayeredPrimitive], angle: f64) -> Vec<LayeredPrimitive> {
    let (s, c) = angle.sin_cos();
    let at = |q: camcraft_geometry::geo2d::Point2| {
        p(c * q.x - s * q.y + 300.0, s * q.x + c * q.y - 200.0)
    };
    input
        .iter()
        .map(|item| LayeredPrimitive {
            layer: item.layer.clone(),
            primitive: match item.primitive {
                Entity2D::Line { start, end } => Entity2D::Line {
                    start: at(start),
                    end: at(end),
                },
                Entity2D::Circle { center, radius } => Entity2D::Circle {
                    center: at(center),
                    radius,
                },
                Entity2D::Arc {
                    center,
                    radius,
                    start_angle,
                    sweep_angle,
                } => Entity2D::Arc {
                    center: at(center),
                    radius,
                    start_angle: start_angle + angle,
                    sweep_angle,
                },
            },
        })
        .collect()
}

#[test]
fn a_hole_in_an_open_outline_is_unsure_and_names_the_layer_and_a_place() {
    for gap in [0.05, 2.0, 79.0] {
        let input = with(plate(gap), [hole(50.0, 40.0)]);
        let chains = chain(&input, ChainOptions::default()).unwrap();
        let roles = unsure_roles(&input, &chains, TOL);
        let Some(Unsure::Inside { layer: "outer", at }) = roles.of(chains.closed[0].id) else {
            panic!("gap {gap}: {roles:?}")
        };
        assert!(at == chains.open[0].start, "gap {gap}: {at:?}");
    }
    // Each place in the plate, also near the side that is not there.
    for (x, y) in [
        (6.0, 6.0),
        (94.0, 6.0),
        (94.0, 74.0),
        (6.0, 74.0),
        (6.0, 40.0),
    ] {
        assert_eq!(
            unsure(&with(plate(79.0), [hole(x, y)])),
            ["hole"],
            "{x},{y}"
        );
    }
}

#[test]
fn a_hole_in_an_outline_that_branches_is_unsure() {
    let stub = line("outer", 100.0, 80.0, 120.0, 80.0);
    assert_eq!(
        unsure(&with(plate(0.0), [stub, hole(50.0, 40.0)])),
        ["hole"]
    );
}

#[test]
fn a_hole_in_a_round_outline_is_unsure_also_near_the_arc() {
    // The rim is open by 0.1 radian at (50, 0).
    let rim = arc("outer", 0.0, 0.0, 50.0, 0.05, std::f64::consts::TAU - 0.1);
    for x in [0.0, 30.0, 44.95] {
        assert_eq!(unsure(&[rim.clone(), hole(x, 0.0)]), ["hole"], "{x}");
        assert_eq!(unsure(&[rim.clone(), hole(-x, 0.0)]), ["hole"], "-{x}");
    }
}

#[test]
fn an_outline_that_is_open_in_many_places_is_found() {
    // Each side stops 3 mm before each corner: four pieces, none near the next one.
    let sides = [
        line("outer", 3.0, 0.0, 97.0, 0.0),
        line("outer", 100.0, 3.0, 100.0, 77.0),
        line("outer", 97.0, 80.0, 3.0, 80.0),
        line("outer", 0.0, 77.0, 0.0, 3.0),
    ];
    assert_eq!(
        unsure(&with(sides.to_vec(), [hole(50.0, 40.0), hole(10.0, 10.0)])),
        ["hole", "hole"]
    );
}

#[test]
fn a_good_drawing_with_lines_that_are_no_outline_is_sure() {
    let good = with(plate(0.0), [hole(50.0, 40.0)]);
    assert_eq!(unsure(&good), [""; 0]);
    // Centre lines through the hole, a dimension with its two extension lines, a line that is
    // drawn twice, and a loop with a side within the join tolerance.
    let centre = [
        line("c", 40.0, 40.0, 60.0, 40.0),
        line("c", 50.0, 30.0, 50.0, 50.0),
    ];
    let dimension = path(
        "d",
        &[(0.0, 81.0), (0.0, 95.0), (100.0, 95.0), (100.0, 81.0)],
    );
    let twice = [line("outer", 0.0, 0.0, 100.0, 0.0)];
    let small = path(
        "small",
        &[
            (200.0, 0.0),
            (210.0, 0.0),
            (210.0, 0.002),
            (210.0, 9.0),
            (200.0, 0.0),
        ],
    );
    // Four bend lines round the hole: the sheet itself is closed.
    let bends = [
        line("b", 30.0, 0.5, 30.0, 79.5),
        line("b", 70.0, 0.5, 70.0, 79.5),
        line("b", 0.5, 20.0, 99.5, 20.0),
        line("b", 0.5, 60.0, 99.5, 60.0),
    ];
    for more in [&centre[..], &dimension, &twice, &small, &bends] {
        assert_eq!(
            unsure(&with(good.clone(), more.iter().cloned())),
            [""; 0],
            "{more:?}"
        );
    }
    let all = [&centre[..], &dimension, &twice, &small, &bends].concat();
    assert_eq!(unsure(&with(good, all)), [""; 0]);
}

#[test]
fn a_part_beside_a_broken_outline_is_sure() {
    let beside = rect("part", 120.0, 0.0, 50.0, 40.0);
    let input = with(plate(0.05), beside);
    assert_eq!(unsure(&with(input, [hole(50.0, 40.0)])), ["hole"]);
}

#[test]
fn a_broken_ring_inside_a_good_plate_makes_only_its_island_unsure() {
    // The window of the plate is open by 0.5 mm; an island stands in it, and a hole beside it.
    let window = path(
        "window",
        &[
            (20.0, 20.0),
            (60.0, 20.0),
            (60.0, 60.0),
            (20.0, 60.0),
            (20.0, 20.5),
        ],
    );
    let input = with(
        with(plate(0.0), window),
        [circle("island", 40.0, 40.0, 5.0), hole(80.0, 40.0)],
    );
    assert_eq!(unsure(&input), ["island"]);
}

#[test]
fn the_reading_does_not_depend_on_the_direction_of_the_drawing() {
    let broken = with(plate(2.0), [hole(50.0, 40.0), hole(8.0, 8.0)]);
    let good = with(
        plate(0.0),
        [hole(50.0, 40.0), line("c", 40.0, 40.0, 60.0, 40.0)],
    );
    for k in 0..24 {
        let angle = f64::from(k) * 0.27;
        assert_eq!(unsure(&turned(&broken, angle)), ["hole", "hole"], "{angle}");
        assert_eq!(unsure(&turned(&good, angle)), [""; 0], "{angle}");
    }
}

/// Two centre lines that cross at (`x`, `y`) and go `half` to each side.
fn cross(x: f64, y: f64, half: f64) -> Vec<LayeredPrimitive> {
    vec![
        line("marks", x - half, y, x + half, y),
        line("marks", x, y - half, x, y + half),
    ]
}

/// The same mark as four lines from the middle.
fn star(x: f64, y: f64, half: f64) -> Vec<LayeredPrimitive> {
    [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
        .map(|(i, j)| line("marks", x, y, x + i * half, y + j * half))
        .to_vec()
}

/// Review 1 of #9616: crossed centre lines are no outline, however far they end past the rim.
#[test]
fn a_part_with_centre_marks_is_sure() {
    const OVER: [f64; 15] = [
        0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 15.0, 20.0, 25.0, 30.0, 40.0,
    ];
    for r in [5.0, 8.0, 12.0, 30.0, 60.0] {
        for over in OVER {
            for marks in [cross(70.0, 40.0, r + over), star(70.0, 40.0, r + over)] {
                let input = with(marks, [circle("outer", 70.0, 40.0, r)]);
                assert_eq!(unsure(&input), [""; 0], "r {r} + {over}");
                let input = turned(&input, 0.4);
                assert_eq!(unsure(&input), [""; 0], "r {r} + {over}, turned");
            }
        }
    }
    // A square part, and centre lines that are drawn as dashes with their gaps.
    let square = rect("outer", 0.0, 0.0, 40.0, 40.0);
    let long = cross(20.0, 20.0, 35.0);
    assert_eq!(unsure(&with(square.clone(), long)), [""; 0]);
    let dashes = [(-15.0, 15.0), (17.0, 19.0), (21.0, 55.0)];
    let dashed = dashes.iter().flat_map(|&(a, b)| {
        [
            line("marks", a, 20.0, b, 20.0),
            line("marks", 20.0, a, 20.0, b),
        ]
    });
    assert_eq!(unsure(&with(square, dashed)), [""; 0]);
}

/// The marks of the parts round a part are no outline of it.
#[test]
fn a_sheet_of_parts_with_centre_marks_is_sure() {
    let mut input = Vec::new();
    for i in 0..5 {
        for j in 0..5 {
            let (x, y) = (f64::from(i) * 20.0, f64::from(j) * 20.0);
            input.push(circle("outer", x, y, 5.0));
            input.extend(cross(x, y, 9.0));
        }
    }
    assert_eq!(unsure(&input), [""; 0]);
}

/// The hole of a good flange stays sure when the centre mark is drawn from the middle, so that
/// its lines are one lost piece.
#[test]
fn a_hole_beside_a_centre_mark_in_a_good_part_is_sure() {
    let input = with(
        star(0.0, 0.0, 60.0),
        [circle("outer", 0.0, 0.0, 50.0), hole(15.0, 15.0)],
    );
    assert_eq!(unsure(&input), [""; 0]);
}

/// A mark takes no outline away, and a side that the hole breaks is no mark.
#[test]
fn a_hole_with_centre_marks_in_a_broken_outline_is_unsure() {
    for gap in [0.05, 2.0, 79.0] {
        for (x, y) in [(50.0, 40.0), (8.0, 8.0), (92.0, 40.0)] {
            for marks in [cross(x, y, 9.0), star(x, y, 9.0)] {
                let input = with(with(plate(gap), [hole(x, y)]), marks);
                assert_eq!(unsure(&input), ["hole"], "gap {gap}, {x},{y}");
            }
        }
        // The hole goes through the side at x = 100, and through the side at y = 0.
        for (x, y) in [(97.0, 40.0), (50.0, 3.0)] {
            let input = with(plate(gap), [hole(x, y)]);
            assert_eq!(unsure(&input), ["hole"], "gap {gap}, {x},{y}");
        }
    }
}

/// A corner of the outline that is in the hole is a corner too: a hexagon with a gap of 4 mm in
/// the middle of each side, and a hole over its corner (50, 0).
#[test]
fn a_hole_over_a_corner_of_a_broken_outline_is_unsure() {
    let corner = |k: i32| {
        let (s, c) = (f64::from(k) * std::f64::consts::FRAC_PI_3).sin_cos();
        (50.0 * c, 50.0 * s)
    };
    let mut input = vec![circle("hole", 45.0, 0.0, 5.5)];
    for k in 0..6 {
        let (a, b) = (corner(k), corner(k + 1));
        let at = |t: f64| (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
        input.extend(path("outer", &[a, at(0.46)]));
        input.extend(path("outer", &[at(0.54), b]));
    }
    assert_eq!(unsure(&input), ["hole"]);
}

/// Inside a good frame, the free ends within 1 mm make one broken outline.
#[test]
fn pieces_with_near_ends_are_one_outline_in_a_good_frame() {
    // Each side stops `gap` before each corner, so two free ends stand 1.41 `gap` apart.
    let window = |gap: f64| {
        let (lo, hi) = (20.0 + gap, 60.0 - gap);
        [
            line("window", lo, 20.0, hi, 20.0),
            line("window", 60.0, lo, 60.0, hi),
            line("window", hi, 60.0, lo, 60.0),
            line("window", 20.0, hi, 20.0, lo),
        ]
    };
    for (gap, says) in [(0.6, vec!["island"]), (0.8, vec![])] {
        let input = with(with(plate(0.0), window(gap)), [circle("island", 40.0, 40.0, 5.0)]);
        assert_eq!(unsure(&input), says, "gap {gap}");
    }
}

/// A good outline that is drawn twice is still a good outline.
#[test]
fn a_repeat_of_the_whole_outline_is_no_broken_one() {
    let twice = with(plate(0.0), plate(0.0));
    assert_eq!(unsure(&with(twice, [hole(50.0, 40.0)])), [""; 0]);
}

/// Lines along the four sides of a part and past its corners, as the cut lines of a sheet are.
/// Each corner stands on two of them, and a line through a point has no side there.
#[test]
fn lines_along_the_sides_of_a_part_are_no_outline_round_it() {
    let along = [
        line("cut", -10.0, 0.0, 60.0, 0.0),
        line("cut", -10.0, 40.0, 60.0, 40.0),
        line("cut", 0.0, -10.0, 0.0, 50.0),
        line("cut", 50.0, -10.0, 50.0, 50.0),
    ];
    let part = rect("part", 0.0, 0.0, 50.0, 40.0);
    assert_eq!(unsure(&with(part, along)), [""; 0]);
}

/// Review 1 of #9616: 2,001 closed and 5,000 open chains took 48 s in a release build, because
/// each chain was sampled for each line. The limit is wide: it holds a debug build on a busy host.
#[test]
fn a_sheet_with_many_holes_and_lines_is_read_fast() {
    let mut input = rect("outer", -10.0, -10.0, 1020.0, 420.0);
    input.extend((0..2000).map(|i| {
        let (x, y) = (f64::from(i % 50) * 20.0, f64::from(i / 50) * 10.0);
        circle("hole", x, y, 3.0)
    }));
    input.extend((0..5000).map(|i| {
        let (x, y) = (f64::from(i % 100) * 10.0, f64::from(i / 100) * 8.0 + 0.5);
        line("text", x, y, x + 1.5, y + 1.0)
    }));
    let chains = chain(&input, ChainOptions::default()).unwrap();
    assert_eq!((chains.closed.len(), chains.open.len()), (2001, 5000));
    let start = std::time::Instant::now();
    let roles = unsure_roles(&input, &chains, TOL);
    let took = start.elapsed();
    assert!(roles.is_empty(), "{roles:?}");
    assert!(took.as_secs() < 30, "{took:?}");
}

#[test]
fn a_drawing_over_the_work_limit_has_no_sure_chain() {
    // 60 000 free lines round 200 holes: over the limit of steps.
    let mut input: Vec<LayeredPrimitive> = (0..60_000)
        .map(|i| f64::from(i) * std::f64::consts::TAU / 60_000.0)
        .map(|a| {
            line(
                "fan",
                900.0 * a.cos(),
                900.0 * a.sin(),
                1000.0 * a.cos(),
                1000.0 * a.sin(),
            )
        })
        .collect();
    input.extend((0..200).map(|i| {
        circle(
            "hole",
            f64::from(i % 20) * 20.0,
            f64::from(i / 20) * 20.0,
            5.0,
        )
    }));
    let chains = chain(&input, ChainOptions::default()).unwrap();
    let roles = unsure_roles(&input, &chains, TOL);
    assert_eq!(chains.closed.len(), 200);
    assert!(
        chains
            .closed
            .iter()
            .all(|c| matches!(roles.of(c.id), Some(Unsure::Unread(_)))),
        "{roles:?}"
    );
}
