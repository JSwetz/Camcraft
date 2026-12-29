//! Issue #9463: leaning shank/holder stock convictions re-read against the
//! closed 3D stock and part solids.
//!
//! Provenance: exact 3D swept-atom solid probe ([`super::super::solid`],
//! [`super::super::solid_index`]) and modal pose turn bounds
//! ([`super::super::midpose`], [`super::super::sweep`]), read on the closed
//! outward shells of [`super::super::stock_top_shell`]; our own design, no
//! vendor material consulted.
//!
//! Laws (c), (c4) and (c5) read uncut columns as vertical material up to
//! `VerifyContext::stock_top_z` (the highest point of the stock's upright
//! box). When a stock is turned to an odd angle, the empty air corners of
//! that upright box stand as uncut stock and convict a clear leaning shank
//! or holder. [`super::acquit_kerf_by_stock_top`] re-reads upright feeds in
//! plan, where a height bound suffices; a leaning band reaches sideways in
//! 3D and must be judged in 3D against the closed stock and part solids.
//!
//! On a move whose pose changes, law (c3) (`sweep.rs`) skips any move that
//! law (c) already convicted, so removing that conviction requires proving
//! the ENTIRE 2D `(path, turn)` rectangle `[0, 1] x [0, 1]` clear (not just
//! the coordinated diagonal or discrete grid points). We partition the turn
//! interval `[0, 1]` adaptively: on each sub-interval `[t_lo, t_hi]`, every
//! pose stays within `half_swing` radians of the midpoint pose `am`, so
//! every steel point stays within `half_swing * swing_arm` of its `am`
//! position. Sweeping every chord piece of the move continuously along
//! `s in [0, 1]` at `am` with `pad = base_grow + piece_grow + half_swing *
//! swing_arm` is a gap-free outer enclosure of `[0, 1] x [t_lo, t_hi]`.
//!
//! Fail-closed on every doubt: a non-finite move, an unreadable axis, a
//! non-finite swing or excess, an empty steel stack, a solid whose index
//! cannot be built, an unresolved turn sub-interval at the depth cap, or
//! any steel atom entering any solid anywhere in `[0, 1] x [0, 1]` keeps
//! the conviction.

use super::super::midpose::{self, Pose};
use super::super::probe::{Atom, Cutter, Frame, Prof};
use super::super::solid::ARC_SAG;
use super::super::solid_index::SolidIndex;
use super::super::sweep::held_after;
use super::super::types::VerifyContext;
use super::super::LeanTurnPath;
use crate::cl::{Move, Toolpath, angles_to_axis, axis_to_angles, normalize_axis};
use crate::geometry::{Point3, Triangle};

/// Adaptive turn-interval subdivision cap (`2^8 = 256` turn slices).
/// Any interval still hitting at this depth fails closed.
const MAX_TURN_DEPTH: u8 = 8;
/// Skip padded broad-phase queries wider than this (mm) before subdividing,
/// avoiding bloated spatial-grid gathers on dense STL meshes.
const MAX_PAD_QUERY: f64 = 25.0;
/// Two unit axes closer than this (radians) are one pose.
const SAME_POSE: f64 = 1e-9;

