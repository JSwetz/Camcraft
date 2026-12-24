//! Cleared material of earlier passes for the V2 2D Contour (#7782): each
//! pass sweeps its own conservative horizontal cut radius at the contour
//! level `z`, the physical cleared union is eroded by the contour tool's
//! radius to get the contour tool's safe cutter-centre region `swept`, and
//! the cuts passed to the finish stage trace `swept` and its interior rings.
//! Provenance: our own design record `docs/decisions/7782-v2-contour-cleared-material.md`;
//! Minkowski dilation-erosion of polygon geometry (de Berg et al.,
//! Computational Geometry, ch. 13).

use std::collections::BTreeMap;

use crate::cl::{Move, MoveKind};
use crate::geo2d::{GeoError, Point2, Region};

use super::super::face::GenError;
use super::{V2_CONTOUR, V2_NOT_ROUGHED, V2_OFF};

/// How far (mm) a flattened arc of an earlier pass may sit from its circle.
pub(super) const FLAT_TOL: f64 = 0.0005;
/// Two heights or radii this near are one (mm).
pub(super) const SAME: f64 = 1e-6;
/// Quantization step (mm) for bucketing non-flat effective radii downward.
const BUCKET_SCALE: f64 = 1e4;
/// Upper bound on inward erosion rings synthesized for interior plunge proof.
const MAX_RINGS: usize = 256;

/// The cutting profile of an earlier upright milling pass (#7782): how wide
/// the tool surely clears horizontally at height `dz` (`>= 0`) above its
/// raised tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallTool {
    /// Flat-bottomed cylinder of `radius` from the raised tip up.
    Flat { radius: f64 },
    /// Bullnose of `radius` with torus `corner` (`0 < corner < radius`).
    Bull { radius: f64, corner: f64 },
    /// Ball nose of `radius`: hemisphere below `dz = radius`, cylinder above.
    Ball { radius: f64 },
    /// Conical tip of half-angle cotangent `cot`, capped at `radius`.
    Cone { radius: f64, cot: f64 },
}

impl WallTool {
    /// The conservative horizontal radius (mm) surely cleared at height `dz`
    /// above the tool's raised tip. Returns `0.0` when `dz < 0`, when the
    /// shape is invalid, or when the tip has zero width at `dz`.
    #[must_use]
    pub fn radius_at(self, dz: f64) -> f64 {
        if !(dz.is_finite() && dz >= 0.0) {
            return 0.0;
        }
        let r = match self {
            WallTool::Flat { radius } => {
                if radius.is_finite() && radius > 0.0 {
                    radius
                } else {
                    0.0
                }
            }
            WallTool::Bull { radius, corner } => {
                if !(radius.is_finite() && corner.is_finite() && radius > 0.0 && corner > 0.0 && corner < radius) {
                    0.0
                } else if dz >= corner {
                    radius
                } else {
                    (radius - corner) + (dz * (2.0 * corner - dz)).max(0.0).sqrt()
                }
            }
            WallTool::Ball { radius } => {
                if !(radius.is_finite() && radius > 0.0) {
                    0.0
                } else if dz >= radius {
                    radius
                } else {
                    (dz * (2.0 * radius - dz)).max(0.0).sqrt()
                }
            }
            WallTool::Cone { radius, cot } => {
                if !(radius.is_finite() && cot.is_finite() && radius > 0.0 && cot > 0.0) {
                    0.0
                } else {
                    (dz / cot).min(radius)
                }
            }
        };
        if r.is_finite() && r > SAME { r } else { 0.0 }
    }
}

/// The cutting moves of one earlier operation in the contour setup's frame,
/// already raised to the column that it surely removed, with its cutting
/// profile and the stock that it keeps on the walls.
#[derive(Clone, Debug)]
pub struct WallPass {
    pub moves: Vec<Move>,
    pub leave: f64,
    pub tool: WallTool,
}

/// The cleared material at one contour level `z`, ready for `contour_recipe`
/// and for keep-down link checks.
pub(super) struct LevelCleared {
    /// Tool-centre cuts for the finish stage (`ContourCleared::cuts`).
    pub cuts: Vec<Vec<Point2>>,
    /// Safe cutter-centre region of the contour tool (`ContourCleared::swept`).
    pub swept: Region,
    /// Physical cleared material at `z` (for keep-down link checks).
    pub material: Region,
    /// Least wall stock to leave among the passes that cut at `z`.
    pub leave: f64,
}

