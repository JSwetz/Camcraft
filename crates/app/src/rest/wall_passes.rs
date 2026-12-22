//! Earlier passes read as cleared material for the V2 2D Contour (#7782):
//! same-setup and carried co-axial earlier-setup operations, each with its
//! conservative cutting profile (`WallTool`), transformed into the contour
//! setup's frame.
//! Provenance: our own design record `docs/decisions/7782-v2-contour-cleared-material.md`;
//! shares the cross-setup carry law (`stock_sim::carry::entry`) with
//! `rest::across`.

use flecs_ecs::prelude::World;

use crate::cl::Move;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::{WallPass, WallTool};
use crate::stock_sim::CarryTurn;
use crate::stock_sim::carry::{self, Entry};
use crate::tools::{Tool, ToolKind};

use super::{Ahead, all_ahead};

/// Tolerance for matching unit axes and radii.
const EPS: f64 = 1e-6;

/// An affine rigid transform `p' = origin + p.x * ux + p.y * uy + p.z * uz`.
#[derive(Clone, Copy, Debug)]
struct Frame3 {
    origin: Point3,
    ux: Point3,
    uy: Point3,
    uz: Point3,
}

impl Frame3 {
    const IDENTITY: Self = Self {
        origin: Point3 { x: 0.0, y: 0.0, z: 0.0 },
        ux: Point3 { x: 1.0, y: 0.0, z: 0.0 },
        uy: Point3 { x: 0.0, y: 1.0, z: 0.0 },
        uz: Point3 { x: 0.0, y: 0.0, z: 1.0 },
    };

    fn apply(self, p: Point3) -> Point3 {
        Point3::new(
            self.origin.x + p.x * self.ux.x + p.y * self.uy.x + p.z * self.uz.x,
            self.origin.y + p.x * self.ux.y + p.y * self.uy.y + p.z * self.uz.y,
            self.origin.z + p.x * self.ux.z + p.y * self.uy.z + p.z * self.uz.z,
        )
    }

    fn apply_dir(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        [
            x * self.ux.x + y * self.uy.x + z * self.uz.x,
            x * self.ux.y + y * self.uy.y + z * self.uz.y,
            x * self.ux.z + y * self.uy.z + z * self.uz.z,
        ]
    }

    /// Compose `self(turn(p))`.
    fn compose_turn(self, turn: &CarryTurn) -> Self {
        let sub = |a: Point3, b: Point3| Point3::new(a.x - b.x, a.y - b.y, a.z - b.z);
        let origin = self.apply(turn.apply(Point3::ZERO));
        let ux = sub(self.apply(turn.apply(Point3::new(1.0, 0.0, 0.0))), origin);
        let uy = sub(self.apply(turn.apply(Point3::new(0.0, 1.0, 0.0))), origin);
        let uz = sub(self.apply(turn.apply(Point3::new(0.0, 0.0, 1.0))), origin);
        Self { origin, ux, uy, uz }
    }

    /// True iff `self` maps `+Z` to `+Z` with a right-handed XY rotation
    /// (no flip, no side-on turn, no mirror), so an upright `+Z` column cut
    /// in the source setup stays an upright `+Z` column cut here.
    fn preserves_upright(self) -> bool {
        let finite = |p: Point3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
        if !(finite(self.origin) && finite(self.ux) && finite(self.uy) && finite(self.uz)) {
            return false;
        }
        let z_ok = self.uz.x.abs() <= EPS && self.uz.y.abs() <= EPS && (self.uz.z - 1.0).abs() <= EPS;
        let xy_flat = self.ux.z.abs() <= EPS && self.uy.z.abs() <= EPS;
        let det = self.ux.x * self.uy.y - self.ux.y * self.uy.x;
        z_ok && xy_flat && (det - 1.0).abs() <= EPS
    }

    fn is_identity(self) -> bool {
        let eq = |a: Point3, b: Point3| (a.x - b.x).abs() <= EPS && (a.y - b.y).abs() <= EPS && (a.z - b.z).abs() <= EPS;
        eq(self.origin, Self::IDENTITY.origin)
            && eq(self.ux, Self::IDENTITY.ux)
            && eq(self.uy, Self::IDENTITY.uy)
            && eq(self.uz, Self::IDENTITY.uz)
    }

    /// Transform a move into the target setup frame (requires `preserves_upright`).
    fn move_in(self, m: &Move) -> Move {
        Move {
            from: self.apply(m.from),
            to: self.apply(m.to),
            axis: m.axis.map(|a| self.apply_dir(a)),
            arc: m.arc.map(|mut a| {
                if a.plane.is_xy() {
                    let c = self.apply(Point3::new(a.center.x, a.center.y, 0.0));
                    a.center = Point2::new(c.x, c.y);
                }
                a
            }),
            ..*m
        }
    }
}

