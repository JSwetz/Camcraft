//! A block that is drawn in a jaw of a mod vise (#9966, `seat_check`). On the
//! machine it cannot stand there: the operator puts it against the jaw, nearer
//! to the cut, and every fixture check read it in the wrong place.
//!
//! - **No stock is read.** Steel in steel is wrong with each stock, also with
//!   none, or with one that cannot be read. The callers ask before they read it.
//! - **The steel as it is.** A jaw is two boxes: the body, and the insert on its
//!   face, each with its own width and height. The drawn solid takes the wider
//!   of the two for both (`modvise::mesh`); a block can stand in that space.
//! - **The real pose of both.** A turned or tilted block is read as it stands,
//!   not by the box round it.
//! - **Each pair of a jaw and a block**, whether the vise has the stock or not:
//!   steel in steel is wrong beside a spare vise too.
//! - **The depth is the shortest way out** of all of the jaw, mm ([`way_out`]).
//!   A block that is in no part of the jaw by more than [`TOL`] is a touch.
//! - **An imported shape has no sizes.** A jaw that is cut for a block keeps the
//!   sizes that it was made with, and they say nothing of the cut. Where the
//!   boxes round the two real shapes meet, the post says that it was not checked.
//!
//! Provenance: the separating axis test for two boxes, and for boxes that move
//! (public literature: Gottschalk, Lin and Manocha, "OBBTree", 1996; Ericson,
//! "Real-Time Collision Detection", 2005); our own code.

use super::steel::Steel;
use super::{Finding, Level, NOT_CHECKED, finding};
use crate::accessory::Accessory;
use crate::geometry::{Aabb, Point3, quat_rotate_point, transform_point};
use crate::held_stock::{Range, TOL};
use crate::modvise::JawParams;
use crate::schema::Location;

/// A box in space: its middle, and the three half edges as vectors.
pub(super) struct Solid {
    mid: Point3,
    half: [Point3; 3],
}

