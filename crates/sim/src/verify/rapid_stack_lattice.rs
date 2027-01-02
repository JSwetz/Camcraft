//! The lattice of law (d7) ([`super`], #9056): the points that a leaning rapid is read at, the heights at which its bands stand on each, and the raw solid's height over each cell. Our own reading of a height field (textbook rasterization); no vendor material consulted.

use super::super::rapid_stack::StandingStock;
use super::super::tilt_band::{self, LineSpan};
use super::super::traverse_solids::top_over;
use super::flutes::Flutes;
use super::Band;

use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

use std::ops::Range;

/// The most lattice points one rapid is read at; past it the rapid is named.
const MAX_POINTS: f64 = 4_000_000.0;

/// One band at one place: the plan circle `c`, `r` holds all of it.
pub(super) struct Placed<'f> {
    pub(super) tip: Point3,
    pub(super) a: [f64; 3],
    pub(super) band: Band,
    /// The flutes inside the band, where it is their cylinder.
    pub(super) flutes: Option<&'f Flutes>,
    pub(super) c: Point2,
    pub(super) r: f64,
}

impl Placed<'_> {
    /// The lowest point of the band's rim ([`tilt_band`]'s `w = -h`), which is
    /// a corner that falls between the points of a lattice. `None` upright,
    /// where the whole disc is that low.
    pub(super) fn lowest(&self) -> Option<Point3> {
        if let Some(f) = self.flutes {
            return f.lowest((self.tip, self.a));
        }
        let ([ax, ay, az], (above, r, len)) = (self.a, self.band);
        let h = ax.hypot(ay);
        let s = if az >= 0.0 { above } else { above + len };
        // h = (Z - az a) / sin: its plan part is -az (ax, ay) / sin.
        let out = s + r * az / h;
        let p = Point3::new(self.tip.x + ax * out, self.tip.y + ay * out, self.tip.z + s * az - r * h);
        (h > 0.0 && p.is_finite()).then_some(p)
    }

    /// The heights at which the band stands on `q`, `None` beside it.
    pub(super) fn span(&self, q: Point2) -> Option<(f64, f64)> {
        let (above, r, len) = self.band;
        let (dx, dy) = (q.x - self.tip.x, q.y - self.tip.y);
        if let Some(f) = self.flutes {
            return f.span(&self.a, dx, dy).map(|(lo, hi)| (self.tip.z + lo, self.tip.z + hi));
        }
        let (low, high) = match tilt_band::line_span_raw(&self.a, above, r, len, dx, dy) {
            LineSpan::Miss => return None,
            LineSpan::Hit { z_min, z_max } => (z_min, z_max),
            LineSpan::Enclosure { .. } => {
                let col = tilt_band::lean(&self.a, above, r, len);
                (col.lo - col.dip, col.hi + col.dip)
            }
        };
        Some((self.tip.z + low, self.tip.z + high))
    }

    /// The strip that holds the plan of the band, where it leans enough to be
    /// narrower than its circle. `None` is a band that is read over the circle.
    fn strip(&self) -> Option<Strip> {
        let ([ax, ay, az], (above, r, len)) = (self.a, self.band);
        let h2 = ax * ax + ay * ay;
        let numbers = [self.tip.x, self.tip.y, above, r, len].iter().all(|v| v.is_finite());
        if !(numbers && h2 >= LEANS && (h2 + az * az - 1.0).abs() <= 1e-9) {
            return None;
        }
        let r = r.abs();
        let at = |s: f64| (self.tip.x + s * ax, self.tip.y + s * ay);
        Some(Strip { from: at(above), to: at(above + len), r: r + STRIP_SLACK * r.max(1.0) })
    }

    /// The top of the whole band.
    pub(super) fn top(&self) -> f64 {
        let col = tilt_band::lean(&self.a, self.band.0, self.band.1, self.band.2);
        self.tip.z + col.hi + col.dip
    }

    /// The highest that the band stands over its own lowest point `low`. That
    /// point is at the border, so the line can miss the band there: `low` alone.
    pub(super) fn high_over(&self, low: Point3) -> f64 {
        self.span(Point2::new(low.x, low.y)).map_or(low.z, |s| s.1.max(low.z))
    }
}

