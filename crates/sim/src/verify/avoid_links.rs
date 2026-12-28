//! Rapid-link Z elevation over "Do not touch" protected items (#2055).
//! Provenance: our own link-obstruction test over `avoid::link_obstruction`;
//! no vendor source consulted.

use super::avoid::{AVOID_VERIFY_TOL, AvoidSpec};
use crate::cl::{CompSpan, Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// Extra Z safety clearance added when elevating a rapid link (mm).
pub const AVOID_LINK_GAP: f64 = 0.5;

/// Elevate rapid links that pass horizontally across protected items.
/// Returns notes for any link blocked by `z_ceiling` or vertical overhang overlap.
pub fn elevate_rapid_links(
    path: &mut Toolpath,
    avoid: &AvoidSpec,
    z_ceiling: Option<f64>,
    extra_pad: f64,
) -> Vec<String> {
    if avoid.is_empty() || path.moves.is_empty() {
        return Vec::new();
    }
    let mut padded = avoid.clone();
    padded.clearance = avoid.clearance + extra_pad.max(0.0);
    let mut out = Vec::with_capacity(path.moves.len());
    let mut map = Vec::with_capacity(path.moves.len());
    let mut notes = Vec::new();

    for (idx_move, m) in path.moves.iter().enumerate() {
        let start = out.len();
        if let Some(cand) = elevate_one(m, idx_move, &path.comps, avoid, &padded, z_ceiling, extra_pad, &mut notes) {
            out.extend(cand);
        } else {
            out.push(*m);
        }
        map.push((start, out.len().saturating_sub(1)));
    }
    path.moves = out;
    remap_records(path, &map);
    path.notes.extend(notes.clone());
    notes
}

#[allow(clippy::too_many_arguments)]
fn elevate_one(
    m: &Move,
    idx_move: usize,
    comps: &[CompSpan],
    avoid: &AvoidSpec,
    padded: &AvoidSpec,
    z_ceiling: Option<f64>,
    extra_pad: f64,
    notes: &mut Vec<String>,
) -> Option<Vec<Move>> {
    let is_upright = m.axis.is_none();
    let dxy = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
    let in_comp = comps.iter().any(|c| c.first <= idx_move && idx_move <= c.last);
    if m.kind != MoveKind::Rapid || !is_upright || dxy <= 1e-6 || in_comp {
        return None;
    }
    let seg_only = Toolpath::new(vec![*m]);
    let hits = match padded.hits_named(&seg_only, AVOID_VERIFY_TOL) {
        Ok(h) => h,
        Err(e) => {
            notes.push(e);
            return None;
        }
    };
    if hits.is_empty() {
        return None;
    }
    let (z_req, idx) = avoid.link_obstruction(
        Point2::new(m.from.x, m.from.y),
        Point2::new(m.to.x, m.to.y),
        extra_pad,
    )?;
    let label = avoid
        .items
        .get(idx.saturating_sub(1))
        .map_or("protected item", |it| it.label.as_str());
    if let Some(ceil) = z_ceiling
        && z_req > ceil + 1e-6
    {
        notes.push(format!(
            "rapid link cannot clear protected '{label}' below Z {ceil:.3} mm (requires Z {z_req:.3} mm)"
        ));
        return None;
    }
    let z_hi = m.from.z.max(m.to.z);
    if z_req <= z_hi + 1e-6 {
        return None;
    }
    let z_safe = z_ceiling.map_or(z_req + AVOID_LINK_GAP, |c| (z_req + AVOID_LINK_GAP).min(c)).max(z_hi);
    let mut cand = Vec::with_capacity(3);
    let p_up = Point3::new(m.from.x, m.from.y, z_safe);
    let p_across = Point3::new(m.to.x, m.to.y, z_safe);
    if m.from.z < z_safe - 1e-9 {
        cand.push(Move { from: m.from, to: p_up, ..*m });
    }
    cand.push(Move {
        from: if cand.is_empty() { m.from } else { p_up },
        to: p_across,
        ..*m
    });
    if m.to.z < z_safe - 1e-9 {
        cand.push(Move { from: p_across, to: m.to, ..*m });
    }
    let cand_path = Toolpath { moves: cand.clone(), ..seg_only };
    match avoid.hits_named(&cand_path, AVOID_VERIFY_TOL) {
        Ok(ch) if ch.is_empty() => Some(cand),
        Ok(_) => {
            notes.push(format!(
                "rapid link cannot elevate past overhead protected '{label}' at Z {z_safe:.3} mm"
            ));
            None
        }
        Err(e) => {
            notes.push(e);
            None
        }
    }
}

/// Remap every move-index record on `path` after each old move `i` maps to `map[i].0..=map[i].1`.
fn remap_records(path: &mut Toolpath, map: &[(usize, usize)]) {
    for c in &mut path.comps {
        if let Some(&(first, _)) = map.get(c.first) {
            c.first = first;
        }
        if let Some(&(_, last)) = map.get(c.last) {
            c.last = last;
        }
    }
    for cy in &mut path.cycles {
        if let Some(&(first, _)) = map.get(cy.first_move) {
            cy.first_move = first;
        }
    }
    for t in &mut path.threads {
        if let Some(&(_, first)) = map.get(t.first) {
            t.first = first;
        }
        if let Some(&(_, last)) = map.get(t.last) {
            t.last = last;
        }
    }
    for p in &mut path.probes {
        if let Some(&(idx, _)) = map.get(p.index) {
            p.index = idx;
        }
    }
    if let Some(plasma) = &mut path.plasma {
        for t in &mut plasma.torches {
            if let Some(&(on, _)) = map.get(t.on) {
                t.on = on;
            }
            if let Some(&(_, off)) = map.get(t.off) {
                t.off = off;
            }
        }
        for s in &mut plasma.signals {
            if let Some(&(first, _)) = map.get(s.first) {
                s.first = first;
            }
            if let Some(&(_, last)) = map.get(s.last) {
                s.last = last;
            }
        }
        for d in &mut plasma.dwells {
            if let Some(&(_, at)) = map.get(d.at) {
                d.at = at;
            }
        }
        if let Some(marks) = &mut plasma.marks {
            for at in &mut marks.at {
                if let Some(&(_, end)) = map.get(*at) {
                    *at = end;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "avoid_links_tests.rs"]
mod tests;
