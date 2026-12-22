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
/// stamp of a project saved before that fix (the test seams).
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
}
