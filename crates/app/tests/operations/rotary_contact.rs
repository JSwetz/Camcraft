//! Provenance: nearest triangle contact from Euclidean plane and segment projections.

use camcraft_app::geometry::{Mesh, Point3, Triangle};

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn along(a: V, direction: V, t: f64) -> V {
    [
        a[0] + t * direction[0],
        a[1] + t * direction[1],
        a[2] + t * direction[2],
    ]
}

/// Project onto every facet and edge. The closest candidate is the model contact.
/// This independent test helper does not use the generator's contact implementation.
pub fn nearest_point(mesh: &Mesh, centre: Point3) -> Point3 {
    Facets::of(mesh).nearest(centre)
}

/// The facets of a model, each with its box, for many reads of one model (#9692).
pub struct Facets(Vec<([V; 3], [V; 2])>);

impl Facets {
    pub fn of(mesh: &Mesh) -> Self {
        let boxed = |t: &Triangle| {
            let corners = [t.a, t.b, t.c].map(|p| [p.x, p.y, p.z]);
            let edge = |pick: fn(f64, f64) -> f64| [0, 1, 2].map(|i| pick(pick(corners[0][i], corners[1][i]), corners[2][i]));
            (corners, [edge(f64::min), edge(f64::max)])
        };
        Self(mesh.facets.iter().map(boxed).collect())
    }

    /// [`nearest_point`]. A facet whose whole box is farther than the best
    /// candidate so far holds no closer one, so its projections are left out.
    pub fn nearest(&self, centre: Point3) -> Point3 {
        self.nearest_where(centre, |away, best| away > best * (1.0 + 1e-9))
    }

    /// The closest candidate of the facets that `skip` (the squared distance to
    /// the box, the best one so far) does not leave out.
    fn nearest_where(&self, centre: Point3, skip: impl Fn(f64, f64) -> bool) -> Point3 {
        let p = [centre.x, centre.y, centre.z];
        assert!(p.iter().all(|x| x.is_finite()), "non-finite ball centre");
        let mut best = (f64::INFINITY, None);
        for (corners, bounds) in &self.0 {
            if !skip(box_distance2(p, bounds), best.0) {
                project(p, corners, &mut best);
            }
        }
        let q = best.1.expect("the fixture must have a finite model contact");
        Point3::new(q[0], q[1], q[2])
    }
}

/// The squared distance from `p` to the box `lo..hi`; 0 in it.
fn box_distance2(p: V, [lo, hi]: &[V; 2]) -> f64 {
    let mut sum = 0.0;
    for i in 0..3 {
        let out = if p[i] < lo[i] { lo[i] - p[i] } else if p[i] > hi[i] { p[i] - hi[i] } else { 0.0 };
        sum += out * out;
    }
    sum
}

