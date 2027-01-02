//! #10017: the exact span of a swept band is never shorter than what the band has at any
//! place of its travel. Our own random bands; no vendor material consulted.

use super::*;

/// The case of the audit of PR #9812: the search began at Z 28.730, and the band is on the
/// line from Z 26.768.
#[test]
fn a_short_chord_at_the_end_of_the_travel_is_in_the_span() {
    let a = [0.072_957_187_689_569_55, 0.345_181_058_618_329_5, -0.935_696_150_219_481_4];
    let (from, to) = (Point3::new(0.0, 0.0, 0.0), Point3::new(-28.814_421_4, -8.360_094_5, 31.316_110_8));
    let q = Point2::new(-34.775_637_6, 7.740_425_4);
    let (s0, len) = (0.691_778_9, 6.850_548_1);
    let (lo, hi) = swept_cyl_span_clipped(from, to, a, s0, s0 + len, 15.971_192_4, q, Reading::Exact).expect("the band is on the line");
    assert!(lo <= 26.768 + 1e-3 && hi >= 29.887 - 1e-3, "{lo} to {hi}");
}

/// Each group of leans: at 201 places of the travel the band on the line is in the span.
#[test]
fn the_exact_span_holds_the_band_at_each_place_of_the_travel() {
    let mut seed = 0x1_0017u64;
    let mut next = move |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 11) as f64) / ((1u64 << 53) as f64)
    };
    for (least, most) in [(1.0, 85.0), (90.0, 178.0), (1e-4, 1.0)] {
        let (mut read, mut worst) = (0, 0.0f64);
        for _ in 0..12_000 {
            let (sin, cos) = next(least, most).to_radians().sin_cos();
            let (y, x) = next(0.0, std::f64::consts::TAU).sin_cos();
            let a = [sin * x, sin * y, cos];
            let (s0, len, r) = (next(0.0, 30.0), next(0.5, 30.0), next(0.5, 20.0));
            let to = Point3::new(next(-40.0, 40.0), next(-40.0, 40.0), next(-40.0, 40.0));
            // Lines near the skin of the band: a short chord is the one that is missed.
            let (t, s) = (next(0.0, 1.0), next(s0, s0 + len));
            let (dy, dx) = next(0.0, std::f64::consts::TAU).sin_cos();
            let q = Point2::new(t * to.x + s * a[0] + r * dx, t * to.y + s * a[1] + r * dy);
            let at = |k: i32| {
                let t = f64::from(k) / 200.0;
                line_span(&a, s0, r, len, q.x - t * to.x, q.y - t * to.y).map(|(lo, hi)| (t * to.z + lo, t * to.z + hi))
            };
            let Some((lo, hi)) = (0..=200).filter_map(at).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { continue };
            read += 1;
            let span = swept_cyl_span_clipped(Point3::new(0.0, 0.0, 0.0), to, a, s0, s0 + len, r, q, Reading::Exact);
            worst = worst.max(span.map_or(f64::INFINITY, |(l, h)| (l - lo).max(hi - h)));
        }
        assert!(read > 5_000, "{read} lines");
        assert!(worst <= 1e-6, "{least} to {most} degrees: {worst} mm too short");
    }
}
