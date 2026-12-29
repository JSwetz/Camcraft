//! Which closed chains stand inside a broken outline (#9580). The nesting is read over the closed
//! chains only, so an outline that is open or lost does not count: a hole inside it reads as an
//! outer boundary. This module says for which chains that can be so.
//!
//! A chain is inside when, from most of its points, the broken pieces cover more than half of all
//! directions. That holds for each outline round the point that one straight line would close: the
//! line itself covers less than a half turn. A dimension line beside the chain covers less.
//!
//! Two crossed centre lines can cover more. So a chain that reads as inside is read again without
//! the marks on it (`marks`), and it is unsure only when it still reads as inside.
//!
//! - A chain with no closed loop round it counts all the broken pieces of the drawing together, so
//!   an outline that is open in many places is found.
//! - A chain that has a closed loop round it counts one broken outline at a time: pieces whose ends
//!   stand near each other. The bend lines of a good sheet thus do not make its holes unsure.
//!
//! Provenance: our own reading of the angle that a segment subtends at a point (plane geometry,
//! textbook material); no vendor material.

use super::connect::{Sets, clusters};
use super::curve::{Piece, Shape, cross, dist, dot, sub};
use super::faults::place;
use super::marks::{Pieces, Ring};
use super::{Budget, ChainError, ChainId, SketchChains, WORK_LIMIT};
use crate::drawing::LayeredEntity as LayeredPrimitive;
use crate::geo2d::Point2;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// Free ends that stand within this distance (mm) belong to one broken outline.
const LINK: f64 = 1.0;
/// The points of a chain that are read.
const POINTS: usize = 8;
/// The largest turn of one straight step along an arc.
const STEP: f64 = PI / 18.0;
/// The steps that one drawing may read, all points together.
const STEP_LIMIT: u64 = 50_000_000;

/// The closed chains of a drawing whose nesting is not sure, because a broken outline can stand
/// round them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnsureRoles {
    inside: BTreeMap<ChainId, Broken>,
    /// Why the drawing could not be read. Then no nesting is sure.
    unread: Option<ChainError>,
}

/// Why the nesting of a chain is not sure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unsure<'a> {
    /// A broken outline stands round it: its layer, and a place on it in millimetres (the fault,
    /// or a free end).
    Inside { layer: &'a str, at: Point2 },
    /// The drawing is too large to say.
    Unread(&'a ChainError),
}

#[derive(Clone, Debug, PartialEq)]
struct Broken {
    layer: String,
    at: Point2,
}

impl UnsureRoles {
    /// Whether the nesting of each closed chain is sure.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inside.is_empty() && self.unread.is_none()
    }

    /// Why the nesting of the closed chain `id` is not sure; `None` when it is.
    #[must_use]
    pub fn of(&self, id: ChainId) -> Option<Unsure<'_>> {
        if let Some(error) = &self.unread {
            return Some(Unsure::Unread(error));
        }
        let broken = self.inside.get(&id)?;
        Some(Unsure::Inside {
            layer: &broken.layer,
            at: broken.at,
        })
    }
}

/// The unsure closed chains of `chains`, which `chain` made of `primitives` with `tol`.
#[must_use]
pub fn unsure_roles(
    primitives: &[LayeredPrimitive],
    chains: &SketchChains,
    tol: f64,
) -> UnsureRoles {
    if chains.closed.is_empty() || (chains.open.is_empty() && chains.rejected.is_empty()) {
        return UnsureRoles::default();
    }
    match read(primitives, chains, tol) {
        Ok(inside) => UnsureRoles {
            inside,
            unread: None,
        },
        Err(error) => UnsureRoles {
            inside: BTreeMap::new(),
            unread: Some(error),
        },
    }
}

