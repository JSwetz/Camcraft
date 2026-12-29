//! What lifts the part between the jaws of a vise (#8305, `seat_check`): a pair
//! of parallels, or a block under it. The part lies on the highest ones.
//! Provenance: our own geometry over `vise_grip`; a block in place of parallels
//! is plain shop practice.

use super::{Scene, Steel};
use crate::accessory::Accessory;
use crate::geometry::{Point3, quat_rotate_point};
use crate::held_stock::{Foot, Held, Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};

/// Parallels or a block between the jaws of a vise.
pub(super) struct Shim<'a> {
    pub(super) steel: &'a Steel,
    pub(super) height: f64,
    /// How far its bottom stands over the vise floor: the origin of a pair of
    /// parallels, the real Z span bottom of a block (#9669 review, BLOCKER 1).
    pub(super) over: f64,
    /// How far one of its bars stands in a jaw of the vise, mm; 0.0 when no
    /// bar does (#9447).
    pub(super) jaw: f64,
    pub(super) kind: Kind,
}

pub(super) enum Kind {
    /// `along`: do they run along the jaws?
    Bars { rails: Rails, spacing: f64, along: bool },
    /// `plan`: none when the block stands tilted, with no upright plan of its
    /// own; its eight corners still read its place (#9669 review).
    Block { plan: Option<Plan>, foot: Foot },
}

impl Shim<'_> {
    /// Where the part lies on it, with the jaws of the vise on `plan` at `on`.
    fn feet(&self, plan: &Plan, on: Range) -> Vec<(Plan, Foot)> {
        match &self.kind {
            Kind::Bars { rails, .. } => rails.feet(on).iter().map(|f| (*plan, *f)).collect(),
            // A tilted block keeps no feet in the vise plan: it carries nothing
            // (#9669 review, BLOCKER 2).
            Kind::Block { plan, foot } => plan.iter().map(|q| (*q, *foot)).collect(),
        }
    }

    /// Bars that run across the jaws.
    pub(super) fn across(&self) -> bool {
        matches!(self.kind, Kind::Bars { along: false, .. })
    }

    /// "the block 'B' is 2.000 mm off its floor"
    pub(super) fn off_the_floor(&self) -> String {
        let are = if matches!(self.kind, Kind::Bars { .. }) { "are" } else { "is" };
        format!("the {} '{}' {are} {:.3} mm off its floor", self.word(), self.steel.name, self.over.abs())
    }

    pub(super) fn word(&self) -> &'static str {
        if matches!(self.kind, Kind::Bars { .. }) { "parallels" } else { "block" }
    }

    /// Its sizes, for the word that the part hangs.
    pub(super) fn sizes(&self) -> [f64; 4] {
        match &self.kind {
            Kind::Bars { rails, spacing, .. } => [self.height, *spacing, rails.thickness, rails.length],
            Kind::Block { foot, .. } => [self.height, 0.0, foot.1.1 - foot.1.0, foot.0.1 - foot.0.0],
        }
    }
}

/// The parallels between the jaws of the vise `v` that stands on `plan`, and
/// the blocks there.
///
/// A pair counts while any of its span stands between the jaws (#9447): its
/// middle can be on a jaw face or past it, and a bar still stands in the vise
/// then. `jaw` tells how far one of its bars stands in a jaw of the vise.
///
/// #9669: a block counts by the same rule - the span of its footprint, not
/// its centre, so a rotated block that reaches the jaws is kept. The stock
/// over the footprint decides only what the block carries, never what is read
/// of its place: a block with no stock over it stays in the reading, and the
/// caller keeps it out of the seat.
pub(super) fn between<'a>(s: &'a Scene, v: &Steel, p: &ViseParams, plan: &Plan) -> Vec<Shim<'a>> {
    let jaws = vise_grip::jaws(p);
    s.tagged
        .iter()
        .filter_map(|o| {
            let own = Plan::of(&o.at);
            let (along, across) = plan.local(o.at.pos.x, o.at.pos.y);
            // #9669 review, BLOCKER 1: the height reading comes from the real
            // Z span of the accessory, not from its origin: an upside-down
            // block has its origin over the part while its steel stands on
            // the vise floor.
            let over = o.at.pos.z - v.at.pos.z;
            let (height, kind, jaw, inside, zsel) = match *o.def.accessory.as_ref()? {
                Accessory::Parallels { height, thickness, length, spacing } => {
                    let rails = Rails { thickness, length, along };
                    // The outer faces of its bars, and how far they reach past
                    // a jaw face: the steel of a jaw is where a bar cannot stand.
                    let half = 0.5 * (spacing + 2.0 * thickness);
                    let (lo, hi) = (across - half, across + half);
                    let deep = (jaws.0 - lo).max(hi - jaws.1);
                    let jaw = if deep > TOL && lo < jaws.1 && hi > jaws.0 { deep } else { 0.0 };
                    let stands = lo < jaws.1 && hi > jaws.0;
                    let inside = along.abs() < 0.5 * (p.width + length);
                    (height, Kind::Bars { rails, spacing, along: own.is_some_and(|q| q.parallel_to(plan)) }, jaw, stands && inside, over)
                }
                Accessory::Block { length, width, height } => {
                    let foot = (around(0.0, length), around(0.0, width));
                    let spans = block_spans(o, foot, height, plan);
                    let stands = spans[1].1 > jaws.0 && spans[1].0 < jaws.1;
                    // #9669 review, BLOCKER 1: the along-jaw selection reads the
                    // real footprint - spans[0], not the centre and the nominal
                    // length - so the same steel is read whichever way its sizes
                    // are typed. BLOCKER 2: a tilted block stays in the reading
                    // with no plan of its own; nothing is dropped for a tilt.
                    let inside = stands && spans[0].0 < 0.5 * p.width && spans[0].1 > -0.5 * p.width;
                    // BLOCKER 1: the Z selection reads the bottom of the real
                    // span, so an upside-down block on the floor stands at 0.
                    (height, Kind::Block { plan: own, foot }, 0.0, inside, spans[2].0 - v.at.pos.z)
                }
                _ => return None,
            };
            // Under the vise, or over the part, they are not in it.
            let level = zsel > -p.base_height && zsel < p.jaw_height + (s.all.max.z - s.all.min.z);
            (inside && level).then_some(Shim { steel: o, height, over: zsel, jaw, kind })
        })
        .collect()
}

