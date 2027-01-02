//! #9692: the proof that two places are on one part is read one time for a body and its uncut stock, and never given to another one.
//! Provenance: our own fixtures.

use super::*;
use crate::geometry::cube;
use crate::stock_sim::Dexel;

/// A block of 40 x 40 x 20 that is cut away from X `end` on.
fn body(end: f64) -> Arc<Body> {
    let dex = Dexel::block(0.0, 0.0, 40.0, 40.0, 20.0, 0.5).expect("a grid");
    let tops: Vec<f64> = (0..dex.nx * dex.ny).map(|k| if dex.center(k % dex.nx, k / dex.nx).x > end { f64::NEG_INFINITY } else { 20.0 }).collect();
    Arc::new(Body::on_floor(dex.with_tops(&tops), 0.0))
}

fn uncut(x: f64) -> Vec<Vec<Triangle>> {
    vec![cube(Point3::new(0.0, 0.0, 0.0), Point3::new(x, 40.0, 20.0)).facets.to_vec()]
}

/// The farthest whole millimetre along X at which the part still meets itself.
fn reach(solid: &Solid) -> i32 {
    (0..45).filter(|by| solid.meets_itself([f64::from(*by), 0.0])).max().unwrap_or(-1)
}

#[test]
fn a_solid_is_read_one_time_for_its_body_and_its_uncut_stock() {
    clear();
    let reads = || SOLID_READS.with(Cell::get);
    let start = reads();
    let whole = body(40.0);
    let first = solid(&whole, uncut(40.0));
    assert!(Arc::ptr_eq(&first, &solid(&whole, uncut(40.0))), "the same answer");
    assert_eq!(reads() - start, 1, "one body, one read");

    // Another body, and another uncut stock of the same body: each has its own answer, in each order.
    let cut = body(25.0);
    let wide = reach(&first);
    for _ in 0..2 {
        for (b, x) in [(&cut, 40.0), (&whole, 25.0), (&whole, 40.0)] {
            let kept = reach(&solid(b, uncut(x)));
            assert_eq!(kept, reach(&Solid::of(b, &uncut(x))), "the uncut stock is {x} wide");
            assert_eq!(kept < wide, !(Arc::ptr_eq(b, &whole) && x == 40.0), "{kept} and {wide}, the uncut stock is {x} wide");
        }
    }
    assert_eq!(reads() - start, 3, "three pairs, three reads");

    // A body with the same cuts is not the same body, and a closed document leaves nothing.
    let _ = solid(&body(40.0), uncut(40.0));
    assert_eq!(reads() - start, 4, "another body");
    clear();
    let _ = solid(&whole, uncut(40.0));
    assert_eq!(reads() - start, 5, "after the document was closed");
}

/// No more than [`CAP`] are kept, and those of a body that is gone go first.
#[test]
fn the_solids_are_bounded() {
    clear();
    let bodies: Vec<_> = (0..CAP + 3).map(|i| body(20.0 + i as f64)).collect();
    bodies.iter().for_each(|b| drop(solid(b, uncut(40.0))));
    assert_eq!(SOLIDS.with(|s| s.borrow().len()), CAP);
    drop(bodies);
    let _ = solid(&body(40.0), uncut(40.0));
    assert_eq!(SOLIDS.with(|s| s.borrow().len()), 1);
}