fn read(
    primitives: &[LayeredPrimitive],
    chains: &SketchChains,
    tol: f64,
) -> Result<BTreeMap<ChainId, Broken>, ChainError> {
    let outlines = outlines(primitives, chains, tol)?;
    let mut out = BTreeMap::new();
    // The widest outline gives the name when all of them together stand round a chain.
    let size = |o: &Outline| dist(o.lo, o.hi);
    let Some(widest) = outlines.iter().max_by(|p, q| size(p).total_cmp(&size(q))) else {
        return Ok(out);
    };
    let mut all = Outline::new(widest.name.clone());
    for piece in outlines.iter().flat_map(|outline| &outline.pieces.all) {
        all.add(piece);
    }
    let mut budget = Budget(STEP_LIMIT);
    let mut work = Budget(WORK_LIMIT);
    // The marks of all parts, read when the first chain asks for them.
    let mut of_parts: Option<Vec<bool>> = None;
    for chain in &chains.closed {
        let ring = Ring::of(chain);
        let has_loop = chain.nesting.as_ref().is_ok_and(|n| n.depth > 0);
        let round = if has_loop {
            &outlines[..]
        } else {
            std::slice::from_ref(&all)
        };
        work.spend(round.len())?;
        for outline in round {
            if !outline.is_round(&ring, &[], &mut budget)? {
                continue;
            }
            let mut marks = outline.pieces.marks_on(&ring, &mut work)?;
            if has_loop {
                // Alone, the lines of one centre mark go round nothing.
                if outline.pieces.is_star(tol) {
                    continue;
                }
            } else {
                // The parts beside this one have their own marks.
                let parts = match of_parts.take() {
                    Some(parts) => parts,
                    None => marks_of_parts(&all, chains, &mut work)?,
                };
                for (mark, part) in marks.iter_mut().zip(&parts) {
                    *mark |= part;
                }
                of_parts = Some(parts);
            }
            if outline.is_round(&ring, &marks, &mut budget)? {
                out.insert(chain.id, outline.name.clone());
                break;
            }
        }
    }
    Ok(out)
}

/// For each piece of `all`: whether it is a mark of a part, that is a closed chain with no loop
/// round it. No such chain stands inside another one, so these pieces are round none of them.
fn marks_of_parts(
    all: &Outline,
    chains: &SketchChains,
    work: &mut Budget,
) -> Result<Vec<bool>, ChainError> {
    let mut out = vec![false; all.pieces.all.len()];
    for chain in &chains.closed {
        if chain.nesting.as_ref().is_ok_and(|n| n.depth == 0) {
            all.pieces
                .add_marks_of(&Ring::of(chain), &mut out, work)?;
        }
    }
    Ok(out)
}