/// The points of an XY arc move, chords within [`FLAT_TOL`] of it.
pub(super) fn flattened(m: &Move) -> Option<Vec<Point2>> {
    let (from, to) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
    let Some(arc) = m.arc.as_ref() else { return Some(vec![from, to]) };
    if !arc.plane.is_xy() {
        return None;
    }
    let c = arc.center;
    let r = (from.x - c.x).hypot(from.y - c.y);
    let a0 = (from.y - c.y).atan2(from.x - c.x);
    let a1 = (to.y - c.y).atan2(to.x - c.x);
    let tau = std::f64::consts::TAU;
    let mut sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
    if sweep == 0.0 {
        sweep = if arc.ccw { tau } else { -tau };
    }
    if !(r.is_finite() && r > FLAT_TOL && sweep.is_finite()) {
        return Some(vec![from, to]);
    }
    let step = 2.0 * (1.0 - FLAT_TOL / r).acos();
    let n = (sweep.abs() / step).ceil().clamp(1.0, 1e5) as usize;
    let mut out: Vec<Point2> = (0..n)
        .map(|k| {
            let a = a0 + sweep * (k as f64) / (n as f64);
            Point2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    out.push(to);
    Some(out)
}

fn flush(cuts: &mut Vec<Vec<Point2>>, run: &mut Vec<Point2>) {
    if run.len() > 1 {
        cuts.push(std::mem::take(run));
    }
    run.clear();
}

fn push_run(cuts: &mut Vec<Vec<Point2>>, run: &mut Vec<Point2>, pts: Vec<Point2>) {
    if run.last().zip(pts.first()).is_none_or(|(a, b)| (a.x - b.x).hypot(a.y - b.y) > SAME) {
        flush(cuts, run);
        *run = pts;
    } else {
        run.extend(pts.into_iter().skip(1));
    }
}

/// Bucket radius key: exact for a flat tool, quantized downward to 0.1 um
/// for non-flat tools so it never over-claims cleared width.
fn bucket_key(tool: WallTool, r_eff: f64) -> Option<(u64, f64)> {
    let r = match tool {
        WallTool::Flat { .. } => r_eff,
        _ => {
            let q = (r_eff * BUCKET_SCALE).floor();
            if q <= 0.0 || !q.is_finite() {
                return None;
            }
            q / BUCKET_SCALE
        }
    };
    (r.is_finite() && r > SAME).then_some((r.to_bits(), r))
}

/// Closed boundary polylines of `swept` and its concentric inward offsets
/// (`step = 0.9 * tool_r`), so every point on `swept`'s boundary lies on
/// `cuts` and every interior point of `swept` lies within `tool_r` of `cuts`.
fn synthetic_cuts(swept: &Region, tool_r: f64) -> Result<Vec<Vec<Point2>>, GeoError> {
    let mut cuts = Vec::new();
    let mut ring = swept.clone();
    let step = (tool_r * 0.9).max(SAME);
    for _ in 0..MAX_RINGS {
        if ring.is_empty() {
            break;
        }
        for l in ring.loops() {
            let pts = l.points();
            if pts.len() >= 2 {
                let mut closed = Vec::with_capacity(pts.len() + 1);
                closed.extend_from_slice(pts);
                closed.push(pts[0]);
                cuts.push(closed);
            }
        }
        ring = ring.offset_fine(-step, FLAT_TOL)?;
    }
    Ok(cuts)
}

fn geo_err<E: std::fmt::Display>(e: E) -> GenError {
    GenError::Invalid(format!("{V2_CONTOUR} is refused: {e} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// Collect the cleared material of `passes` on the cut side of the walls at
/// level `z` for a contour tool of radius `tool_r`.
pub(super) fn cleared_at(
    passes: &[WallPass],
    on_side: &dyn Fn(Point2) -> bool,
    inside: bool,
    tool_r: f64,
    z: f64,
) -> Result<LevelCleared, GenError> {
    let mut buckets: BTreeMap<u64, (f64, Vec<Vec<Point2>>)> = BTreeMap::new();
    let mut raw_cuts: Vec<Vec<Point2>> = Vec::new();
    let mut all_same_radius = true;
    let mut leave = f64::INFINITY;
    let mut any = false;

    for pass in passes {
        let mut run: Vec<Point2> = Vec::new();
        let mut run_key: Option<(u64, f64)> = None;
        let flush_bucket = |buckets: &mut BTreeMap<u64, (f64, Vec<Vec<Point2>>)>,
                            raw_cuts: &mut Vec<Vec<Point2>>,
                            all_same_radius: &mut bool,
                            run: &mut Vec<Point2>,
                            run_key: &mut Option<(u64, f64)>| {
            if run.len() > 1
                && let Some((k, r)) = *run_key
            {
                let taken = std::mem::take(run);
                if (r - tool_r).abs() <= SAME {
                    raw_cuts.push(taken.clone());
                } else {
                    *all_same_radius = false;
                }
                buckets.entry(k).or_insert_with(|| (r, Vec::new())).1.push(taken);
            }
            run.clear();
            *run_key = None;
        };

        for m in &pass.moves {
            let upright = m.axis.is_none_or(|[x, y, k]| x.abs() <= SAME && y.abs() <= SAME && k > 0.0);
            let dz = (z - m.from.z.max(m.to.z)).max(0.0);
            let key = (m.kind != MoveKind::Rapid && upright && m.from.z <= z + SAME && m.to.z <= z + SAME)
                .then(|| pass.tool.radius_at(dz))
                .and_then(|r_eff| bucket_key(pass.tool, r_eff));
            let pts = key
                .and_then(|_| flattened(m))
                .filter(|p| p.iter().all(|q| on_side(*q)));
            let (Some(k), Some(mut pts)) = (key, pts) else {
                flush_bucket(&mut buckets, &mut raw_cuts, &mut all_same_radius, &mut run, &mut run_key);
                continue;
            };
            pts.dedup_by(|a, b| (a.x - b.x).hypot(a.y - b.y) <= SAME);
            if pts.len() < 2 {
                continue;
            }
            if run_key.is_some_and(|prev| prev.0 != k.0) {
                flush_bucket(&mut buckets, &mut raw_cuts, &mut all_same_radius, &mut run, &mut run_key);
            }
            if run_key.is_none() {
                run_key = Some(k);
                run = pts;
            } else {
                let mut tmp = Vec::new();
                push_run(&mut tmp, &mut run, pts);
                for seg in tmp {
                    if let Some((pk, pr)) = run_key {
                        if (pr - tool_r).abs() <= SAME {
                            raw_cuts.push(seg.clone());
                        } else {
                            all_same_radius = false;
                        }
                        buckets.entry(pk).or_insert_with(|| (pr, Vec::new())).1.push(seg);
                    }
                }
            }
            any = true;
            leave = leave.min(pass.leave);
        }
        flush_bucket(&mut buckets, &mut raw_cuts, &mut all_same_radius, &mut run, &mut run_key);
    }

    if !any {
        let side = if inside { "inside the walls" } else { "round the walls inside the stock" };
        return Err(GenError::Invalid(format!(
            "{V2_NOT_ROUGHED}: no earlier operation clears {side} at Z{z:.3} or below {V2_OFF}"
        )));
    }

    if all_same_radius {
        let material = Region::sweep(&raw_cuts, tool_r).map_err(geo_err)?;
        let swept = material.offset(-tool_r).map_err(geo_err)?;
        return Ok(LevelCleared { cuts: raw_cuts, swept, material, leave });
    }

    let mut material = Region::empty();
    for (r, paths) in buckets.into_values() {
        let piece = Region::sweep_fine(&paths, r, FLAT_TOL).map_err(geo_err)?;
        material = if material.is_empty() { piece } else { material.union(&piece).map_err(geo_err)? };
    }
    let swept = material.offset_fine(-tool_r, FLAT_TOL).map_err(geo_err)?;
    if swept.is_empty() {
        let side = if inside { "inside the walls" } else { "round the walls inside the stock" };
        return Err(GenError::Invalid(format!(
            "{V2_NOT_ROUGHED}: earlier cuts {side} at Z{z:.3} or below do not clear room for a {:.3} mm tool {V2_OFF}",
            2.0 * tool_r
        )));
    }
    let cuts = synthetic_cuts(&swept, tool_r).map_err(geo_err)?;
    Ok(LevelCleared { cuts, swept, material, leave })
}

#[cfg(test)]
#[path = "contour_v2_cleared_tests.rs"]
mod tests;