/// The (along, across, Z) spans of a block's eight corners through its own
/// rotation, in the plan `plan` (#9669). The selection of what stands between
/// the jaws, the reading of its place and its height range share this one
/// rule, so a rotated block that reaches the jaws is kept whichever of the
/// three reads it, and a block that lies on its side is read by its real box.
/// The pattern is `Soft::steel_box`'s.
pub(super) fn block_spans(steel: &Steel, foot: Foot, height: f64, plan: &Plan) -> [Range; 3] {
    let at = &steel.at;
    let mut spans = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for k in 0..8 {
        let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
        let corner = Point3::new(pick(1, foot.0.0, foot.0.1), pick(2, foot.1.0, foot.1.1), pick(4, 0.0, height));
        let d = quat_rotate_point(at.rot, corner);
        let (along, across) = plan.local(at.pos.x + d.x, at.pos.y + d.y);
        for (r, v) in spans.iter_mut().zip([along, across, at.pos.z + d.z]) {
            *r = (r.0.min(v), r.1.max(v));
        }
    }
    spans
}

/// Those of `all` that the seat of a vise with no soft jaws reads: each pair of parallels,
/// and each block that can carry the part. The facts of a hold read the same ones.
///
/// #9669: this path reads a block for no place, and a shim with no stock
/// over it carries nothing: it stays out of the seat, as the soft path
/// keeps it out in its `spare`. #9669 review, BLOCKER 3: until #9674 gives
/// the plain vise its full answer, it keeps the centre rule of main - a
/// block whose footprint centre is past a jaw does not carry the part.
pub(super) fn in_the_seat<'a>(s: &Scene, all: Vec<Shim<'a>>, plan: &Plan, jaws: Range) -> Vec<Shim<'a>> {
    all.into_iter()
        .filter(|t| match &t.kind {
            Kind::Bars { .. } => true,
            Kind::Block { foot, .. } => {
                let spans = block_spans(t.steel, *foot, t.height, plan);
                let mid = 0.5 * (spans[1].0 + spans[1].1);
                mid > jaws.0 && mid < jaws.1 && lowest(&s.held, &[t], plan, jaws).is_some()
            }
        })
        .collect()
}

/// The highest ones: the part lies on these.
pub(super) fn highest<'s, 'a>(all: &'s [Shim<'a>]) -> Vec<&'s Shim<'a>> {
    let top = all.iter().map(|t| t.height).fold(0.0, f64::max);
    all.iter().filter(|t| top - t.height <= TOL).collect()
}

/// The lowest Z of the part over `on_top`, with the jaws at `on`.
pub(super) fn lowest(h: &Held, on_top: &[&Shim], plan: &Plan, on: Range) -> Option<f64> {
    on_top.iter().flat_map(|t| t.feet(plan, on)).filter_map(|(q, f)| h.heights(&q, f)).map(|r| r.0).reduce(f64::min)
}

/// Does the part lie flat on `on_top`, and on `also` at the same time?
///
/// # Errors
/// It does not reach over both parallels, or it tips.
pub(super) fn seat(h: &Held, on_top: &[&Shim], plan: &Plan, on: Range, also: &[(Plan, Foot)]) -> Result<f64, String> {
    if on_top.iter().any(|t| t.across()) {
        return Err("the parallels do not run along the jaws: place them again".into());
    }
    let feet = |skip: usize| on_top.iter().enumerate().filter(move |(k, _)| *k != skip).flat_map(|(_, t)| t.feet(plan, on));
    for (k, t) in on_top.iter().enumerate() {
        if let Kind::Bars { rails, .. } = &t.kind {
            let more: Vec<(Plan, Foot)> = feet(k).chain(also.iter().copied()).collect();
            return rails.seat(h, plan, on, &more);
        }
    }
    let low = lowest(h, on_top, plan, on).ok_or("nothing of the part stands over the block")?;
    vise_grip::flat(h, low, feet(usize::MAX).chain(also.iter().copied()).collect())
}
