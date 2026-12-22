//! Provenance evaluation and metadata normalization helpers for
//! `camcraft.sim-bundle.v1`: fixture completeness, WCS frames, analytic
//! stock, tools, and tool holder segments in millimeters.
//! Provenance: public JSON bundle schema; zero customer data.

use std::collections::BTreeMap;

use serde_json::Value;

use super::schema::{
    finite_vec3, pick_mm, AnalyticStock, AnalyticStockShape, BundleHolder, BundleTool,
    FixtureStatus, HolderSegment, LengthUnit, RawAnalyticStock, RawBundleManifest, RawHolder,
    RawToolEntry, RawWcsFrame, WcsFrame,
};
use super::{BundleProvenance, LoadedFixture, SimBundleError};

pub(super) fn build_provenance(
    schema: String,
    source_units: LengthUnit,
    tools_source_units: Option<LengthUnit>,
    manifest: &RawBundleManifest,
    workholding: &[LoadedFixture],
    unlisted_wh: Vec<String>,
    mut warnings: Vec<String>,
) -> Result<BundleProvenance, SimBundleError> {
    let any_open = workholding.iter().any(|f| !f.is_closed_mesh());
    let has_fixture_skip = manifest
        .skips
        .iter()
        .any(|s| s.get("category").and_then(Value::as_str) == Some("fixture"));
    let has_fixture_gap = manifest
        .gaps
        .iter()
        .any(|g| g.starts_with("missing_fixture_file:") || g.starts_with("degenerate_fixture_mesh:"));
    let any_issue = has_fixture_skip
        || has_fixture_gap
        || !manifest.unresolved_external_files.is_empty()
        || !manifest.failures.is_empty()
        || !unlisted_wh.is_empty()
        || matches!(manifest.fixture_status, Some(FixtureStatus::Partial | FixtureStatus::Unresolved));

    let fixture_status = if !workholding.is_empty() {
        if any_issue { FixtureStatus::Partial } else { FixtureStatus::Complete }
    } else if any_issue {
        FixtureStatus::Unresolved
    } else {
        manifest.fixture_status.unwrap_or(FixtureStatus::NoneDefined)
    };

    let ready = !workholding.is_empty() && fixture_status == FixtureStatus::Complete && !any_open;
    if manifest.fixtures_ready_for_mesh_collision && !ready {
        warnings.push(
            "manifest reports fixtures_ready_for_mesh_collision=true, but loader found missing, incomplete, or non-closed fixtures"
                .to_owned(),
        );
    }
    if manifest.collision_free_claim && !ready {
        return Err(SimBundleError::UnsafeCollisionClaim(format!(
            "fixture_status={fixture_status:?}, fixtures={}, open_or_fallback={any_open}",
            workholding.len()
        )));
    }
    let fixture_warning = if ready {
        None
    } else if fixture_status == FixtureStatus::NoneDefined && workholding.is_empty() {
        Some("no fixture solids present; collision checks cannot assume fixture clearance".to_owned())
    } else if !workholding.is_empty() && any_open {
        Some("one or more fixture meshes are non-closed; use explicit aabb_fallback_mm".to_owned())
    } else {
        Some("fixture solids incomplete or unresolved; collision checks cannot assume fixture clearance".to_owned())
    };
    if let Some(w) = &fixture_warning {
        warnings.push(w.clone());
    }
    Ok(BundleProvenance {
        schema,
        source_units,
        tools_source_units,
        frame: manifest.frame.clone().unwrap_or_else(|| "world".to_owned()),
        weld_mm: manifest.weld_mm,
        fixture_status,
        fixtures_ready_for_mesh_collision: ready,
        collision_free_claim: false,
        fixture_warning,
        unlisted_workholding_files: unlisted_wh,
        skips: manifest.skips.clone(),
        unresolved_external_files: manifest.unresolved_external_files.clone(),
        failures: manifest.failures.clone(),
        gaps: manifest.gaps.clone(),
        warnings,
    })
}

