//! #6481: full-disc entry proof from the project's whole-cell stock law (#6224)
//! and elementary enclosing discs. No vendor material consulted.

use crate::cl::{Move, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{Columns, Dexel, SimOp, auto_cell, simulate_sure};

/// Radial space beyond the cutter, as for proved drill columns.
pub const CLEARANCE: f64 = 0.1;
// Allow for both passes rounding to machine words (0.00254 mm per axis
// for four-place inch output), and for the geometry lattice.
const MARGIN: f64 = 0.01;

struct Sweep {
    at: Point2,
    reach: f64,
    kind: &'static str,
}

impl Sweep {
    /// Bound the complete descent at its lowest Z. A helix needs the
    /// entire orbit, even when both endpoints have the same XY.
    fn of(m: &Move, radius: f64) -> Option<Self> {
        let a = m.from;
        let b = m.to;
        let (at, kind) = match m.arc {
            Some(arc) if arc.plane.is_xy() => (arc.center, "helix"),
            Some(_) => return None,
            None => {
                let kind = if a.x == b.x && a.y == b.y {
                    "plunge"
                } else {
                    "ramp"
                };
                (
                    Point2::new(a.x * 0.5 + b.x * 0.5, a.y * 0.5 + b.y * 0.5),
                    kind,
                )
            }
        };
        let dist = |p: Point3| (p.x - at.x).hypot(p.y - at.y);
        let reach = dist(a).max(dist(b)) + radius + CLEARANCE + MARGIN;
        reach.is_finite().then_some(Self { at, reach, kind })
    }

    fn outside(&self, lo: Point3, hi: Point3, allowance: f64) -> bool {
        let dx = (lo.x - self.at.x).max(self.at.x - hi.x).max(0.0);
        let dy = (lo.y - self.at.y).max(self.at.y - hi.y).max(0.0);
        dx.hypot(dy) > self.reach + allowance
    }

    fn cleared(&self, grid: &Dexel, z: f64) -> bool {
        // prior_surface visits cell centres. Include every cell that
        // touches the disc, with no credit for a partial cell outside
        // the grid. A sampled rest grid cannot supply this proof.
        let r = self.reach;
        let q = self.at;
        if !(q.x - r >= grid.x0
            && q.x + r <= grid.x0 + grid.cell * grid.nx as f64
            && q.y - r >= grid.y0
            && q.y + r <= grid.y0 + grid.cell * grid.ny as f64)
        {
            return false;
        }
        let padded = r + grid.cell * std::f64::consts::FRAC_1_SQRT_2;
        super::prior_surface(&Columns::of_grid(grid), q, padded)
            .is_some_and(|top| top.is_finite() && top <= z)
    }
}

/// Check the final upright path in setup coordinates. The optional prior
/// must be the sure replay of an analytic box in that same frame. Only
/// a square end mill may credit its own full-radius cuts here.
pub fn check(
    path: &Toolpath,
    radius: f64,
    stock: Option<(Point3, Point3)>,
    allowance: Option<f64>,
    prior: Option<&Dexel>,
    flat: bool,
) -> Result<(), (Point3, String)> {
    let mut replay = None;
    let mut start = 0;
    for (i, m) in path.moves.iter().enumerate() {
        let p = m.to;
        let refuse = |why: &str| {
            (
                p,
                format!(
                    "Air Only refused move {} at X {:.4} Y {:.4} Z {:.4} mm: {why}",
                    i + 1,
                    p.x,
                    p.y,
                    p.z
                ),
            )
        };
        if !m.is_finite()
            || m.axis.is_some()
            || m.rotary.is_some()
            || !(radius.is_finite() && radius > 0.0)
        {
            return Err(refuse(
                "use an upright path and a finite positive tool diameter",
            ));
        }
        // CL splits vertical arcs at their Z extrema. No descending
        // move, even a rapid or the last leg of a link, is exempt.
        if p.z >= m.from.z {
            continue;
        }
        let Some(((lo, hi), pad)) = stock.zip(allowance).filter(|((l, h), gap)| {
            l.is_finite()
                && h.is_finite()
                && h.x > l.x
                && h.y > l.y
                && h.z > l.z
                && gap.is_finite()
                && *gap >= 0.0
        }) else {
            return Err(refuse("set stock with known bounds and mesh accuracy"));
        };
        if p.z > hi.z + pad + MARGIN {
            continue;
        }
        let Some(sweep) = Sweep::of(m, radius) else {
            return Err(refuse(
                "cannot prove this arc clear. Use a vertical entry outside the stock",
            ));
        };
        if sweep.outside(lo, hi, pad) || prior.is_some_and(|g| sweep.cleared(g, p.z)) {
            continue;
        }
        // Lazily extend the replay only up to the move BEFORE this
        // descent. A ramp or plunge may never acquit itself.
        if flat && i > start {
            if replay.is_none() {
                let cell = auto_cell(radius, hi.x - lo.x + 2.0 * pad, hi.y - lo.y + 2.0 * pad);
                let grid = match prior {
                    Some(g) => g.clone(),
                    None => Dexel::block(
                        lo.x - pad,
                        lo.y - pad,
                        hi.x + pad,
                        hi.y + pad,
                        hi.z + pad,
                        cell,
                    )
                    .map_err(|e| refuse(&format!("cannot bound the stock: {e}")))?,
                };
                replay = Some(grid);
            }
            if let Some(grid) = &mut replay {
                let op = SimOp {
                    moves: &path.moves[start..i],
                    radius,
                    ball: false,
                    cone: None,
                    corner: None,
                };
                simulate_sure(grid, &[op])
                    .map_err(|e| refuse(&format!("cannot prove prior cuts: {e}")))?;
                start = i;
                if sweep.cleared(grid, p.z) {
                    continue;
                }
            }
        }
        return Err(refuse(&format!(
            "the {} has no proved air column for the cutter plus {CLEARANCE:.3} mm radial clearance. \
             Use an Outside start with an Arc lead on an open side or clear a wider column to this depth first",
            sweep.kind
        )));
    }
    Ok(())
}

#[cfg(test)]
#[path = "air_only_tests.rs"]
mod tests;
