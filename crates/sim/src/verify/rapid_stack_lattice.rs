//! The lattice of law (d7) ([`super`], #9056): the points that a leaning rapid is read at, the heights at which its bands stand on each, and the raw solid's height over each cell. Our own reading of a height field (textbook rasterization); no vendor material consulted.

use super::super::rapid_stack::StandingStock;
use super::super::tilt_band::{self, LineMeet};
use super::super::traverse_solids::top_over;
use super::Placed;

use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// The most lattice points one rapid is read at; past it the rapid is named.
const MAX_POINTS: f64 = 4_000_000.0;

/// The lattice that a rapid is read on: `nx` by `ny` cells of side `cell`, the
/// first with its corner at `(x0, y0)`. `(ix, iy)` is the place of that cell on
/// the grid of the program ahead.
pub(super) struct Lattice {
    pub(super) x0: f64,
    pub(super) y0: f64,
    pub(super) cell: f64,
    pub(super) nx: usize,
    pub(super) ny: usize,
    pub(super) ix: usize,
    pub(super) iy: usize,
}

impl Lattice {
    /// The lattice under the `placed` bands; `Ok(None)` is off the grid of the
    /// program ahead, and an error is a lattice that can not be read.
    pub(super) fn under(placed: &[Placed], stock: &StandingStock<'_>) -> Result<Option<Self>, ()> {
        let span = |f: &dyn Fn(&Placed) -> f64| placed.iter().map(f).fold(f64::INFINITY, f64::min);
        let (x0, x1) = (span(&|p| p.c.x - p.r), -span(&|p| -(p.c.x + p.r)));
        let (y0, y1) = (span(&|p| p.c.y - p.r), -span(&|p| -(p.c.y + p.r)));
        // The grid of the program ahead on its own cells, else an eighth of
        // the narrowest band over the bands' own box.
        let (ox, oy, cell, most) = match stock.prior {
            Some(p) => (p.origin().x, p.origin().y, p.cell(), (p.nx() as f64, p.ny() as f64)),
            None => (x0, y0, (span(&|p| p.band.1) / 8.0).clamp(0.2, 0.5), (f64::INFINITY, f64::INFINITY)),
        };
        if !(cell > 0.0 && [cell, ox, oy, x0, x1, y0, y1].iter().all(|v| v.is_finite())) {
            return Err(());
        }
        let first = |v: f64, o: f64| ((v - o) / cell).floor().max(0.0);
        let last = |v: f64, o: f64, n: f64| ((v - o) / cell).ceil().min(n);
        let (ix, iy) = (first(x0, ox), first(y0, oy));
        let (nx, ny) = (last(x1, ox, most.0) - ix, last(y1, oy, most.1) - iy);
        if nx < 1.0 || ny < 1.0 {
            return Ok(None);
        }
        // A corner and a centre for each cell.
        let points = (nx + 1.0) * (ny + 1.0) * 2.0;
        if points.is_nan() || points > MAX_POINTS {
            return Err(());
        }
        Ok(Some(Self { x0: ox + ix * cell, y0: oy + iy * cell, cell, nx: nx as usize, ny: ny as usize, ix: ix as usize, iy: iy as usize }))
    }
}

/// The points of a lattice, `shift` cells in from its corner: the corners of
/// the cells (0) or their centres (0.5), with the lowest and the highest height
/// at which a band stands on each. No band is `(inf, -inf)`.
pub(super) struct Points {
    pub(super) x0: f64,
    pub(super) y0: f64,
    pub(super) cell: f64,
    pub(super) nx: usize,
    pub(super) ny: usize,
    pub(super) span: Vec<(f64, f64)>,
}

impl Points {
    pub(super) fn new(l: &Lattice, shift: f64, extra: usize) -> Self {
        let (nx, ny) = (l.nx + extra, l.ny + extra);
        Self { x0: l.x0 + shift * l.cell, y0: l.y0 + shift * l.cell, cell: l.cell, nx, ny, span: vec![(f64::INFINITY, f64::NEG_INFINITY); nx * ny] }
    }

    pub(super) fn at(&self, ix: usize, iy: usize) -> Point2 {
        Point2::new(self.x0 + ix as f64 * self.cell, self.y0 + iy as f64 * self.cell)
    }

    /// Lay `p` over the points; `tops` also keeps the highest heights.
    pub(super) fn lay(&mut self, p: &Placed, tops: bool) {
        let (above, r, len) = p.band;
        let range = |c: f64, o: f64, n: usize| {
            let lo = ((c - p.r - o) / self.cell).ceil().max(0.0);
            let hi = ((c + p.r - o) / self.cell).floor().min(n as f64 - 1.0);
            if hi < lo { 0..0 } else { lo as usize..hi as usize + 1 }
        };
        let (xs, ys) = (range(p.c.x, self.x0, self.nx), range(p.c.y, self.y0, self.ny));
        // The band upside down: its lowest point is the band's highest.
        let down = [p.a[0], p.a[1], -p.a[2]];
        let col = tilt_band::lean(&p.a, above, r, len);
        for iy in ys {
            for ix in xs.clone() {
                let q = self.at(ix, iy);
                let (dx, dy) = (q.x - p.tip.x, q.y - p.tip.y);
                let low = match tilt_band::line_meets(&p.a, above, r, len, dx, dy) {
                    LineMeet::Miss => continue,
                    LineMeet::Hit { z_min } => z_min,
                    LineMeet::Enclosure { .. } => col.lo - col.dip,
                };
                let high = match tops.then(|| tilt_band::line_meets(&down, above, r, len, dx, dy)) {
                    Some(LineMeet::Hit { z_min }) => -z_min,
                    _ => col.hi + col.dip,
                };
                if let Some(s) = self.span.get_mut(iy * self.nx + ix) {
                    *s = (s.0.min(p.tip.z + low), s.1.max(p.tip.z + high));
                }
            }
        }
    }
}

/// The highest that the closed shell `solid` stands over each cell of `l`;
/// `-inf` where it does not stand.
pub(super) fn cell_tops(solid: &[Triangle], l: &Lattice) -> Vec<f64> {
    let mut tops = vec![f64::NEG_INFINITY; l.nx * l.ny];
    let half = l.cell * 0.5;
    for t in solid {
        let range = |v: [f64; 3], o: f64, n: usize| {
            let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let first = ((lo - o) / l.cell).floor() - 1.0;
            let last = ((hi - o) / l.cell).ceil() + 1.0;
            first.clamp(0.0, n as f64) as usize..last.clamp(0.0, n as f64) as usize
        };
        for iy in range([t.a.y, t.b.y, t.c.y], l.y0, l.ny) {
            for ix in range([t.a.x, t.b.x, t.c.x], l.x0, l.nx) {
                let c = Point2::new(l.x0 + (ix as f64 + 0.5) * l.cell, l.y0 + (iy as f64 + 0.5) * l.cell);
                if let (Some(z), Some(top)) = (top_over(std::iter::once(t), c, c, half), tops.get_mut(iy * l.nx + ix)) {
                    *top = top.max(z);
                }
            }
        }
    }
    tops
}
