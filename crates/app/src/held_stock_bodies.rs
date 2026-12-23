//! Does steel stand inside an uncut stock (#8305)? Each body of the steel by
//! itself: a vise is two jaws and a bed, not the box round them.
//! Provenance: our own geometry; the shells of a mesh are joined by their shared
//! corners (union-find), which is textbook.

use std::collections::BTreeMap;

use camcraft_sim::fixture_mesh::FixtureMesh;

use super::{Foot, Held, Plan, Range, Uncut, uncut_faces};
use crate::geometry::{Aabb, Point3, Triangle};

/// An upright block: its outline in a frame, and its heights.
struct Block {
    plan: Plan,
    foot: Foot,
    z: Range,
}

impl Held {
    /// Does steel with these `facets` stand in the uncut stock, deeper than
    /// `allow`? `None`: this cannot tell, and a scan must.
    pub(crate) fn entered_by(&self, facets: &[Triangle], allow: f64) -> Option<bool> {
        match self.kept.whole.as_ref()? {
            Uncut::Box(b) => {
                let foot = ((b.min.x, b.max.x), (b.min.y, b.max.y));
                let mid = Point3::new(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y), 0.5 * (b.min.z + b.max.z));
                let block = Block { plan: Plan::WORLD, foot, z: (b.min.z, b.max.z) };
                if enters(facets, &block, allow) {
                    return Some(true);
                }
                // The whole stock in the steel: only a scan can say it of an open mesh.
                (!around(facets, mid)).then_some(false).or_else(|| FixtureMesh::build(facets).is_ok().then_some(true))
            }
            Uncut::Mesh(stock) => {
                let mut told = true;
                let room = bounds(stock)?;
                for shell in shells(facets) {
                    let Some(block) = block_of(&shell) else {
                        // The body of a chuck is under the stock: nothing to scan.
                        told &= bounds(&shell).is_some_and(|b| apart(&b, &room, allow));
                        continue;
                    };
                    let (x, y) = block.plan.world(0.5 * (block.foot.0.0 + block.foot.0.1), 0.5 * (block.foot.1.0 + block.foot.1.1));
                    if enters(stock, &block, allow) || around(stock, Point3::new(x, y, 0.5 * (block.z.0 + block.z.1))) {
                        return Some(true);
                    }
                }
                told.then_some(false)
            }
        }
    }
}

/// The box round these facets.
fn bounds(facets: &[Triangle]) -> Option<Aabb> {
    let mut all = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let first = all.next()?;
    Some(all.fold(Aabb { min: first, max: first }, |b, p| Aabb {
        min: Point3::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z)),
        max: Point3::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z)),
    }))
}

/// Do two boxes share no more than `allow` in one direction?
fn apart(a: &Aabb, b: &Aabb, allow: f64) -> bool {
    let shared = |p: f64, q: f64, r: f64, v: f64| q.min(v) - p.max(r);
    let least = shared(a.min.x, a.max.x, b.min.x, b.max.x).min(shared(a.min.y, a.max.y, b.min.y, b.max.y)).min(shared(a.min.z, a.max.z, b.min.z, b.max.z));
    least <= allow
}

/// Does a surface come into `block`, past `allow` on each side?
fn enters(facets: &[Triangle], block: &Block, allow: f64) -> bool {
    let less = |r: Range| (r.0 + allow, r.1 - allow);
    let ranges = [less(block.foot.0), less(block.foot.1), less(block.z)];
    ranges.iter().all(|r| r.0 < r.1) && uncut_faces::any_within(facets, &block.plan, ranges)
}

/// Is the point inside this surface? The facets over it are counted, those that
/// look up less those that look down, so that two bodies that overlap are steel
/// and a hollow is none. The line is a little beside the point: it meets no edge of
/// a drawn block.
fn around(facets: &[Triangle], p: Point3) -> bool {
    let (x, y) = (p.x + 1.234_567e-3, p.y + 2.345_678e-3);
    let over = facets.iter().map(|t| {
        let side = |a: Point3, b: Point3| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        let (u, v, w) = (side(t.b, t.c), side(t.c, t.a), side(t.a, t.b));
        let all = u + v + w;
        let up = u > 0.0 && v > 0.0 && w > 0.0;
        let down = u < 0.0 && v < 0.0 && w < 0.0;
        if !(up || down) || (u * t.a.z + v * t.b.z + w * t.c.z) / all <= p.z {
            0
        } else if up {
            1
        } else {
            -1
        }
    });
    over.sum::<i32>() != 0
}

/// The number that stands for the group of corner `i`.
fn root(up: &[usize], mut i: usize) -> usize {
    while up[i] != i {
        i = up[i];
    }
    i
}

/// The connected parts of a mesh: facets that share a corner.
fn shells(facets: &[Triangle]) -> Vec<Vec<Triangle>> {
    let mut ids = BTreeMap::<[u64; 3], usize>::new();
    let mut up: Vec<usize> = Vec::new();
    let mut corner = |p: Point3, up: &mut Vec<usize>| {
        *ids.entry([p.x, p.y, p.z].map(|v| (v + 0.0).to_bits())).or_insert_with(|| {
            up.push(up.len());
            up.len() - 1
        })
    };
    let of: Vec<[usize; 3]> = facets.iter().map(|t| [corner(t.a, &mut up), corner(t.b, &mut up), corner(t.c, &mut up)]).collect();
    for [a, b, c] in &of {
        for (p, q) in [(a, b), (b, c)] {
            let (p, q) = (root(&up, *p), root(&up, *q));
            up[p.max(q)] = p.min(q);
        }
    }
    let mut out = BTreeMap::<usize, Vec<Triangle>>::new();
    for (t, [a, _, _]) in facets.iter().zip(&of) {
        out.entry(root(&up, *a)).or_default().push(*t);
    }
    out.into_values().collect()
}

/// The upright block that a shell is; `None` for each other shape.
fn block_of(shell: &[Triangle]) -> Option<Block> {
    const SAME: f64 = 1e-6;
    let mut at: Vec<(f64, f64)> = Vec::new();
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in shell.iter().flat_map(|t| [t.a, t.b, t.c]) {
        (lo, hi) = (lo.min(p.z), hi.max(p.z));
        if !at.iter().any(|q| (q.0 - p.x).hypot(q.1 - p.y) <= SAME) {
            at.push((p.x, p.y));
        }
        if at.len() > 4 {
            return None;
        }
    }
    let flat = |z: f64| (z - lo).abs() <= SAME || (z - hi).abs() <= SAME;
    if at.len() != 4 || !shell.iter().flat_map(|t| [t.a, t.b, t.c]).all(|p| flat(p.z)) {
        return None;
    }
    // The nearest other corner gives a side; the four must be a rectangle on it.
    let (x0, y0) = at[0];
    let next = at[1..].iter().min_by(|a, b| (a.0 - x0).hypot(a.1 - y0).total_cmp(&(b.0 - x0).hypot(b.1 - y0)))?;
    let plan = Plan::through((x0, y0), *next)?;
    let seen: Vec<(f64, f64)> = at.iter().map(|p| plan.local(p.0, p.1)).collect();
    let span = |v: &dyn Fn(&(f64, f64)) -> f64| seen.iter().map(v).fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, v| (o.0.min(v), o.1.max(v)));
    let (x, y) = (span(&|p| p.0), span(&|p| p.1));
    let end = |v: f64, r: Range| (v - r.0).abs() <= SAME || (v - r.1).abs() <= SAME;
    seen.iter().all(|p| end(p.0, x) && end(p.1, y)).then_some(Block { plan, foot: (x, y), z: (lo, hi) })
}
