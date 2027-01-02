//! #3325: the salt of a Circular with an exit point. Its last ring ran on to
//! the exit ray over its own cut, and the post held it as a crossing. A path
//! cached before that fix reads Stale and is made again. Each other Circular,
//! also one with a start point alone, keeps its stamp. The salt is of the
//! parameters, so it stands in `stamp_full`: a Circular takes no Boundary
//! edit, and the area salts are not read for an operation without one.
//!
//! Provenance: our own staleness design (see `stamp`).

use std::hash::Hasher;

use super::OpParams;

/// Write the salt where `params` are a Circular with an exit point.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Circular { picks, .. } if !picks.exit.is_empty()) && !skip_salt() {
        h.write(b"camcraft-circular-exit-ray-3325");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#3325): digest as a document saved before the salt did.
    static SKIP_3325: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_3325.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geo2d::Point2;
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, op_stamp, seed_params};
    use crate::path_picks::PathPick;
    use crate::schema::Operation;

    const TOOL: &str = "EM-1000-4FL";

    /// Read through the two stamps that a saved project is compared with, on
    /// an operation with the default area: the one each Circular has.
    #[test]
    fn only_a_circular_with_an_exit_point_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let stale = |kind: OpType, start: bool, exit: bool| {
            let mut op = Operation {
                tool: TOOL.into(),
                src: SrcRef::Entity("part".into()),
                params: seed_params(kind.ordinal()),
                stamp: None,
                setup: None,
                area: Default::default(),
                coolant: Default::default(),
                after: Default::default(),
                suppressed: false,
                spindle_rpm: None,
            };
            assert!(op.area.is_default());
            let pick = |on: bool| on.then(|| PathPick::xy(Point2::new(1.0, 2.0))).into_iter().collect::<Vec<_>>();
            if let OpParams::Circular { picks, .. } | OpParams::Contour { picks, .. } = &mut op.params {
                (picks.start, picks.exit) = (pick(start), pick(exit));
            }
            let digests = |before: bool| {
                SKIP_3325.set(before);
                let current = current_stamp(&world, &op.tool, &op.src, &op.params, "C", None).expect("current").0;
                let saved = op_stamp(&world, &op, "C").expect("op").0;
                SKIP_3325.set(false);
                (current, saved)
            };
            let (old, new) = (digests(true), digests(false));
            assert_eq!(old.0 != new.0, old.1 != new.1, "{kind:?}: the two stamps agree");
            old != new
        };
        assert!(stale(OpType::Circular, false, true), "the cache with the run-on reads stale");
        assert!(stale(OpType::Circular, true, true), "with a start point too");
        assert!(!stale(OpType::Circular, true, false), "a start point alone: the stamp is the one it had");
        assert!(!stale(OpType::Circular, false, false), "no point: the stamp is the one it had");
        assert!(!stale(OpType::Contour, true, true), "another kind keeps its stamp");
    }
}
