//! Tool-centre cuts extracted from earlier operations for the V2 2D Contour
//! (#7774): XY arc flattening and cut-run extraction inside `walls` at or below
//! a given Z level. Provenance: split verbatim from `contour_v2.rs` to obey the
//! 400-line file rule.

use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;

/// How far (mm) a flattened arc of an earlier pass may sit from its circle.
const FLAT_TOL: f64 = 0.0005;
/// Two heights or radii this near are one (mm).
pub(super) const SAME: f64 = 1e-6;

/// The points of an XY arc move, chords within [`FLAT_TOL`] of it.
pub(super) fn flattened(m: &Move) -> Option<Vec<Point2>> {
    let (from, to) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
    let Some(arc) = m.arc.as_ref() else { return Some(vec![from, to]) };
    if !arc.plane.is_xy() {
        return None;
    }
    let c = arc.center;
    let r = (from.x - c.x).hypot(from.y - c.y);
    let a0 = (from.y - c.y).atan2(from.x - c.x);
    let a1 = (to.y - c.y).atan2(to.x - c.x);
    let tau = std::f64::consts::TAU;
    let mut sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
    if sweep == 0.0 {
        sweep = if arc.ccw { tau } else { -tau };
    }
    if !(r.is_finite() && r > FLAT_TOL && sweep.is_finite()) {
        return Some(vec![from, to]);
    }
    let step = 2.0 * (1.0 - FLAT_TOL / r).acos();
    let n = (sweep.abs() / step).ceil().clamp(1.0, 1e5) as usize;
    let mut out: Vec<Point2> = (0..n)
        .map(|k| {
            let a = a0 + sweep * (k as f64) / (n as f64);
            Point2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    out.push(to);
    Some(out)
}

/// The tool-centre cuts of `passes` on the cut side of `walls` at or below
/// `z` (inside them, or for an outside contour outside them and inside the
/// stock, #7775), as polylines in cut order, and the least leave of the
/// passes that cut. A rapid, a move above `z` or off that side, a tilted
/// move and a vertical-plane arc prove nothing and are left out.
pub(super) fn cuts_at(passes: &[super::WallPass], on_side: &dyn Fn(Point2) -> bool, z: f64) -> (Vec<Vec<Point2>>, f64) {
    let mut cuts: Vec<Vec<Point2>> = Vec::new();
    let mut leave = f64::INFINITY;
    for pass in passes {
        let mut run: Vec<Point2> = Vec::new();
        for m in &pass.moves {
            let upright = m.axis.is_none_or(|[x, y, k]| x.abs() <= SAME && y.abs() <= SAME && k > 0.0);
            let pts = (m.kind != MoveKind::Rapid && upright && m.from.z <= z + SAME && m.to.z <= z + SAME)
                .then(|| flattened(m))
                .flatten()
                .filter(|p| p.iter().all(|q| on_side(*q)));
            let Some(mut pts) = pts else {
                flush(&mut cuts, &mut run);
                continue;
            };
            pts.dedup_by(|a, b| (a.x - b.x).hypot(a.y - b.y) <= SAME);
            if pts.len() < 2 {
                continue;
            }
            if run.last().zip(pts.first()).is_none_or(|(a, b)| (a.x - b.x).hypot(a.y - b.y) > SAME) {
                flush(&mut cuts, &mut run);
                run = pts;
            } else {
                run.extend(pts.into_iter().skip(1));
            }
            leave = leave.min(pass.leave);
        }
        flush(&mut cuts, &mut run);
    }
    (cuts, leave)
}

fn flush(cuts: &mut Vec<Vec<Point2>>, run: &mut Vec<Point2>) {
    if run.len() > 1 {
        cuts.push(std::mem::take(run));
    }
    run.clear();
}
