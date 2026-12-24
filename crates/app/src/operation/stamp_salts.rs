//! The salts of an operation's area stamp: a generator fix that changes the
//! path of one narrow case salts that case alone, so its old caches read
//! Stale and every other saved project keeps its stamp. Split from
//! `boundary_ctx` (the 400-line law).
//!
//! Provenance: our own staleness design (see `stamp`).

use std::hash::Hasher;

use super::super::types::{BoundaryMode, OpParams, SrcRef};
use crate::schema::Operation;

/// Write the salts that `op` takes; one of the three switches off is the
/// stamp of a project saved before that fix (the test seams; #8397 has its
/// own, below).
pub(super) fn write(op: &Operation, salt_5678: bool, salt_5998: bool, salt_8063: bool, h: &mut std::hash::DefaultHasher) {
    let a = &op.area;
    // #5678: a 3D Pocket on picked faces whose one Boundary edit is a
    // positive offset now grows the picked footprint. A path cached before
    // that read the footprint ungrown: the salt makes it read Stale. Only
    // this case is salted, so every other saved project keeps its stamp.
    let picked_pocket3d =
        matches!(op.params, OpParams::Pocket3D { .. }) && matches!(op.src, SrcRef::Selection(_));
    if salt_5678 && picked_pocket3d && a.grows_selection().is_some() {
        h.write(b"camcraft-pocket3d-picked-offset-5678");
    }
    // #5998: the same case under a negative offset now shrinks the picked
    // footprint; a path cached before cleared the unshrunk picks (the
    // defect) and reads Stale. Nothing else is salted.
    if salt_5998 && picked_pocket3d && a.shrinks_selection().is_some() {
        h.write(b"camcraft-pocket3d-picked-offset-5998");
    }
    // #8063: a 3D Finish whose include limits nothing is no longer clipped;
    // a path cached before had its arcs chorded into the part's corners.
    if salt_8063 && matches!(op.params, OpParams::Finish3D { .. }) && a.extra.iter().any(|b| b.mode == BoundaryMode::Include) {
        h.write(b"camcraft-finish3d-include-8063");
    }
    // #8397: a 2D Contour beside "Do not touch" items steps down where the
    // levels above left stock standing; a path cached before can feed two or
    // more stepdowns deep there. Which piece an item clips needs the whole
    // plan, so each contour with an item is salted, and no other operation.
    if matches!(op.params, OpParams::Contour { .. }) && !a.do_not_touch.is_empty() && !skip_8397() {
        h.write(b"camcraft-contour-do-not-touch-stepdown-8397");
    }
    // #8499: an open-chain 2D Contour beside "Do not touch" items steps down
    // where earlier levels left stock standing; separate salt from #8397 so
    // projects saved after #8397 also read Stale once for open chains.
    if matches!(op.params, OpParams::Contour { .. }) && !a.do_not_touch.is_empty() && !skip_8499() {
        h.write(b"camcraft-contour-open-do-not-touch-stepdown-8499");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8397): digest as a project saved before the salt did.
    static SKIP_8397: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#8499): digest as a project saved before the open-chain salt did.
    static SKIP_8499: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_8397() -> bool {
    SKIP_8397.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_8397() -> bool {
    false
}

#[cfg(test)]
fn skip_8499() -> bool {
    SKIP_8499.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_8499() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_8397_tests.rs"]
mod contour_items_8397_tests;

#[cfg(test)]
#[path = "stamp_8499_tests.rs"]
mod contour_open_items_8499_tests;
