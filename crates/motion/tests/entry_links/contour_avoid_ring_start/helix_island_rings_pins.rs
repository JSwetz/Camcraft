//! Regression pins for review findings on #9118 (PR #9292):
//! - BLOCKER 1: main-clean job must not acquire `Crossing`.
//! - BLOCKER 2: helix entry + helix transition must not plunge into uncut stock.
//! - BLOCKER 3A/3B: flat feeds out of a helix must stay within one stepdown.
//! - SHOULD-FIX 4: same-ring own-move exclusion and opened-orbit reuse pins.
//!
//! Provenance: repro cases from PR #9292 safety-floor review; our own tests.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourFinish, Lead, contour, contour_finish_bands};

use super::super::{EPS, deepest_in, params};
use super::{assert_clean_and_one_stepdown, check};

pub(super) fn rect_loop(x0: f64, y0: f64, x1: f64, y1: f64, ccw: bool) -> Loop {
    let mut pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Point2::new(x, y)).to_vec();
    if !ccw {
        pts.reverse();
    }
    Loop::new(pts).expect("rect loop")
}

pub(super) fn pocket_with_islands(outer: (f64, f64, f64, f64), islands: &[(f64, f64, f64, f64)]) -> Region {
    let mut loops = vec![rect_loop(outer.0, outer.1, outer.2, outer.3, true)];
    for &(x0, y0, x1, y1) in islands {
        loops.push(rect_loop(x0, y0, x1, y1, false));
    }
    Region::new(loops).expect("pocket with islands")
}

/// Deepest stock engagement of any `MoveKind::Plunge` move (mm), on a 0.25 mm
/// height grid read 0.05 mm inside the tool radius.
pub(super) fn deepest_plunge_in(t: &Toolpath, top: f64, r: f64) -> (f64, usize) {
    const CELL: f64 = 0.25;
    const HALF: f64 = 25.0;
    const INSET: f64 = 0.05;
    let n = ((2.0 * HALF) / CELL) as usize;
    let mut h = vec![top; n * n];
    let reach = r - INSET;
    let under = |x: f64, y: f64| -> Vec<usize> {
        let at = |i: usize| -HALF + (i as f64 + 0.5) * CELL;
        let span = |v: f64| {
            let lo = ((v - reach + HALF) / CELL).floor().max(0.0) as usize;
            let hi = ((v + reach + HALF) / CELL).ceil().max(0.0) as usize;
            lo..hi.min(n)
        };
        let mut cells = Vec::new();
        for j in span(y) {
            for i in span(x) {
                if (at(i) - x).hypot(at(j) - y) <= reach {
                    cells.push(j * n + i);
                }
            }
        }
        cells
    };
    let mut worst = (0.0_f64, 0usize);
    for (k, m) in t.moves.iter().enumerate() {
        let mut cuts = Vec::new();
        for (a, b) in m.segments3(0.01) {
            let steps = ((b.x - a.x).hypot(b.y - a.y) / CELL).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let z = a.z + u * (b.z - a.z);
                if z < top {
                    cuts.push((under(a.x + u * (b.x - a.x), a.y + u * (b.y - a.y)), z));
                }
            }
        }
        if m.kind == MoveKind::Plunge {
            for (cells, z) in &cuts {
                for &c in cells {
                    if h[c] - z > worst.0 {
                        worst = (h[c] - z, k);
                    }
                }
            }
        }
        for (cells, z) in &cuts {
            for &c in cells {
                h[c] = h[c].min(*z);
            }
        }
    }
    worst
}

/// BLOCKER 1: 40x40 pocket, island X0..8 Y2..10, D4, inside, climb, Helix entry +
/// Helix transition, radius 6 (min 1), CW, stock to leave 0.3, stepdown 3,
/// bottom -8, plunge height 1, Retract level link, Clearance pass link, arc lead 2.
#[test]
fn blocker1_main_clean_helix_job_has_no_crossing() {
    let r = pocket_with_islands((-20.0, -20.0, 20.0, 20.0), &[(0.0, 2.0, 8.0, 10.0)]);
    let mut p = params(Entry3D::Helix, Lead::Arc { radius: 2.0 }, Link::Retract);
    p.tool_diameter = 4.0;
    p.climb = true;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Clearance;
    p.helix_radius = 6.0;
    p.links.approach.helix_min_radius = 1.0;
    p.links.approach.helix_cw = true;
    p.stock_to_leave = 0.3;
    p.stepdown = 3.0;
    p.bottom_z = -8.0;
    p.links.approach.plunge_height = 1.0;
    let t = contour(&r, &p).expect("blocker 1 job");
    assert_clean_and_one_stepdown(&t, &r, &p, "blocker 1");
}

