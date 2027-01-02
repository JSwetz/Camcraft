//! The strip of a leaning band ([`super::Strip`], #9692) against the whole circle of it: the
//! same heights on each point, bit for bit, from fewer reads.

use super::*;

use crate::cl::normalize_axis;

/// A small deterministic generator (no dependency): uniform in `lo..hi`.
struct Rng(u64);

impl Rng {
    fn of(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * (((self.0 >> 11) as f64) / ((1u64 << 53) as f64))
    }
}

fn placed(tip: Point3, a: [f64; 3], band: Band) -> Placed<'static> {
    let col = tilt_band::lean(&a, band.0, band.1, band.2);
    Placed { tip, a, band, flutes: None, c: Point2::new(tip.x + col.off.0, tip.y + col.off.1), r: col.r }
}

fn points(cell: f64, side: f64) -> Points {
    let n = (side / cell) as usize;
    Points { x0: -0.5 * side, y0: -0.5 * side, cell, nx: n, ny: n, span: vec![(f64::INFINITY, f64::NEG_INFINITY); n * n], top: vec![0.0; n * n] }
}

/// The heights of `p` read at each point of its circle, as `lay` read them before #9692.
fn whole_circle(to: &mut Points, p: &Placed<'_>) -> usize {
    let mut reads = 0;
    for iy in 0..to.ny {
        for ix in 0..to.nx {
            let q = to.at(ix, iy);
            if (q.x - p.c.x).abs() > p.r || (q.y - p.c.y).abs() > p.r {
                continue;
            }
            reads += 1;
            if let Some((low, high)) = p.span(q) {
                let s = &mut to.span[iy * to.nx + ix];
                *s = (s.0.min(low), s.1.max(high));
            }
        }
    }
    reads
}

/// `lay` and the whole circle give the same bits; returns the reads of each.
fn same(p: &Placed<'_>, cell: f64, side: f64, what: &str) -> (usize, usize) {
    let (mut fast, mut whole) = (points(cell, side), points(cell, side));
    let reads = fast.rows(p).into_iter().map(|(_, xs)| xs.len()).sum();
    fast.lay(p);
    let all = whole_circle(&mut whole, p);
    let bits = |s: &[(f64, f64)]| s.iter().map(|v| (v.0.to_bits(), v.1.to_bits())).collect::<Vec<_>>();
    assert_eq!(bits(&fast.span), bits(&whole.span), "{what}");
    (reads, all)
}

#[test]
fn a_leaning_band_stands_on_the_same_points_as_its_whole_circle() {
    let mut g = Rng(9692);
    let (mut hits, mut reads, mut all) = (0, 0, 0);
    for k in 0..400 {
        // From an upright axis to one under the level, and each way round.
        let (t, az) = (if k % 4 == 0 { g.of(0.0, 0.05) } else { g.of(0.0, 2.0) }, g.of(0.0, std::f64::consts::TAU));
        let a = normalize_axis([t.sin() * az.cos(), t.sin() * az.sin(), t.cos()]).expect("an axis");
        let tip = Point3::new(g.of(-15.0, 15.0), g.of(-15.0, 15.0), g.of(-5.0, 5.0));
        let band = (g.of(0.0, 10.0), if k % 7 == 0 { 0.0 } else { g.of(0.01, 6.0) }, g.of(0.1, 40.0));
        let p = placed(tip, a, band);
        let (fast, whole) = same(&p, 0.5, 60.0, &format!("{k}: {a:?} {band:?} at {tip:?}"));
        let mut at = points(0.5, 60.0);
        at.lay(&p);
        hits += at.span.iter().filter(|s| s.0.is_finite()).count();
        (reads, all) = (reads + fast, all + whole);
    }
    assert!(hits > 10_000, "the bands stand on the lattice: {hits}");
    assert!(reads < all, "fewer reads: {reads} of {all}");
}