pub(super) fn convert_wcs_frames(
    raw: &BTreeMap<String, RawWcsFrame>,
) -> Result<BTreeMap<String, WcsFrame>, SimBundleError> {
    let mut out = BTreeMap::new();
    for (k, f) in raw {
        for (name, vec) in [
            ("origin", f.origin),
            ("x_axis", f.x_axis),
            ("y_axis", f.y_axis),
            ("z_axis", f.z_axis),
        ] {
            if let Some(v) = vec
                && !finite_vec3(v)
            {
                return Err(SimBundleError::InvalidField {
                    label: format!("wcs_frames.{k}.{name}"),
                    reason: "non-finite vector component".to_owned(),
                });
            }
        }
        if let Some(u) = f.units.as_deref()
            && u != "mm"
        {
            return Err(SimBundleError::UnsupportedUnits {
                file: format!("wcs_frames.{k}"),
                got: u.to_owned(),
            });
        }
        out.insert(
            k.clone(),
            WcsFrame {
                origin_mm: f.origin,
                x_axis: f.x_axis,
                y_axis: f.y_axis,
                z_axis: f.z_axis,
                units: "mm".to_owned(),
            },
        );
    }
    Ok(out)
}

pub(super) fn convert_analytic_stock(raw: &RawAnalyticStock) -> Result<AnalyticStock, SimBundleError> {
    let shape = raw.shape.ok_or_else(|| SimBundleError::InvalidStock("missing shape".to_owned()))?;
    if let Some(u) = raw.units.as_deref()
        && u != "mm"
    {
        return Err(SimBundleError::InvalidStock(format!("units must be \"mm\", got {u:?}")));
    }
    let sz = raw.size_mm.ok_or_else(|| SimBundleError::InvalidStock("missing size_mm".to_owned()))?;
    let (sx, sy, sz_val) = (sz.x.unwrap_or(0.0), sz.y.unwrap_or(0.0), sz.z.unwrap_or(0.0));
    if !(sx.is_finite() && sy.is_finite() && sx > 0.0 && sy > 0.0) {
        return Err(SimBundleError::InvalidStock(
            "size_mm.x and size_mm.y must be positive and finite".to_owned(),
        ));
    }
    if shape == AnalyticStockShape::Rectangular && !(sz_val.is_finite() && sz_val > 0.0) {
        return Err(SimBundleError::InvalidStock(
            "rectangular size_mm.z must be positive and finite".to_owned(),
        ));
    }
    if shape == AnalyticStockShape::Cylindrical && sz.z.is_some() && !(sz_val.is_finite() && sz_val > 0.0) {
        return Err(SimBundleError::InvalidStock(
            "cylindrical size_mm.z must be positive and finite".to_owned(),
        ));
    }
    let centroid_mm = match raw.centroid_mm {
        Some(c) => {
            let v = [c.x.unwrap_or(0.0), c.y.unwrap_or(0.0), c.z.unwrap_or(0.0)];
            if !finite_vec3(v) {
                return Err(SimBundleError::InvalidStock("non-finite centroid_mm".to_owned()));
            }
            Some(v)
        }
        None => None,
    };
    if let Some(e) = raw.extents_mm
        && (!finite_vec3(e.min) || !finite_vec3(e.max))
    {
        return Err(SimBundleError::InvalidStock("non-finite extents_mm".to_owned()));
    }
    if let Some(tz) = raw.top_z_mm
        && !tz.is_finite()
    {
        return Err(SimBundleError::InvalidStock("non-finite top_z_mm".to_owned()));
    }
    Ok(AnalyticStock {
        machine_group_id: raw.machine_group_id.clone(),
        shape,
        size_mm: [sx, sy, sz_val],
        extents_mm: raw.extents_mm,
        centroid_mm,
        top_z_mm: raw.top_z_mm,
        cyl_axis: raw.cyl_axis.clone(),
        rect_anchor: raw.rect_anchor.clone(),
        cyl_anchor: raw.cyl_anchor.clone(),
        stock_plane_id: raw.stock_plane_id.clone(),
        frame: raw.frame.clone(),
    })
}

