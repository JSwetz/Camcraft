//! #6549: the stock top a staged Face reads, over every place its final path cuts.
//! Provenance: our own rule; the reading is #5641's remaining-stock maximum over a box.

use super::super::{GenError, Loop, Point2, Region};
use crate::cl::{MoveKind, Toolpath};

/// How many times the Face is staged again before it refuses.
const SETTLE_TRIES: usize = 4;

/// The box of the facer's own (turned) region grown by twice the tool
/// diameter, turned back: where the rows, their overrun and their turns
/// stand. A run-on to air can leave it; [`settle`] reads that too.
pub(in crate::operation) fn face_reach(laid: &Region, turn: f64, d: f64) -> Result<Region, GenError> {
    let Some((lo, hi)) = laid.bounds() else { return Ok(Region::empty()) };
    super::super::boundary_turn::turn_region(&rect(lo, hi, 2.0 * d)?, -turn)
}

fn rect(lo: Point2, hi: Point2, g: f64) -> Result<Region, GenError> {
    let corners = vec![
        Point2::new(lo.x - g, lo.y - g),
        Point2::new(hi.x + g, lo.y - g),
        Point2::new(hi.x + g, hi.y + g),
        Point2::new(lo.x - g, hi.y + g),
    ];
    Ok(Region::new(vec![Loop::new(corners)?])?)
}

/// Where `path` can meet material, grown by `g`: the box of every move
/// that is not a rapid, and of every rapid that goes down. `None` for a
/// path with no such move.
fn swept(path: &Toolpath, g: f64) -> Result<Option<Region>, GenError> {
    let mut b: Option<(Point2, Point2)> = None;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid || m.to.z < m.from.z) {
        for p in [m.from, m.to] {
            let (lo, hi) = b.get_or_insert((Point2::new(p.x, p.y), Point2::new(p.x, p.y)));
            *lo = Point2::new(lo.x.min(p.x), lo.y.min(p.y));
            *hi = Point2::new(hi.x.max(p.x), hi.y.max(p.y));
        }
    }
    b.map(|(lo, hi)| rect(lo, hi, g)).transpose()
}

/// The staged Face (#6549 review): `face(top)` is the whole Face, run-on
/// to air included, staged from stock top `top`. The first try reads the
/// stock that earlier operations left over `reach` (`read`; `None` reads
/// as the raw top `raw`). The stock is then read again over every place
/// the final path cuts, grown by `grow`; when that stands higher, the Face
/// is staged again from it. So no level bites deeper than the stepdown
/// into stock that the earlier operations left beside the region.
pub(in crate::operation) fn settle(
    reach: &Region,
    grow: f64,
    raw: Option<f64>,
    mut read: impl FnMut(&Region) -> Option<f64>,
    mut face: impl FnMut(Option<f64>) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    let mut top = read(reach).or(raw);
    for _ in 0..SETTLE_TRIES {
        let path = face(top)?;
        let Some(cut) = swept(&path, grow)? else { return Ok(path) };
        let over = read(&cut.union(reach)?).or(raw);
        if over.is_none() && top.is_some() {
            return Err(GenError::Invalid("Face cannot read the stock top under its entry run-on".into()));
        }
        // `None` (no stock top known) is the lowest: a known top restages.
        if over <= top {
            return Ok(path);
        }
        top = over;
    }
    Err(GenError::Invalid("Face cannot settle the stock top under its entry run-on: the stock that earlier operations left keeps rising".into()))
}