/// Map an earlier cutting operation's tool and credit into a conservative
/// [`WallTool`], or `None` when the tool does not prove an upright column
/// cleared (turning, threading, undercut, kerf, probe, invalid corner).
fn wall_tool_of(a: &Ahead, tool: &Tool) -> Option<WallTool> {
    if !(a.radius.is_finite() && a.radius > EPS) || a.nose.is_some() || a.band > 0.0 {
        return None;
    }
    use ToolKind as K;
    match tool.kind {
        K::EndMill | K::Counterbore | K::Reamer => Some(WallTool::Flat { radius: a.radius }),
        K::BullNose => match crate::stock_sim::bull_corner(tool) {
            Ok(Some(c)) if c.is_finite() && c > 0.0 && c < a.radius => Some(WallTool::Bull { radius: a.radius, corner: c }),
            Ok(None) => Some(WallTool::Flat { radius: a.radius }),
            _ => None,
        },
        K::BallNose => Some(WallTool::Ball { radius: a.radius }),
        K::Drill | K::SpotDrill => {
            if a.flat_bottom {
                Some(WallTool::Flat { radius: a.radius })
            } else {
                a.cone.filter(|c| c.is_finite() && *c > 0.0).map(|cot| WallTool::Cone { radius: a.radius, cot })
            }
        }
        K::Taper => a.cone.filter(|c| c.is_finite() && *c > 0.0).map(|cot| WallTool::Cone { radius: a.radius, cot }),
        K::Bore => match a.corner {
            None => Some(WallTool::Flat { radius: a.radius }),
            Some(c) if c.is_finite() && c > 0.0 && c < a.radius => Some(WallTool::Bull { radius: a.radius, corner: c }),
            Some(c) if c.is_finite() && (c - a.radius).abs() <= EPS => Some(WallTool::Ball { radius: a.radius }),
            _ => None,
        },
        K::Tap
        | K::ThreadMill
        | K::ThreadMillSingle
        | K::Turning
        | K::Groove
        | K::Thread
        | K::Form
        | K::Waterjet
        | K::Laser
        | K::Probe
        | K::Torch
        | K::Electrode
        | K::Wire
        | K::TSlot
        | K::Keyseat
        | K::Dovetail
        | K::Lollipop
        | K::CenterDrill
        | K::FormMill => None,
    }
}

struct Segment {
    setup: Option<String>,
    turn: Option<CarryTurn>,
    ops: Vec<Ahead>,
}

/// #7782: the passes of earlier operations (in this setup and in carried
/// co-axial earlier setups) that the V2 2D Contour reads as its cleared
/// material. Suppressed operations, tools without a proved upright column,
/// non-carried setups ("Its own stock"), refused carries, and flipped or
/// side-on setups are left out.
#[must_use]
pub fn wall_passes(world: &World, name: &str, setup: Option<&str>) -> Vec<WallPass> {
    let consumer = crate::setup::effective(world, setup);
    let mut segments: Vec<Segment> = Vec::new();
    for a in all_ahead(world, name, true) {
        match segments.last_mut() {
            Some(s) if s.setup == a.setup => s.ops.push(a),
            _ => segments.push(Segment { setup: a.setup.clone(), turn: None, ops: vec![a] }),
        }
    }
    if segments.last().is_none_or(|s| s.setup != consumer) {
        segments.push(Segment { setup: consumer, turn: None, ops: Vec::new() });
    }
    // Walk back from the consumer setup: extend only across carried
    // boundaries (`Entry::Carry`). "Its own stock" (`Clip` / `NewBlock`)
    // and refused carries (`Err`) end the chain here.
    let mut start = segments.len() - 1;
    while start > 0 {
        let (from, to) = (segments[start - 1].setup.as_deref(), segments[start].setup.as_deref());
        match carry::entry(world, from, to) {
            Ok(Entry::Carry(t)) => {
                segments[start].turn = Some(t);
                start -= 1;
            }
            Ok(Entry::Clip | Entry::NewBlock) | Err(_) => break,
        }
    }
    let segments = segments.split_off(start);

    // Compute the cumulative transform from each segment into the consumer
    // setup (walking backwards from the consumer).
    let mut frames = vec![Frame3::IDENTITY; segments.len()];
    for i in (1..segments.len()).rev() {
        if let Some(turn) = &segments[i].turn {
            frames[i - 1] = frames[i].compose_turn(turn);
        }
    }

    let mut out = Vec::new();
    for (seg, frame) in segments.into_iter().zip(frames) {
        if !frame.preserves_upright() {
            continue;
        }
        let ident = frame.is_identity();
        for a in seg.ops {
            if !a.cut {
                continue;
            }
            let Some(tool) = crate::model::find_by_name(world, &a.name)
                .and_then(|e| crate::model::operation_of(world, &e))
                .filter(|op| !op.suppressed)
                .and_then(|op| crate::model::find_by_name(world, &op.tool))
                .and_then(|t| crate::model::tool_of(world, &t))
            else {
                continue;
            };
            let Some(wall_tool) = wall_tool_of(&a, &tool) else {
                continue;
            };
            let moves = if ident { a.moves } else { a.moves.iter().map(|m| frame.move_in(m)).collect() };
            out.push(WallPass { moves, leave: a.leave, tool: wall_tool });
        }
    }
    out
}
