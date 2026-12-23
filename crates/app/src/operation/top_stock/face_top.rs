//! #6549: the stock top a staged Face reads, under every place its final path cuts.
//! Provenance: our own rule; the reading is #5641's remaining-stock maximum over a
//! region, read over the disc swept by the tool (the Minkowski sum of `Region::sweep`).

use super::super::{GenError, Point2, Region};
use crate::cl::{MoveKind, Toolpath};

/// How many times the Face is staged again before it refuses.
const SETTLE_TRIES: usize = 4;

/// The chord tolerance (mm) of the arcs of the path when it is swept. A
/// chord lies inside its arc by at most this, so the sweep radius grows by
/// it too: the swept region never misses a place the tool reaches.
const CHORD_TOL: f64 = 0.005;

/// The facer's own (turned) region, turned back: where the first try reads
/// the stock (#8152). Rows, overrun, turns and a run-on to air that leave
/// it are read by [`settle`] over the path itself.
pub(in crate::operation) fn face_seed(laid: &Region, turn: f64) -> Result<Region, GenError> {
    super::super::boundary_turn::turn_region(laid, -turn)
}

/// Where `path` can meet material: the disc of radius `r` swept along
/// every move that is not a rapid, and along every rapid that goes down
/// (#8152: the tool's own footprint, not a box round it, so stock that
/// stands beside the path and that the tool never reaches is not read).
/// `None` for a path with no such move.
fn swept(path: &Toolpath, r: f64) -> Result<Option<Region>, GenError> {
    let mut runs: Vec<Vec<Point2>> = Vec::new();
    let mut last: Option<Point2> = None;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid || m.to.z < m.from.z) {
        for (a, b) in m.chords(CHORD_TOL) {
            match runs.last_mut() {
                Some(run) if last == Some(a) => run.push(b),
                _ => runs.push(vec![a, b]),
            }
            last = Some(b);
        }
    }
    if runs.is_empty() {
        return Ok(None);
    }
    Ok(Some(Region::sweep(&runs, r + CHORD_TOL)?))
}

/// The staged Face (#6549 review): `face(top)` is the whole Face, run-on
/// to air included, staged from stock top `top`. The first try reads the
/// stock that earlier operations left over `seed` (`read`; `None` reads
/// as the raw top `raw`). The stock is then read again under every place
/// the final path cuts: the disc of the tool radius `r` swept along it;
/// when that stands higher, the Face is staged again from it. So no level
/// bites deeper than the stepdown into stock that the tool meets, and
/// stock beside the path that the tool never meets refuses nothing (#8152).
pub(in crate::operation) fn settle(
    seed: &Region,
    r: f64,
    raw: Option<f64>,
    mut read: impl FnMut(&Region) -> Option<f64>,
    mut face: impl FnMut(Option<f64>) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    let mut top = read(seed).or(raw);
    for _ in 0..SETTLE_TRIES {
        let path = face(top)?;
        let Some(cut) = swept(&path, r)? else { return Ok(path) };
        let over = read(&cut).or(raw);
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