fn dot(a: Point3, b: Point3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn cross(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

/// `a` with the length 1; `None` for one with no direction.
fn unit(a: Point3) -> Option<Point3> {
    let len = dot(a, a).sqrt();
    (len > 1e-9).then(|| Point3::new(a.x / len, a.y / len, a.z / len))
}

impl Solid {
    /// The box from `lo` to `hi` in the frame `at`.
    pub(super) fn new(at: &Location, lo: Point3, hi: Point3) -> Self {
        let mid = Point3::new(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y), 0.5 * (lo.z + hi.z));
        let edges = [
            Point3::new(0.5 * (hi.x - lo.x), 0.0, 0.0),
            Point3::new(0.0, 0.5 * (hi.y - lo.y), 0.0),
            Point3::new(0.0, 0.0, 0.5 * (hi.z - lo.z)),
        ];
        Self { mid: transform_point(mid, at.pos, at.rot), half: edges.map(|e| quat_rotate_point(at.rot, e)) }
    }

    /// How far it reaches from its middle along the unit direction `n`.
    fn reach(&self, n: Point3) -> f64 {
        self.half.iter().map(|h| dot(*h, n).abs()).sum()
    }

    /// From the middle of `o` to its own.
    fn from(&self, o: &Solid) -> Point3 {
        Point3::new(self.mid.x - o.mid.x, self.mid.y - o.mid.y, self.mid.z - o.mid.z)
    }

    /// The directions along which two boxes can be apart: the faces of the two,
    /// and an edge of the one against an edge of the other. For near parallel
    /// edges the faces give the answer.
    fn axes(&self, o: &Solid) -> Vec<Point3> {
        let directions = |s: &Solid| s.half.map(unit);
        let (mine, other) = (directions(self), directions(o));
        let edges = mine.iter().flatten().flat_map(|a| other.iter().flatten().filter_map(|b| unit(cross(*a, *b))));
        mine.iter().chain(&other).flatten().copied().chain(edges).collect()
    }

    /// How far it must move to be clear of `o`; zero or less when it is clear.
    pub(super) fn depth_in(&self, o: &Solid) -> f64 {
        let apart = self.from(o);
        self.axes(o).into_iter().map(|n| self.reach(n) + o.reach(n) - dot(apart, n).abs()).fold(f64::INFINITY, f64::min)
    }

    /// Between which distances along the unit direction `d` it is in `o`.
    fn meets_along(&self, o: &Solid, d: Point3) -> Option<Range> {
        let (apart, mut in_it) = (self.from(o), (f64::NEG_INFINITY, f64::INFINITY));
        for n in self.axes(o) {
            let (room, off, rate) = (self.reach(n) + o.reach(n), dot(apart, n), dot(d, n));
            if rate.abs() < 1e-9 {
                // It moves along this side. A touch of the side is no contact.
                if off.abs() >= room - TOL {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-room - off) / rate, (room - off) / rate);
            in_it = (in_it.0.max(a.min(b)), in_it.1.min(a.max(b)));
        }
        (in_it.1 > in_it.0).then_some(in_it)
    }
}

/// The shortest straight move that takes `steel` out of all of `jaw`, along a
/// face or an edge of the two, mm. Out of one box alone it can come into the next
/// one: out of the insert into the body. A jaw stands on its base, so nothing
/// goes out down through it (`up` is its height).
fn way_out(steel: &Solid, jaw: &[Solid], up: Point3) -> f64 {
    // The boxes of a jaw have one pose, so the first one has all directions.
    let Some(first) = jaw.first() else { return 0.0 };
    let ways = steel.axes(first).into_iter().flat_map(|d| [d, Point3::new(-d.x, -d.y, -d.z)]).filter(|d| dot(*d, up) > -1e-9);
    ways.map(|d| {
        let mut full: Vec<Range> = jaw.iter().filter_map(|j| steel.meets_along(j, d)).collect();
        full.sort_by(|a, b| a.0.total_cmp(&b.0));
        full.iter().fold(0.0, |gone, r| if r.0 <= gone + TOL { r.1.max(gone) } else { gone })
    })
    .fold(f64::INFINITY, f64::min)
}

/// The steel of jaw `j` at `at`: its body, its insert, and what goes through the
/// two. Without the last one, steel on the seam is in each of them by a half.
fn steel_of(j: &JawParams, at: &Location) -> [Solid; 3] {
    let (x, face) = (j.centre_x(), j.face_y());
    let front = face - j.jaw_thickness;
    let rear = front - j.body_length;
    let part = |wide: f64, y0: f64, y1: f64, tall: f64| {
        Solid::new(at, Point3::new(x - 0.5 * wide, y0, 0.0), Point3::new(x + 0.5 * wide, y1, tall))
    };
    [
        part(j.body_width, rear, front, j.body_height),
        part(j.jaw_width, front, face, j.jaw_height),
        part(j.body_width.min(j.jaw_width), rear, face, j.body_height.min(j.jaw_height)),
    ]
}

/// How deep `steel` stands in the jaw `j` at `at`, mm, as [`way_out`] has it; `None` for a touch.
fn deep_in(steel: &Solid, j: &JawParams, at: &Location) -> Option<f64> {
    let jaw = steel_of(j, at);
    let up = quat_rotate_point(at.rot, Point3::new(0.0, 0.0, 1.0));
    jaw.iter().any(|j| steel.depth_in(j) > TOL).then(|| way_out(steel, &jaw, up))
}

/// Can the real shapes of `a` and `b` meet, by the boxes round them? Two that
/// have no box can.
fn can_meet(a: &Steel, b: &Steel) -> bool {
    a.solid.as_ref().zip(b.solid.as_ref()).is_none_or(|(a, b)| boxes_meet(a, b))
}

/// Do two boxes share more than a touch?
fn boxes_meet(a: &Aabb, b: &Aabb) -> bool {
    let over = |a0: f64, a1: f64, b0: f64, b1: f64| a1.min(b1) - a0.max(b0) > TOL;
    over(a.min.x, a.max.x, b.min.x, b.max.x) && over(a.min.y, a.max.y, b.min.y, b.max.y) && over(a.min.z, a.max.z, b.min.z, b.max.z)
}

/// One finding for each block of `setup` and each mod vise jaw that it stands
/// in. `from` is the setup that leaves the stock.
pub(super) fn judge(tagged: &[Steel], setup: &str, from: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    for b in tagged {
        let block = match b.def.accessory {
            Some(Accessory::Block { length, width, height }) => {
                Some(Solid::new(&b.at, Point3::new(-0.5 * length, -0.5 * width, 0.0), Point3::new(0.5 * length, 0.5 * width, height)))
            }
            None if b.reshaped_block => None,
            _ => continue,
        };
        for o in tagged {
            let Some(jaw) = &o.def.mod_jaw else { continue };
            if let Some(shape) = [b, o].into_iter().find(|s| s.reshaped) {
                if can_meet(b, o) {
                    let what = format!(
                        "it stands at the mod vise jaw '{}', and '{}' has an imported shape: nothing checked if the two are in each other",
                        o.name, shape.name
                    );
                    out.push(finding(&b.name, setup, from, Level::Unchecked, NOT_CHECKED, what));
                }
                continue;
            }
            let Some(block) = &block else { continue };
            let Some(deep) = deep_in(block, jaw, &o.at) else { continue };
            let what = format!(
                "it stands {deep:.3} mm in the mod vise jaw '{}'. On the machine it cannot stand there: move it clear of the jaw",
                o.name
            );
            out.push(finding(&b.name, setup, from, Level::Hold, "fixture_in_a_jaw", what));
        }
    }
    out
}

#[cfg(test)]
#[path = "seat_check_mod_jaw_tests.rs"]
mod tests;