/// The broken outlines of the drawing: its open chains and its lost pieces, in sets whose ends
/// meet or stand near each other.
fn outlines(
    primitives: &[LayeredPrimitive],
    chains: &SketchChains,
    tol: f64,
) -> Result<Vec<Outline>, ChainError> {
    // One part for each open chain, lost component and lost short piece.
    let mut parts: Vec<(Broken, Vec<Piece>)> = Vec::new();
    // The pieces that can join two parts: an open chain counts as one line from end to end.
    let mut joints: Vec<(usize, Piece)> = Vec::new();
    for open in &chains.open {
        let pieces = open
            .segments
            .iter()
            .map(|s| Piece::from_primitive(s.primitive, &s.curve))
            .collect::<Result<_, _>>()?;
        joints.push((parts.len(), Piece::line(open.start, open.end)));
        let layer = open.layer.clone();
        let at = open.start;
        parts.push((Broken { layer, at }, pieces));
    }
    for rejected in &chains.rejected {
        if matches!(
            rejected.error,
            ChainError::DuplicatePrimitive { .. } | ChainError::DuplicateChain { .. }
        ) {
            continue;
        }
        let pieces = rejected
            .primitives
            .iter()
            .filter_map(|&i| {
                primitives
                    .get(i)
                    .map(|p| Piece::from_primitive(i, &p.primitive))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let Some(first) = pieces.first() else {
            continue;
        };
        joints.extend(pieces.iter().map(|&piece| (parts.len(), piece)));
        let layer = rejected.layer.clone();
        let at = place(&rejected.error, first);
        parts.push((Broken { layer, at }, pieces));
    }

    let mut budget = Budget(WORK_LIMIT);
    let mut sets = Sets::new(parts.len());
    let mut join = |parts: &mut dyn Iterator<Item = usize>| {
        if let Some(first) = parts.next() {
            parts.for_each(|other| sets.union(first, other));
        }
    };
    let mut free = Vec::new();
    for ends in clusters(&joints, tol, &mut budget)?.members {
        if let [end] = ends.as_slice()
            && let Some(&(part, piece)) = joints.get(end / 2)
        {
            let at = if end.is_multiple_of(2) {
                piece.a
            } else {
                piece.b
            };
            free.push((part, Piece::line(at, at)));
        }
        join(&mut ends.iter().filter_map(|&end| Some(joints.get(end / 2)?.0)));
    }
    for ends in clusters(&free, LINK, &mut budget)?.members {
        join(&mut ends.iter().filter_map(|&end| Some(free.get(end / 2)?.0)));
    }

    // The first part of a set names it.
    let mut out: BTreeMap<usize, Outline> = BTreeMap::new();
    for (i, (name, pieces)) in parts.into_iter().enumerate() {
        let outline = out
            .entry(sets.find(i))
            .or_insert_with(|| Outline::new(name));
        for piece in &pieces {
            outline.add(piece);
        }
    }
    Ok(out.into_values().collect())
}

/// One broken outline as straight steps, with its box.
struct Outline {
    name: Broken,
    pieces: Pieces,
    lo: Point2,
    hi: Point2,
}

impl Outline {
    fn new(name: Broken) -> Outline {
        let (lo, hi) = (name.at, name.at);
        Outline {
            name,
            pieces: Pieces::default(),
            lo,
            hi,
        }
    }

    fn add(&mut self, piece: &Piece) {
        let (lo, hi) = piece.bounds();
        self.lo = Point2::new(self.lo.x.min(lo.x), self.lo.y.min(lo.y));
        self.hi = Point2::new(self.hi.x.max(hi.x), self.hi.y.max(hi.y));
        let number = self.pieces.all.len();
        self.pieces.all.push(*piece);
        let steps = &mut self.pieces.steps;
        let (center, radius, start, sweep) = match piece.shape {
            Shape::Line => {
                steps.push((number, piece.a, piece.b));
                return;
            }
            Shape::Arc {
                center,
                radius,
                start,
                sweep,
            } => (center, radius, start, sweep),
            Shape::Circle { center, radius } => (center, radius, 0.0, TAU),
        };
        // A sweep is at most a turn, so this is at most 37 steps.
        let n = (sweep.abs() / STEP).ceil().clamp(1.0, 37.0) as usize;
        let on = |k: usize| {
            let angle = start + sweep * (k as f64 / n as f64);
            Point2::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        };
        steps.extend((0..n).map(|k| (number, on(k), on(k + 1))));
    }

    /// Whether `ring` stands inside this outline: most of its points do. A point between an arc
    /// and its straight step can read wrong, so one point does not decide. The pieces with
    /// `marks` do not count; an empty list counts all.
    fn is_round(
        &self,
        ring: &Ring,
        marks: &[bool],
        budget: &mut Budget,
    ) -> Result<bool, ChainError> {
        // A point outside the box sees it within a half turn.
        let beside = self.lo.x >= ring.hi.x
            || self.hi.x <= ring.lo.x
            || self.lo.y >= ring.hi.y
            || self.hi.y <= ring.lo.y;
        if beside {
            return Ok(false);
        }
        let every = ring.pts.len().div_ceil(POINTS).max(1);
        let (mut inside, mut read) = (0usize, 0usize);
        for &p in ring.pts.iter().step_by(every) {
            read += 1;
            let boxed = self.lo.x < p.x && p.x < self.hi.x && self.lo.y < p.y && p.y < self.hi.y;
            if boxed {
                budget.spend(self.pieces.steps.len())?;
                inside += usize::from(self.covers_half(p, marks));
            }
        }
        Ok(2 * inside > read)
    }

    /// Whether the outline covers more than half of the directions from `p`.
    fn covers_half(&self, p: Point2, marks: &[bool]) -> bool {
        let steps = &self.pieces.steps;
        let mut covered: Vec<(f64, f64)> = Vec::with_capacity(steps.len() + 1);
        for &(piece, a, b) in steps {
            if marks.get(piece).copied().unwrap_or(false) {
                continue;
            }
            let (u, v) = (sub(a, p), sub(b, p));
            // A step through the point itself has no side: it covers nothing.
            if cross(u, v).abs() <= 1e-6 * dist(a, b) {
                continue;
            }
            let turn = cross(u, v).atan2(dot(u, v));
            let first = if turn < 0.0 { v } else { u };
            let from = first.y.atan2(first.x).rem_euclid(TAU);
            let to = from + turn.abs();
            covered.push((from, to.min(TAU)));
            if to > TAU {
                covered.push((0.0, to - TAU));
            }
        }
        covered.sort_by(|p, q| p.0.total_cmp(&q.0));
        let (mut sum, mut end) = (0.0, 0.0f64);
        for (from, to) in covered {
            sum += (to - from.max(end)).max(0.0);
            end = end.max(to);
        }
        sum > PI + 1e-9
    }
}