#[test]
fn a_band_along_the_lattice_or_with_no_direction_is_read_in_full() {
    // Points of the lattice at the border of the band: a graze is a hit.
    let tip = Point3::new(-10.0, 0.0, 0.0);
    for a in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.6, 0.0, 0.8], [0.0, 0.6, -0.8]] {
        for r in [0.0, 0.5, 3.0] {
            same(&placed(tip, a, (0.0, r, 20.0)), 0.5, 60.0, &format!("{a:?} r {r}"));
        }
    }
    // An axis that is no direction gives the heights of its column: no point of the circle is left out.
    let (zero, c) = ([0.0; 3], Point2::new(0.0, 0.0));
    let p = Placed { tip, a: zero, band: (0.0, 3.0, 20.0), flutes: None, c, r: 12.0 };
    assert!(p.strip().is_none());
    let (fast, whole) = same(&p, 0.5, 60.0, "no direction");
    assert_eq!(fast, whole);
}

/// The two ends of one solution are the low end of the band and, upside down, its high end.
#[test]
fn one_solution_gives_the_two_ends_of_a_band() {
    use tilt_band::{line_meets, LineMeet};
    let mut g = Rng(17);
    let mut hits = 0;
    for k in 0..20_000 {
        let (t, az) = (if k % 5 == 0 { 0.0 } else { g.of(0.0, 3.1) }, g.of(0.0, std::f64::consts::TAU));
        let a = if k % 11 == 0 { [1.0, 0.0, 0.0] } else { [t.sin() * az.cos(), t.sin() * az.sin(), t.cos()] };
        let (above, r, len, dx, dy) = (g.of(-3.0, 10.0), g.of(0.0, 6.0), g.of(0.1, 30.0), g.of(-12.0, 12.0), g.of(-12.0, 12.0));
        let low = line_meets(&a, above, r, len, dx, dy);
        let high = line_meets(&[a[0], a[1], -a[2]], above, r, len, dx, dy);
        match (tilt_band::line_span_raw(&a, above, r, len, dx, dy), low, high) {
            (LineSpan::Hit { z_min, z_max }, LineMeet::Hit { z_min: lo }, LineMeet::Hit { z_min: hi }) => {
                assert!(z_min == lo && z_max == -hi, "{a:?}: {z_min}..{z_max}, not {lo}..{}", -hi);
                hits += 1;
            }
            (LineSpan::Miss, LineMeet::Miss, LineMeet::Miss) => {}
            _ => panic!("{a:?} at {dx}, {dy}: one reads a hit and the other a miss"),
        }
    }
    assert!(hits > 1_000, "{hits}");
}

/// A point with no stock over it is left alone, and each other one is read. No number is stock.
#[test]
fn a_point_with_no_stock_over_it_is_not_read() {
    let p = placed(Point3::new(0.0, 0.0, 0.0), [1.0, 0.0, 0.0], (0.0, 3.0, 20.0));
    let (mut part, mut whole) = (points(0.5, 60.0), points(0.5, 60.0));
    for (i, top) in part.top.iter_mut().enumerate() {
        *top = [f64::NEG_INFINITY, f64::NAN, -50.0][i % 3];
    }
    part.lay(&p);
    whole.lay(&p);
    let mut left = 0;
    for (i, (a, b)) in part.span.iter().zip(&whole.span).enumerate() {
        let none = (f64::INFINITY, f64::NEG_INFINITY);
        assert_eq!(*a, if i % 3 == 0 { none } else { *b });
        left += usize::from(i % 3 == 0 && *b != none);
    }
    assert!(left > 100, "the band stands on points with no stock: {left}");
}

#[test]
fn a_long_level_flute_reads_its_strip_alone() {
    // The flute of the swarf tests, 60 mm on a radius of 3 mm: 6 mm of the 66 mm of its circle.
    let half = std::f64::consts::FRAC_1_SQRT_2;
    for a in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [half, half, 0.0]] {
        let p = placed(Point3::new(-30.0 * a[0], -30.0 * a[1], 0.0), a, (0.0, 3.0, 60.0));
        let (reads, all) = same(&p, 0.5, 80.0, &format!("{a:?}"));
        assert!(reads * 4 < all, "{a:?}: {reads} reads of {all}");
    }
}