/// Read the closest point of each edge and of the plane of one facet into `best`.
fn project(p: V, &[a, b, c]: &[V; 3], best: &mut (f64, Option<V>)) {
    let mut consider = |q: V| {
        let delta = sub(p, q);
        let distance = dot(delta, delta);
        if distance < best.0 {
            *best = (distance, Some(q));
        }
    };
    for (start, end) in [(a, b), (b, c), (c, a)] {
        let edge = sub(end, start);
        let length2 = dot(edge, edge);
        let t = if length2 > 0.0 {
            (dot(sub(p, start), edge) / length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        consider(along(start, edge, t));
    }
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let (bb, bc, cc) = (dot(ab, ab), dot(ab, ac), dot(ac, ac));
    let determinant = bb * cc - bc * bc;
    if determinant > 0.0 {
        let u = (dot(ap, ab) * cc - dot(ap, ac) * bc) / determinant;
        let v = (dot(ap, ac) * bb - dot(ap, ab) * bc) / determinant;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
            consider(along(along(a, ab, u), ac, v));
        }
    }
}

/// #4983: the Bottom bound of one cut, with a ball of `radius` on the
/// posed `tip` along `axis`. The model point nearest the ball centre is at
/// or over `bottom - tolerance`. A ball that touches nothing (its centre
/// more than `radius + tolerance` from the model) also keeps its tip at or
/// over `bottom - tolerance`, so no cut is outside the bound.
pub fn bottom_bound(mesh: &Mesh, tip: Point3, axis: V, radius: f64, tolerance: f64, bottom: f64) -> Result<(), String> {
    let floor = bottom - tolerance;
    let centre = along([tip.x, tip.y, tip.z], axis, radius);
    let touch = nearest_point(mesh, Point3::new(centre[0], centre[1], centre[2]));
    if touch.z < floor {
        return Err(format!("the ball touches at {touch:?}, under {floor}"));
    }
    let gap = sub(centre, [touch.x, touch.y, touch.z]);
    if dot(gap, gap).sqrt() > radius + tolerance && tip.z < floor {
        return Err(format!("the ball touches nothing and its tip z {} is under {floor}", tip.z));
    }
    Ok(())
}

/// #4983 review: a feed under the Bottom that touches nothing fails the
/// bound, on the laid bar and on a model whose nearest point is over it.
#[test]
fn bottom_bound_refuses_a_cut_under_the_bottom_that_touches_nothing() {
    let z = [0.0, 0.0, 1.0];
    let fake = Point3::new(0.0, 0.0, -20.0);
    assert!(bottom_bound(&super::laid_mesh(), fake, z, 3.0, 0.1, -4.0).is_err());
    let flat = |h: f64| {
        Mesh::from_facets(vec![Triangle::new(
            Point3::new(-5.0, -5.0, h),
            Point3::new(5.0, -5.0, h),
            Point3::new(0.0, 5.0, h),
        )])
    };
    let low = Point3::new(0.0, 0.0, -20.0);
    assert!(nearest_point(&flat(0.0), Point3::new(0.0, 0.0, -17.0)).z >= -4.1);
    assert!(bottom_bound(&flat(0.0), low, z, 3.0, 0.1, -4.0).is_err());
    assert!(bottom_bound(&flat(0.0), Point3::new(0.0, 0.0, 0.0), z, 3.0, 0.1, -4.0).is_ok());
    assert!(bottom_bound(&flat(-4.2), Point3::new(0.0, 0.0, -4.2), z, 3.0, 0.1, -4.0).is_err());
}

#[test]
fn nearest_point_projects_to_face_edge_and_vertex() {
    let mesh = Mesh::from_facets(vec![Triangle::new(
        Point3::new(0.0, 0.0, -4.2),
        Point3::new(2.0, 0.0, -4.2),
        Point3::new(0.0, 2.0, -4.2),
    )]);
    for (centre, expected) in [
        (Point3::new(0.5, 0.5, -1.2), Point3::new(0.5, 0.5, -4.2)),
        (Point3::new(2.0, 2.0, -1.2), Point3::new(1.0, 1.0, -4.2)),
        (Point3::new(-1.0, -1.0, -1.2), Point3::new(0.0, 0.0, -4.2)),
    ] {
        let actual = nearest_point(&mesh, centre);
        assert!((actual.x - expected.x).abs() < 1e-12);
        assert!((actual.y - expected.y).abs() < 1e-12);
        assert!((actual.z - expected.z).abs() < 1e-12);
    }
}

/// #9692: the boxes leave out no facet that has the answer. The point is the
/// same, bit for bit, as with no facet left out: in, on and off the bar, and at
/// places that two facets share.
#[test]
fn the_boxes_leave_the_nearest_point_as_it_is() {
    let mesh = super::laid_mesh();
    let facets = Facets::of(&mesh);
    let mut state = 9692u64;
    let mut next = |lo: f64, hi: f64| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * (((state >> 11) as f64) / ((1u64 << 53) as f64))
    };
    let mut centres: Vec<Point3> = (0..300).map(|_| Point3::new(next(-40.0, 40.0), next(-25.0, 25.0), next(-25.0, 25.0))).collect();
    centres.extend(mesh.facets.iter().take(100).flat_map(|t| [t.a, Point3::new(0.5 * (t.a.x + t.b.x), 0.5 * (t.a.y + t.b.y), 0.5 * (t.a.z + t.b.z))]));
    for q in centres {
        let bits = |n: Point3| [n.x, n.y, n.z].map(f64::to_bits);
        let all = facets.nearest_where(q, |_, _| false);
        assert_eq!(bits(facets.nearest(q)), bits(all), "{q:?}");
    }
}