fn check_opt_nonneg(label: &str, v: Option<f64>) -> Result<Option<f64>, SimBundleError> {
    if let Some(x) = v
        && (!x.is_finite() || x < 0.0)
    {
        return Err(SimBundleError::InvalidField {
            label: label.to_owned(),
            reason: format!("expected finite non-negative mm value, got {x}"),
        });
    }
    Ok(v)
}

pub(super) fn convert_tools(raw_tools: &[RawToolEntry]) -> Result<Vec<BundleTool>, SimBundleError> {
    let mut out = Vec::with_capacity(raw_tools.len());
    for (i, t) in raw_tools.iter().enumerate() {
        let p = format!("tools[{i}]");
        let holder = t.holder.as_ref().map(|h| convert_holder(&format!("{p}.holder"), h)).transpose()?;
        out.push(BundleTool {
            number: t.number,
            name: t.name.clone(),
            dia_mm: check_opt_nonneg(&format!("{p}.dia_mm"), pick_mm(t.dia_mm, t.dia_in))?,
            shank_dia_mm: check_opt_nonneg(&format!("{p}.shank_dia_mm"), pick_mm(t.shank_dia_mm, t.shank_dia_in))?,
            corner_radius_mm: check_opt_nonneg(&format!("{p}.corner_radius_mm"), pick_mm(t.corner_radius_mm, t.corner_radius_in))?,
            loc_mm: check_opt_nonneg(&format!("{p}.loc_mm"), pick_mm(t.loc_mm, t.loc_in))?,
            flute_length_mm: check_opt_nonneg(&format!("{p}.flute_length_mm"), pick_mm(t.flute_length_mm, t.flute_length_in))?,
            shoulder_length_mm: check_opt_nonneg(&format!("{p}.shoulder_length_mm"), pick_mm(t.shoulder_length_mm, t.shoulder_length_in))?,
            overall_length_mm: check_opt_nonneg(&format!("{p}.overall_length_mm"), pick_mm(t.overall_length_mm, t.overall_length_in))?,
            holder_length_mm: check_opt_nonneg(&format!("{p}.holder_length_mm"), pick_mm(t.holder_length_mm, t.holder_length_in))?,
            holder_dia_mm: check_opt_nonneg(&format!("{p}.holder_dia_mm"), pick_mm(t.holder_dia_mm, t.holder_dia_in))?,
            projection_mm: check_opt_nonneg(&format!("{p}.projection_mm"), pick_mm(t.projection_mm, t.projection_in))?,
            stickout_mm: check_opt_nonneg(&format!("{p}.stickout_mm"), pick_mm(t.stickout_mm, t.stickout_in))?,
            gauge_length_mm: check_opt_nonneg(&format!("{p}.gauge_length_mm"), pick_mm(t.gauge_length_mm, t.gauge_length_in))?,
            holder,
        });
    }
    Ok(out)
}

fn convert_holder(label: &str, h: &RawHolder) -> Result<BundleHolder, SimBundleError> {
    let mut segments = Vec::with_capacity(h.segments.len());
    for (j, s) in h.segments.iter().enumerate() {
        let sp = format!("{label}.segments[{j}]");
        segments.push(HolderSegment {
            height_mm: check_opt_nonneg(&format!("{sp}.height_mm"), pick_mm(s.height_mm, s.height_in))?,
            dia_lower_mm: check_opt_nonneg(&format!("{sp}.dia_lower_mm"), pick_mm(s.dia_lower_mm, s.dia_lower_in))?,
            dia_upper_mm: check_opt_nonneg(&format!("{sp}.dia_upper_mm"), pick_mm(s.dia_upper_mm, s.dia_upper_in))?,
        });
    }
    Ok(BundleHolder {
        name: h.name.clone(),
        lib: h.lib.clone(),
        max_dia_mm: check_opt_nonneg(&format!("{label}.max_dia_mm"), pick_mm(h.max_dia_mm, h.max_dia_in))?,
        overall_height_mm: check_opt_nonneg(&format!("{label}.overall_height_mm"), pick_mm(h.overall_height_mm, h.overall_height_in))?,
        segments,
    })
}