/// Lazy 3D solid probe over the closed stock and part shells for leaning
/// moves in [`super::acquit_kerf_by_stock_top`].
pub(super) struct LeanSolid<'a> {
    indices: Vec<SolidIndex<'a>>,
    pilot: Vec<Atom>,
    body: Vec<Atom>,
    poses: Vec<(Pose, Pose)>,
    sweep_from: Vec<[f64; 3]>,
    pilot_swing: f64,
    body_swing: f64,
    allow: f64,
    grow: f64,
    lean_turn_path: LeanTurnPath,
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
        // Include both form-mill and counterbore (#4990) non-cutting pilots.
        let top = cutter.pilot_band();
        let (pilot, rest): (Vec<_>, Vec<_>) = atoms
            .iter()
            .copied()
            .partition(|a| top > 0.0 && a.z1 <= top + 1e-9);
        let (_, body): (Vec<_>, Vec<_>) = rest.into_iter().partition(|a| a.z0 < fl);
        if pilot.is_empty() && body.is_empty() {
            return None;
        }
        let pilot_swing = swing_arm_of(&pilot)?;
        let body_swing = swing_arm_of(&body)?;
        let mut held = [0.0f64; 3];
        let mut sweep_from = Vec::with_capacity(path.moves.len());
        for m in &path.moves {
            sweep_from.push(held);
            held = held_after(m, held);
        }
        Some(Self {
            indices,
            pilot,
            body,
            poses: midpose::poses(path),
            sweep_from,
            pilot_swing,
            body_swing,
            allow: z_tol.max(0.0),
            grow: grow.max(0.0),
            lean_turn_path: cx.lean_turn_path,
        })
    }

    /// True only when the shank, holder and any pilot band of leaning move
    /// `at` are proven clear of every solid in 3D across the move's swept
    /// pieces and, for turning moves, the entire `(path, turn)` rectangle.
    pub(super) fn clears(&mut self, m: &Move, at: usize) -> bool {
        if !(m.from.is_finite() && m.to.is_finite()) {
            return false;
        }
        let Some(axis) = m.axis.and_then(normalize_axis) else {
            return false;
        };
        let end_pieces = swept_pieces(m);
        let Some(turns) = self.turn_pairs(at, axis) else {
            return false;
        };
        let (allow, base_grow) = (self.allow, self.grow);

        for index in &mut self.indices {
            for (set, swing_arm) in [(&self.pilot[..], self.pilot_swing), (&self.body[..], self.body_swing)] {
                if set.is_empty() {
                    continue;
                }
                if turns.is_empty() {
                    for &(a, b, piece_grow) in &end_pieces {
                        if hits_padded(index, a, b, axis, set, allow, base_grow + piece_grow) {
                            return false;
                        }
                    }
                    continue;
                }
                for &(la, lb) in &turns {
                    for &(a, b, piece_grow) in &end_pieces {
                        let base_pad = base_grow + piece_grow;
                        if turn_rect_hits(index, (a, b), (la, lb), set, allow, base_pad, swing_arm, 0.0, 1.0, 0) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    /// Distinct `(from_angles, to_angles)` turns for move `at` under both
    /// `midpose` and `sweep` modal pose rules. `None` on unreadable pose.
    fn turn_pairs(&self, at: usize, axis: [f64; 3]) -> Option<Vec<([f64; 3], [f64; 3])>> {
        let lb = axis_to_angles(axis);
        let mut out = Vec::with_capacity(2);
        if let Some((a, b)) = self.poses.get(at).and_then(|&(f, t)| midpose::change(f, t)) {
            out.push((axis_to_angles(a), axis_to_angles(b)));
        }
        if let Some(&la_sw) = self.sweep_from.get(at) {
            let a_sw = angles_to_axis(la_sw).and_then(normalize_axis)?;
            if axis_angle(a_sw, axis) > SAME_POSE
                && !out.iter().any(|&(la, _)| (0..3).all(|k| (la[k] - la_sw[k]).abs() < 1e-9))
            {
                out.push((la_sw, lb));
            }
        }
        if out.is_empty() {
            return Some(out);
        }
        // Fail closed unless the mounted machine is known to turn the
        // canonical A/B letters as they are (A/B table with B on A, or a
        // lone A table).
        match self.lean_turn_path {
            LeanTurnPath::Unknown => return None,
            LeanTurnPath::AbTableLetters => {}
            LeanTurnPath::LoneATable => {
                if out.iter().any(|&(la, lb)| !is_pure_a_turn(la, lb)) {
                    return None;
                }
            }
        }
        // Fail closed when canonical and posted rotary paths can disagree:
        // any rotary delta >= 180 deg after 0.001 deg post rounding (wrap
        // seam or ambiguous half-turn) or either endpoint at/near the
        // A = +-90 deg gimbal pole where B is indeterminate and a post holds
        // the prior B.
        if out.iter().any(|&(la, lb)| turn_crosses_seam_or_pole(la, lb)) {
            return None;
        }
        Some(out)
    }
}

/// Round an angle (degrees) to the post's 0.001 deg word lattice in
/// integer millidegrees, failing closed on non-finite or out-of-range inputs.
fn millideg(deg: f64) -> Option<i64> {
    (deg.is_finite() && deg.abs() <= 3600.0).then(|| (deg * 1000.0).round() as i64)
}

/// True when a turn keeps B fixed at 0 or +-180 deg after 0.001 deg rounding
/// with zero C, so a lone A rotary along X tracks the canonical turn.
fn is_pure_a_turn(la: [f64; 3], lb: [f64; 3]) -> bool {
    let (Some(ba), Some(bb), Some(ca), Some(cb)) = (
        millideg(la[1]),
        millideg(lb[1]),
        millideg(la[2]),
        millideg(lb[2]),
    ) else {
        return false;
    };
    ca == 0 && cb == 0 && ba == bb && (ba == 0 || ba.abs() == 180_000)
}

/// True when a turn touches the A = +-90 deg gimbal pole on either endpoint
/// or has any rotary delta >= 180 deg after 0.001 deg post rounding.
fn turn_crosses_seam_or_pole(la: [f64; 3], lb: [f64; 3]) -> bool {
    if la[0].abs() >= 89.99 || lb[0].abs() >= 89.99 {
        return true;
    }
    (0..3).any(|k| {
        let (Some(a), Some(b)) = (millideg(la[k]), millideg(lb[k])) else {
            return true;
        };
        (b - a).abs() >= 180_000
    })
}

/// Farthest point on any atom in `set` from the tip (`reach.hypot(max_r)`).
fn swing_arm_of(set: &[Atom]) -> Option<f64> {
    let reach = set.iter().map(|a| a.z1).fold(0.0f64, f64::max);
    let max_r = set.iter().map(Atom::rho_max).fold(0.0f64, f64::max);
    let arm = reach.hypot(max_r);
    (reach.is_finite() && max_r.is_finite() && arm.is_finite()).then_some(arm)
}

/// Continuous swept pieces for straight moves and all arcs (XY, XZ, YZ):
/// every arc sweeps its 3D chord segments widened by `ARC_SAG`.
fn swept_pieces(m: &Move) -> Vec<(Point3, Point3, f64)> {
    match m.arc {
        None => vec![(m.from, m.to, 0.0)],
        Some(_) => m.segments3(ARC_SAG).into_iter().map(|(a, b)| (a, b, ARC_SAG)).collect(),
    }
}

/// Prove the entire 2D sub-rectangle `(piece.0..piece.1) x [t_lo, t_hi]`
/// clear of `index`, returning `true` if a hit occurs or cannot be ruled out
/// within [`MAX_TURN_DEPTH`].
#[allow(clippy::too_many_arguments)]
fn turn_rect_hits(
    index: &mut SolidIndex<'_>,
    piece: (Point3, Point3),
    (la, lb): ([f64; 3], [f64; 3]),
    set: &[Atom],
    allow: f64,
    base_pad: f64,
    swing_arm: f64,
    t_lo: f64,
    t_hi: f64,
    depth: u8,
) -> bool {
    let t_mid = 0.5 * (t_lo + t_hi);
    let at = |t: f64| [
        la[0] + (lb[0] - la[0]) * t,
        la[1] + (lb[1] - la[1]) * t,
        la[2] + (lb[2] - la[2]) * t,
    ];
    let (l0, lm, l1) = (at(t_lo), at(t_mid), at(t_hi));
    let (Some(a0), Some(am), Some(a1)) = (
        angles_to_axis(l0).and_then(normalize_axis),
        angles_to_axis(lm).and_then(normalize_axis),
        angles_to_axis(l1).and_then(normalize_axis),
    ) else {
        return true;
    };
    let da = (l1[0] - l0[0]).abs();
    let db = max_abs_cos(l0[0], l1[0]) * (l1[1] - l0[1]).abs();
    let dc = (l1[2] - l0[2]).abs();
    let bound = 0.5 * (da + db + dc).to_radians();
    if !bound.is_finite() {
        return true;
    }
    let half_swing = bound.max(axis_angle(am, a0)).max(axis_angle(am, a1));
    let turn_pad = half_swing * swing_arm;
    if !(half_swing.is_finite() && turn_pad.is_finite() && turn_pad >= 0.0) {
        return true;
    }
    // Single-call clearance proof when the padded enclosure clears the solid.
    if turn_pad <= MAX_PAD_QUERY && !hits_padded(index, piece.0, piece.1, am, set, allow, base_pad + turn_pad) {
        return false;
    }
    // Fast fail on any real hit at the midpoint (or endpoints at root depth).
    if hits_padded(index, piece.0, piece.1, am, set, allow, base_pad) {
        return true;
    }
    if depth == 0
        && (hits_padded(index, piece.0, piece.1, a1, set, allow, base_pad)
            || hits_padded(index, piece.0, piece.1, a0, set, allow, base_pad))
    {
        return true;
    }
    if depth >= MAX_TURN_DEPTH {
        return true;
    }
    turn_rect_hits(index, piece, (la, lb), set, allow, base_pad, swing_arm, t_lo, t_mid, depth + 1)
        || turn_rect_hits(index, piece, (la, lb), set, allow, base_pad, swing_arm, t_mid, t_hi, depth + 1)
}

/// Largest `|cos A|` over `[a0, a1]` (degrees), matching `midpose`.
fn max_abs_cos(a0: f64, a1: f64) -> f64 {
    let (lo, hi) = (a0.min(a1), a0.max(a1));
    if !(lo.is_finite() && hi.is_finite()) || (lo / 180.0).ceil() <= hi / 180.0 {
        return 1.0;
    }
    lo.to_radians().cos().abs().max(hi.to_radians().cos().abs()).min(1.0)
}

/// Angle between two unit axes, radians.
fn axis_angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
    let t = d.acos();
    if t.is_finite() { t } else { std::f64::consts::PI }
}

/// Test `set` swept from `a` to `b` along `axis`, grown by `pad` both
/// radially and axially. Shifting the frame origin back by `pad` along
/// `-axis` and extending each atom's `z1` by `2 * pad` expands `[z0, z1]`
/// to `[z0 - pad, z1 + pad]` in world space while keeping local `z >= 0`.
/// Non-flat atoms are enclosed by their circumscribed cylinder
/// `Prof::Flat(rho_max)` before widening. Fails closed on any non-finite
/// input.
fn hits_padded(
    index: &mut SolidIndex<'_>,
    a: Point3,
    b: Point3,
    axis: [f64; 3],
    set: &[Atom],
    allow: f64,
    pad: f64,
) -> bool {
    if !(pad.is_finite()
        && pad >= 0.0
        && allow.is_finite()
        && a.is_finite()
        && b.is_finite()
        && axis.iter().all(|c| c.is_finite())
        && set.iter().all(|at| at.z0.is_finite() && at.z1.is_finite() && at.rho_max().is_finite()))
    {
        return true;
    }
    if pad == 0.0 {
        let fr = Frame::new(a, Some(axis));
        return index.hits(&fr, fr.local(b), set, allow, 0.0, &[], &[], false, &[]);
    }
    let shift = |p: Point3| Point3::new(p.x - axis[0] * pad, p.y - axis[1] * pad, p.z - axis[2] * pad);
    let fr = Frame::new(shift(a), Some(axis));
    let widened: Vec<Atom> = set
        .iter()
        .map(|at| {
            let prof = if at.is_flat() { at.prof } else { Prof::Flat(at.rho_max()) };
            Atom { z1: at.z1 + 2.0 * pad, prof, ..*at }
        })
        .collect();
    index.hits(&fr, fr.local(shift(b)), &widened, allow, pad, &[], &[], false, &[])
}

#[cfg(test)]
#[path = "lean_stock_top_tests.rs"]
mod tests;
