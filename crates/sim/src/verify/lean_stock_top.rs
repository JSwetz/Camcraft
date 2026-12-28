//! Issue #9463: leaning shank/holder stock convictions re-read against the
//! closed 3D stock and part solids.
//!
//! Provenance: exact 3D swept-atom solid probe ([`super::solid`],
//! [`super::solid_index`]) and modal mid-move pose intervals
//! ([`super::midpose`]), read on the closed outward shells of
//! [`super::stock_top_shell`]; our own design, no vendor material consulted.
//!
//! Laws (c), (c4) and (c5) read uncut columns as vertical material up to
//! `VerifyContext::stock_top_z` (the highest point of the stock's upright
//! box). When a stock is turned to an odd angle, the empty air corners of
//! that upright box stand as uncut stock and convict a clear leaning shank
//! or holder. [`super::kerf_stock_top::acquit_kerf_by_stock_top`] re-reads
//! upright feeds in plan, where a height bound suffices; a leaning band
//! reaches sideways in 3D and must be judged in 3D against the closed stock
//! and part solids.
//!
//! Fail-closed on every doubt: a non-finite move, an unreadable axis, an
//! empty atom stack, a solid whose index cannot be built, a rapid, a rotary
//! move, a cycle's first move, a standing-down mode, or any steel atom
//! entering any solid at the end pose, along a mid-turn interval, or at an
//! uncoordinated turn-grid pose keeps the conviction.

use super::super::midpose::{self, Pose};
use super::super::probe::{Atom, Cutter, Frame};
use super::super::solid::{ARC_SAG, pieces};
use super::super::solid_index::SolidIndex;
use super::super::types::VerifyContext;
use crate::cl::{Move, Toolpath, angles_to_axis, axis_to_angles, normalize_axis};
use crate::geometry::{Point3, Triangle};

/// Path fractions for the uncoordinated turn grid (matching `rotary.rs`).
const GRID_PATH: [f64; 5] = [0.2, 0.4, 0.6, 0.8, 1.0];
/// Turn fractions for the uncoordinated turn grid (matching `rotary.rs`).
const TURN_FRACS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// Lazy 3D solid probe over the closed stock and part shells for leaning
/// moves in [`super::kerf_stock_top::acquit_kerf_by_stock_top`].
pub(super) struct LeanSolid<'a> {
    indices: Vec<SolidIndex<'a>>,
    pilot: Vec<Atom>,
    body: Vec<Atom>,
    poses: Vec<(Pose, Pose)>,
    reach: f64,
    step: f64,
    allow: f64,
    grow: f64,
}