/// The least `sin^2` of a lean whose strip is read. Under it the strip is as wide as
/// the circle, and a graze ([`tilt_band`]) can stand farther out than the slack.
const LEANS: f64 = 1e-3;
/// What a strip is wider than its band, for each mm of the radius (1 mm at the least).
/// At [`LEANS`] a graze that counts as a hit stands out by 5e-4 of that, and rounding is far less.
const STRIP_SLACK: f64 = 1e-3;

/// The plan of a leaning band: all that is within `r` of the axis `from..to`.
struct Strip {
    from: (f64, f64),
    to: (f64, f64),
    r: f64,
}

impl Strip {
    /// The ends in X of a part of the line at `y` that holds all of the strip on
    /// it; `None` where the strip does not come to it.
    fn row(&self, y: f64) -> Option<(f64, f64)> {
        let ((x0, y0), (dx, dy)) = (self.from, (self.to.0 - self.from.0, self.to.1 - self.from.1));
        // The part of the axis that is within `r` of the line.
        let (lo, hi) = if dy == 0.0 {
            if (y - y0).abs() > self.r { (1.0, 0.0) } else { (0.0, 1.0) }
        } else {
            let (s, t) = ((y - self.r - y0) / dy, (y + self.r - y0) / dy);
            (s.min(t).max(0.0), s.max(t).min(1.0))
        };
        let (a, b) = (x0 + lo * dx, x0 + hi * dx);
        (lo <= hi).then_some((a.min(b) - self.r, a.max(b) + self.r))
    }
}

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
    /// program ahead, and an error is a lattice that can not be read. `cell` is
    /// [`cell_of`] the bands.
    pub(super) fn under<'p, 'f: 'p>(placed: impl Iterator<Item = &'p Placed<'f>> + Clone, stock: &StandingStock<'_>, cell: f64) -> Result<Option<Self>, ()> {
        let span = |f: &dyn Fn(&Placed<'_>) -> f64| placed.clone().map(f).fold(f64::INFINITY, f64::min);
        let (x0, x1) = (span(&|p| p.c.x - p.r), -span(&|p| -(p.c.x + p.r)));
        let (y0, y1) = (span(&|p| p.c.y - p.r), -span(&|p| -(p.c.y + p.r)));
        // The grid of the program ahead on its own cells, else the bands' own box.
        let (ox, oy, most) = match stock.prior {
            Some(p) => (p.origin().x, p.origin().y, (p.nx() as f64, p.ny() as f64)),
            None => (x0, y0, (f64::INFINITY, f64::INFINITY)),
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

    /// The corners of the plan box that holds each point.
    pub(super) fn plan(&self) -> (Point2, Point2) {
        let far = |o: f64, n: usize| o + (n as f64 + 1.0) * self.cell;
        (Point2::new(self.x0 - self.cell, self.y0 - self.cell), Point2::new(far(self.x0, self.nx), far(self.y0, self.ny)))
    }
}

/// The side of a cell: that of the program ahead, else an eighth of the radius of the
/// `narrowest` band.
pub(super) fn cell_of(stock: &StandingStock<'_>, narrowest: f64) -> f64 {
    stock.prior.map_or_else(|| (narrowest / 8.0).clamp(0.2, 0.5), |p| p.cell())
}

/// The height of the stock ahead of this path over each cell of a lattice.
pub(super) struct Tops<'s> {
    stock: &'s StandingStock<'s>,
    l: &'s Lattice,
    /// The raw solid's, without a program ahead.
    raw: Option<Vec<f64>>,
    cap: f64,
}

impl<'s> Tops<'s> {
    pub(super) fn new(stock: &'s StandingStock<'s>, l: &'s Lattice, cap: f64) -> Self {
        Self { stock, l, raw: stock.solid.map(|s| cell_tops(s, l)), cap }
    }

    /// Over cell `(ix, iy)`: `-inf` beside the lattice, and no number is not read.
    pub(super) fn cell(&self, ix: usize, iy: usize) -> f64 {
        let l = self.l;
        if ix >= l.nx || iy >= l.ny {
            return f64::NEG_INFINITY;
        }
        match (self.stock.prior, &self.raw) {
            (Some(p), _) => p.top_at(l.ix + ix, l.iy + iy),
            (None, Some(tops)) => tops.get(iy * l.nx + ix).copied().unwrap_or(f64::NAN),
            (None, None) => self.cap,
        }
    }

    /// The highest over the cells round the corner `(ix, iy)`: a higher top is never less
    /// stock. No number is stock to the cap.
    pub(super) fn round(&self, ix: usize, iy: usize) -> f64 {
        let of = |dx: usize, dy: usize| ix.checked_sub(dx).zip(iy.checked_sub(dy)).map_or(f64::NEG_INFINITY, |(x, y)| self.cell(x, y));
        [of(0, 0), of(1, 0), of(0, 1), of(1, 1)].into_iter().map(|z| if z.is_nan() { f64::INFINITY } else { z }).fold(f64::NEG_INFINITY, f64::max)
    }
}

/// The points of a lattice, `shift` cells in from its corner: the corners of
/// the cells (0) or their centres (0.5), with the lowest and the highest height
/// at which a band stands on each. No band is `(inf, -inf)`. A point with no stock
/// over it (`top` is `-inf`) is not read: its heights strike nothing.
pub(super) struct Points {
    pub(super) x0: f64,
    pub(super) y0: f64,
    pub(super) cell: f64,
    pub(super) nx: usize,
    pub(super) ny: usize,
    pub(super) span: Vec<(f64, f64)>,
    /// The height of the stock over each point.
    pub(super) top: Vec<f64>,
}

impl Points {
    /// The corners of the cells of `l`, each under the highest stock round it.
    pub(super) fn corners(l: &Lattice, tops: &Tops<'_>) -> Self {
        Self::new(l, 0.0, 1, |ix, iy| tops.round(ix, iy))
    }

    /// The centres of the cells of `l`, each under the stock of its own cell.
    pub(super) fn centres(l: &Lattice, tops: &Tops<'_>) -> Self {
        Self::new(l, 0.5, 0, |ix, iy| tops.cell(ix, iy))
    }

    fn new(l: &Lattice, shift: f64, extra: usize, top: impl Fn(usize, usize) -> f64) -> Self {
        let (nx, ny) = (l.nx + extra, l.ny + extra);
        let top = (0..ny).flat_map(|iy| (0..nx).map(move |ix| (ix, iy))).map(|(ix, iy)| top(ix, iy)).collect();
        Self { x0: l.x0 + shift * l.cell, y0: l.y0 + shift * l.cell, cell: l.cell, nx, ny, span: vec![(f64::INFINITY, f64::NEG_INFINITY); nx * ny], top }
    }

    pub(super) fn at(&self, ix: usize, iy: usize) -> Point2 {
        Point2::new(self.x0 + ix as f64 * self.cell, self.y0 + iy as f64 * self.cell)
    }

    /// The points that `p` can stand on: for each row `iy` its first and its last `ix`, in
    /// the circle of `p` and, for a leaning band, in its strip. A point beside them has no span.
    fn rows(&self, p: &Placed<'_>) -> Vec<(usize, Range<usize>)> {
        let (cell, nx, ny) = (self.cell, self.nx, self.ny);
        let range = move |from: f64, to: f64, o: f64, n: usize| {
            let lo = ((from - o) / cell).ceil().max(0.0);
            let hi = ((to - o) / cell).floor().min(n as f64 - 1.0);
            if hi < lo { 0..0 } else { lo as usize..hi as usize + 1 }
        };
        let (xs, ys) = (range(p.c.x - p.r, p.c.x + p.r, self.x0, nx), range(p.c.y - p.r, p.c.y + p.r, self.y0, ny));
        let Some(strip) = p.strip() else { return ys.map(|iy| (iy, xs.clone())).collect() };
        let row = |iy: usize| {
            let (from, to) = strip.row(self.at(0, iy).y)?;
            let own = range(from, to, self.x0, nx);
            Some((iy, own.start.max(xs.start)..own.end.min(xs.end)))
        };
        ys.filter_map(row).collect()
    }

    /// Lay `p` over the points.
    pub(super) fn lay(&mut self, p: &Placed<'_>) {
        for (iy, xs) in self.rows(p) {
            for ix in xs {
                if self.top.get(iy * self.nx + ix) == Some(&f64::NEG_INFINITY) {
                    continue;
                }
                let Some((low, high)) = p.span(self.at(ix, iy)) else { continue };
                if let Some(s) = self.span.get_mut(iy * self.nx + ix) {
                    *s = (s.0.min(low), s.1.max(high));
                }
            }
        }
    }
}

/// The highest that the closed shell `solid` stands over each cell of `l`;
/// `-inf` where it does not stand.
fn cell_tops(solid: &[Triangle], l: &Lattice) -> Vec<f64> {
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

#[cfg(test)]
#[path = "rapid_stack_lattice_tests.rs"]
mod tests;
