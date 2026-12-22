//! "Do not touch" protection for the V2 2D Contour (#7780): rapid link
//! elevation and independent full-tool 3D verification across flutes, shank
//! and holder. Any hit that remains refuses the path by item name.
//! Provenance: our own design record `docs/decisions/7780-v2-contour-sources-boundaries.md`;
//! reuses the full-tool verifier `camcraft_sim::verify::AvoidSpec`.

use camcraft_sim::verify::{AVOID_PAD, AVOID_VERIFY_TOL, AvoidSpec, Warning, elevate_rapid_links};

use crate::cl::Toolpath;

use super::V2_CONTOUR;
use super::super::face::GenError;

/// Elevate upright rapid links over protected items and run independent 3D
/// full-tool verification. Refuses by item name if any hit remains.
pub(super) fn finalize(mut path: Toolpath, avoid: &AvoidSpec) -> Result<Toolpath, GenError> {
    if avoid.is_empty() {
        return Ok(path);
    }
    let notes = elevate_rapid_links(&mut path, avoid, None, AVOID_PAD);
    path.notes.extend(notes);
    match avoid.hits_named(&path, AVOID_VERIFY_TOL) {
        Ok(hits) if hits.is_empty() => Ok(path),
        Ok(hits) => {
            let msg = match hits.first() {
                Some((Warning::AvoidHit { part, short_mm, .. }, label)) => format!(
                    "{V2_CONTOUR} cannot cut clear of protected 'Do not touch' {label} ({part:?}, {short_mm:.3} mm short of {:.2} mm clearance) (turn DEBUGGING V2 PATHS off for the old planner)",
                    avoid.clearance
                ),
                _ => format!(
                    "{V2_CONTOUR} cannot cut clear of protected 'Do not touch' {} (turn DEBUGGING V2 PATHS off for the old planner)",
                    avoid.names_list()
                ),
            };
            Err(GenError::Invalid(msg).with_ghost(&path))
        }
        Err(e) => Err(GenError::Invalid(format!(
            "{V2_CONTOUR} cannot verify 'Do not touch': {e} (turn DEBUGGING V2 PATHS off for the old planner)"
        ))
        .with_ghost(&path)),
    }
}
