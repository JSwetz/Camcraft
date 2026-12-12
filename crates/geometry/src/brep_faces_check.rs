//! The vertex check of a B-rep face table (#6594): every vertex of every
//! facet must lie on the surface of its face, within the chord tolerance the
//! mesh was made at and one micrometre. A table that fails it is stale or
//! wrong and is dropped, never used (the load check of the project file).
//! Provenance: point-to-plane, point-to-cylinder and point-to-cone distance,
//! as any analytic-geometry text gives them. No HSMWorks material consulted.

use crate::brep_faces::{BrepFaces, FaceSurface};
use crate::geometry::{Point3, Triangle};

/// The slack above the chord (mm): one micrometre.
pub const VERTEX_SLACK_MM: f64 = 0.001;

fn sub(a: [f64; 3], b: Point3) -> [f64; 3] {
    [a[0] - b.x, a[1] - b.y, a[2] - b.z]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The distance (mm) of `p` from `surface`, for a plane, cylinder or cone;
/// `None` for a face that is a spline or other (not checked) and for a
/// degenerate frame.
#[must_use]
pub fn distance_to(surface: &FaceSurface, p: Point3) -> Option<f64> {
    let direction = |axis: [f64; 3]| {
        let n = dot(axis, axis).sqrt();
        (n.is_finite() && n > 1e-12).then(|| [axis[0] / n, axis[1] / n, axis[2] / n])
    };
    match surface {
        FaceSurface::Plane { origin, normal } => {
            let n = direction(*normal)?;
            Some(dot(sub(*origin, p), n).abs())
        }
        FaceSurface::Cylinder { origin, axis, radius } => {
            let d = direction(*axis)?;
            let q = sub(*origin, p);
            let along = dot(q, d);
            let perp = [q[0] - along * d[0], q[1] - along * d[1], q[2] - along * d[2]];
            Some((dot(perp, perp).sqrt() - radius).abs())
        }
        FaceSurface::Cone { origin, axis, radius_at_origin, half_angle } => {
            let d = direction(*axis)?;
            let q = sub(*origin, p);
            let along = -dot(q, d);
            let perp = [q[0] + along * d[0], q[1] + along * d[1], q[2] + along * d[2]];
            let radius = radius_at_origin + along * half_angle.tan();
            Some((dot(perp, perp).sqrt() - radius).abs() * half_angle.cos().abs())
        }
        FaceSurface::Spline | FaceSurface::Other => None,
    }
}

impl BrepFaces {
    /// Check that each vertex of each facet lies on its face's plane,
    /// cylinder or cone within `chord_mm` + [`VERTEX_SLACK_MM`]. A spline or
    /// other face is not checked. `Err` names the first facet that fails.
    pub fn vertex_check(&self, facets: &[Triangle]) -> Result<(), String> {
        let limit = self.chord_mm + VERTEX_SLACK_MM;
        for r in &self.ranges {
            let face = self.face(r.face).ok_or_else(|| format!("facets {}..{} name face {}, which is not in the table", r.start, r.end, r.face))?;
            for i in r.start..r.end {
                let t = facets.get(i).ok_or_else(|| format!("facet {i} is not in the mesh"))?;
                for p in [t.a, t.b, t.c] {
                    if let Some(d) = distance_to(&face.surface, p)
                        && (d.is_nan() || d > limit)
                    {
                        return Err(format!("facet {i} has a vertex {d:.6} mm off its face {} (limit {limit:.6} mm)", r.face));
                    }
                }
            }
        }
        Ok(())
    }
}