impl<'a> LeanSolid<'a> {
    /// Build the probe over `solids` (already verified as non-empty closed
    /// outward shells). Returns `None` if any solid or the tool stack cannot
    /// be indexed cleanly (caller fails closed).
    pub(super) fn build(
        path: &Toolpath,
        cx: &VerifyContext,
        solids: &[&'a [Triangle]],
        z_tol: f64,
        grow: f64,
    ) -> Option<Self> {
        let cutter = Cutter::judged(cx.tool, cx.cutter);
        let atoms = cutter.atoms();
        if atoms.is_empty() || !grow.is_finite() || !z_tol.is_finite() {
            return None;
        }
        let mut indices = Vec::with_capacity(solids.len());
        for &s in solids {
            indices.push(SolidIndex::build(s)?);
        }
        let fl = cutter.flute_len;
        let top = cutter.pilot_top();
        let (pilot, rest): (Vec<_>, Vec<_>) = atoms
            .iter()
            .copied()
            .partition(|a| top > 0.0 && a.z1 <= top + 1e-9);
        let (_, body): (Vec<_>, Vec<_>) = rest.into_iter().partition(|a| a.z0 < fl);
        if pilot.is_empty() && body.is_empty() {
            return None;
        }
        let reach = atoms.iter().map(|a| a.z1).fold(0.0f64, f64::max);
        let step = (cx.tool.radius * 0.25).clamp(0.05, 1.0);
        Some(Self {
            indices,
            pilot,
            body,
            poses: midpose::poses(path),
            reach,
            step,
            allow: z_tol.max(0.0),
            grow: grow.max(0.0),
        })
    }

    /// True only when the shank, holder and any pilot band of leaning move
    /// `at` are proven clear of every solid in 3D across the move's swept
    /// pieces, mid-turn intervals and uncoordinated turn grid.
    pub(super) fn clears(&mut self, m: &Move, at: usize) -> bool {
        if !(m.from.is_finite() && m.to.is_finite()) {
            return false;
        }
        let Some(axis) = m.axis.and_then(normalize_axis) else {
            return false;
        };
        let end_pieces = pieces(m, self.step);
        let mid_change = self.poses.get(at).and_then(|&(f, t)| midpose::change(f, t));
        let mid_ivs = mid_change
            .map(|(a, b)| midpose::intervals(m, a, b, self.reach, ARC_SAG))
            .unwrap_or_default();
        let grow_mid = self.grow + if m.arc.is_some() { ARC_SAG } else { 0.0 };
        let (allow, base_grow, reach) = (self.allow, self.grow, self.reach);

        for index in &mut self.indices {
            for set in [&self.pilot[..], &self.body[..]] {
                if set.is_empty() {
                    continue;
                }
                for &(a, b, piece_grow) in &end_pieces {
                    let pad = base_grow + piece_grow;
                    if hits_padded(index, a, b, axis, set, allow, pad) {
                        return false;
                    }
                }
                for iv in &mid_ivs {
                    let Some(am) = normalize_axis(iv.am) else {
                        return false;
                    };
                    let pad = grow_mid + iv.swing * reach;
                    if hits_padded(index, iv.p0, iv.p1, am, set, allow, pad) {
                        return false;
                    }
                }
                if let Some((a, b)) = mid_change
                    && uncoordinated_hits(index, m, (a, b), set, allow, grow_mid)
                {
                    return false;
                }
            }
        }
        true
    }
}

/// Test `set` swept from `a` to `b` along `axis`, grown by `pad` both
/// radially and axially. Shifting the frame origin back by `pad` along
/// `-axis` and extending each atom's `z1` by `2 * pad` expands `[z0, z1]`
/// to `[z0 - pad, z1 + pad]` in world space while keeping local `z >= 0`.
fn hits_padded(
    index: &mut SolidIndex<'_>,
    a: Point3,
    b: Point3,
    axis: [f64; 3],
    set: &[Atom],
    allow: f64,
    pad: f64,
) -> bool {
    if pad <= 0.0 {
        let fr = Frame::new(a, Some(axis));
        return index.hits(&fr, fr.local(b), set, allow, 0.0, &[], &[], false, &[]);
    }
    let shift = |p: Point3| Point3::new(p.x - axis[0] * pad, p.y - axis[1] * pad, p.z - axis[2] * pad);
    let fr = Frame::new(shift(a), Some(axis));
    let widened: Vec<Atom> = set.iter().map(|at| Atom { z1: at.z1 + 2.0 * pad, ..*at }).collect();
    index.hits(&fr, fr.local(shift(b)), &widened, allow, pad, &[], &[], false, &[])
}

/// Check the uncoordinated `(path fraction, turn fraction)` grid on a move
/// whose pose changes, matching law (c3)'s head-before-table check so an
/// acquittal never drops a real mid-turn sweep collision.
fn uncoordinated_hits(
    index: &mut SolidIndex<'_>,
    m: &Move,
    (a, b): ([f64; 3], [f64; 3]),
    set: &[Atom],
    allow: f64,
    grow: f64,
) -> bool {
    let (la, lb) = (axis_to_angles(a), axis_to_angles(b));
    let point_at = |s: f64| match m.arc {
        Some(arc) => arc.point_at(m.from, m.to, s),
        None => Some(Point3::new(
            m.from.x + (m.to.x - m.from.x) * s,
            m.from.y + (m.to.y - m.from.y) * s,
            m.from.z + (m.to.z - m.from.z) * s,
        )),
    };
    for &s in &GRID_PATH {
        let Some(p) = point_at(s) else {
            return true;
        };
        for &t in &TURN_FRACS {
            let l = [
                la[0] + (lb[0] - la[0]) * t,
                la[1] + (lb[1] - la[1]) * t,
                la[2] + (lb[2] - la[2]) * t,
            ];
            let Some(ax) = angles_to_axis(l).and_then(normalize_axis) else {
                return true;
            };
            if hits_padded(index, p, p, ax, set, allow, grow) {
                return true;
            }
        }
    }
    false
}