/// BLOCKER 2: 40x40 pocket, island X0..4 Y-2..2, D6, Helix entry + transition,
/// radius 6, CW, stepdown 4, bottom -11, finish 0.3 (1 pass, 1 spring),
/// plunge height 1, KeepDown level link, Retract pass link, arc lead 2.
#[test]
fn blocker2_helix_job_has_no_plunge_into_solid() {
    let r = pocket_with_islands((-20.0, -20.0, 20.0, 20.0), &[(0.0, -2.0, 4.0, 2.0)]);
    let mut p = params(Entry3D::Helix, Lead::Arc { radius: 2.0 }, Link::KeepDown);
    p.tool_diameter = 6.0;
    p.climb = true;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Retract;
    p.helix_radius = 6.0;
    p.links.approach.helix_cw = true;
    p.stepdown = 4.0;
    p.bottom_z = -11.0;
    p.links.approach.plunge_height = 1.0;
    let finish = ContourFinish { allowance: 0.3, passes: 1, spring_passes: 1 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("blocker 2 job");
    assert!(t.is_chained() && t.all_finite(), "blocker 2: path must stay chained and finite");
    let warnings = check(&t, &r, &p);
    assert!(warnings.is_empty(), "blocker 2: expected no verify warnings, got: {warnings:#?}");
    let [_, (rapid, j)] = deepest_in(&t, p.top_z, p.tool_diameter * 0.5, 0);
    assert!(rapid <= EPS, "blocker 2: rapid move {j} in {rapid:.3} mm of stock");
    assert!(
        !t.notes.iter().any(|n| n.contains("second dive")),
        "blocker 2: unexpected second dive note: {:#?}",
        t.notes
    );
    let (plunge_depth, pk) = deepest_plunge_in(&t, p.top_z, p.tool_diameter * 0.5);
    assert!(
        plunge_depth <= EPS,
        "blocker 2: plunge move {pk} cut {plunge_depth:.3} mm into uncut stock"
    );
}

/// BLOCKER 3A: island X-6..2 Y-3..5 in pocket X-20..14 Y-14..14, D6, Plunge entry,
/// Helix transition r=3, pitch 1.5, stepdown 3, bottom -11, finish 0.5 (2 passes),
/// conventional, CCW, plunge height 2, Retract links, arc lead 2.
#[test]
fn blocker3a_helix_transition_flat_cut_stays_within_one_stepdown() {
    let r = pocket_with_islands((-20.0, -14.0, 14.0, 14.0), &[(-6.0, -3.0, 2.0, 5.0)]);
    let mut p = params(Entry3D::Plunge, Lead::Arc { radius: 2.0 }, Link::Retract);
    p.tool_diameter = 6.0;
    p.climb = false;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::Retract;
    p.helix_radius = 3.0;
    p.links.helix_pitch = 1.5;
    p.links.approach.helix_cw = false;
    p.stepdown = 3.0;
    p.bottom_z = -11.0;
    p.links.approach.plunge_height = 2.0;
    let finish = ContourFinish { allowance: 0.5, passes: 2, spring_passes: 0 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("blocker 3A job");
    assert_clean_and_one_stepdown(&t, &r, &p, "blocker 3A");
}

/// BLOCKER 3B: two islands X-11..-3 and X4..12, Y-5..5, in 40x40 pocket, D6,
/// Ramp entry, Helix transition r=6 (min 1), stepdown 2, bottom -8,
/// finish 0.3 (1 pass, 1 spring), conventional, CCW, plunge height 2,
/// Clearance level link, KeepDown pass link, perpendicular lead 3.
#[test]
fn blocker3b_two_islands_helix_transition_stays_within_one_stepdown() {
    let r = pocket_with_islands((-20.0, -20.0, 20.0, 20.0), &[(-11.0, -5.0, -3.0, 5.0), (4.0, -5.0, 12.0, 5.0)]);
    let mut p = params(Entry3D::Ramp, Lead::Perpendicular { length: 3.0 }, Link::Clearance);
    p.tool_diameter = 6.0;
    p.climb = false;
    p.links.transition = Some(Entry3D::Helix);
    p.links.pass = Link::KeepDown;
    p.helix_radius = 6.0;
    p.links.approach.helix_min_radius = 1.0;
    p.links.approach.helix_cw = false;
    p.stepdown = 2.0;
    p.bottom_z = -8.0;
    p.links.approach.plunge_height = 2.0;
    let finish = ContourFinish { allowance: 0.3, passes: 1, spring_passes: 1 };
    let t = contour_finish_bands(&r, None, &p, &finish, None).expect("blocker 3B job");
    assert_clean_and_one_stepdown(&t, &r, &p, "blocker 3B");
}
