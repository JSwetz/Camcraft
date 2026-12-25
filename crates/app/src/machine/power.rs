//! Spindle power formatting and watts-entry warning (issue #8750).
//!
//! Provenance: general machine-tool practice; `.mch` `spindle.power` is in
//! kilowatts (kW). A value typed in watts (for example `710` for a 710 W
//! router spindle) stays valid and loads without refusal, but triggers a
//! non-blocking warning in the Machines window, in the editors, and at post.

use serde_json::Value;

use super::validate::head_parts;
use super::Machine;

/// Spindle power above this value (in kW) is likely entered in watts.
/// Every shipped `.mch` machine is well below this threshold (max 22.4 kW).
pub const WATTS_WARNING_THRESHOLD_KW: f64 = 100.0;

/// Highest spindle power (in kW) among the shipped `.mch` machines.
pub const MAX_SHIPPED_POWER_KW: f64 = 22.4;

/// Format a finite positive number without floating-point dust.
fn fmt_clean(x: f64, decimals: usize) -> String {
    let rounded = x.round();
    if (x - rounded).abs() < 1e-9 && rounded.abs() < 1e15 {
        return format!("{rounded:.0}");
    }
    let s = format!("{x:.decimals$}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "0" || trimmed == "-0" {
        format!("{x}")
    } else {
        trimmed.to_owned()
    }
}

/// Format a positive kW value for display (for example `0.71`, `22.4`, `710`).
#[must_use]
pub fn fmt_kw(kw: f64) -> String {
    fmt_clean(kw, 6)
}

/// Format a positive watts value for display (for example `710`, `22400`).
#[must_use]
pub fn fmt_watts(watts: f64) -> String {
    let rounded = watts.round();
    if (watts - rounded).abs() < 1e-6 && rounded.abs() < 1e15 {
        return format!("{rounded:.0}");
    }
    fmt_clean(watts, 3)
}

/// Format spindle power in kW with its watt equivalent: `"0.71 kW (710 W)"`.
#[must_use]
pub fn format_kw_and_watts(kw: f64) -> String {
    if !kw.is_finite() || kw <= 0.0 {
        return format!("{kw} kW");
    }
    format!("{} kW ({} W)", fmt_kw(kw), fmt_watts(kw * 1000.0))
}

/// Return true when a stated spindle power (in kW) looks like watts.
#[must_use]
pub fn looks_like_watts(power_kw: f64) -> bool {
    power_kw.is_finite() && power_kw > WATTS_WARNING_THRESHOLD_KW
}

/// Convert a spindle power entered in watts to kilowatts.
#[must_use]
pub fn watts_to_kw(power_in_watts: f64) -> f64 {
    power_in_watts / 1000.0
}

/// Convert a spindle power entered in watts to clean kW text (`710` -> `"0.71"`).
#[must_use]
pub fn watts_to_kw_text(power_in_watts: f64) -> String {
    fmt_kw(watts_to_kw(power_in_watts))
}

/// Non-blocking warning when `power_kw` looks like watts rather than kW.
#[must_use]
pub fn watts_warning(power_kw: f64) -> Option<String> {
    if !looks_like_watts(power_kw) {
        return None;
    }
    let kw_text = fmt_kw(power_kw);
    let suggested = watts_to_kw_text(power_kw);
    let max_shipped = fmt_kw(MAX_SHIPPED_POWER_KW);
    Some(format!(
        "{kw_text} kW is more than any shipped machine has ({max_shipped} kW). \
         Did you mean {suggested} kW ({kw_text} W)?"
    ))
}

/// Non-blocking warning for a parsed [`Machine`] whose spindle power looks like watts.
#[must_use]
pub fn warning_for_machine(machine: &Machine) -> Option<String> {
    machine.spindle_power.and_then(watts_warning)
}

/// Non-blocking warning for an optional mounted [`Machine`].
#[must_use]
pub fn warning_for_machine_opt(machine: &Option<Machine>) -> Option<String> {
    machine.as_ref().and_then(warning_for_machine)
}

/// Non-blocking warning for a raw `.mch` JSON object, returning `(power, message)`.
#[must_use]
pub fn warning_for_json(raw: &Value) -> Option<(f64, String)> {
    let heads = head_parts(raw);
    let head = heads
        .iter()
        .find(|h| h.get("spindle").is_some_and(|s| !s.is_null()))
        .or(heads.first())?;
    let power = head.get("spindle")?.get("power")?.as_f64()?;
    watts_warning(power).map(|msg| (power, msg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_kw_and_watts_cleanly() {
        assert_eq!(format_kw_and_watts(0.71), "0.71 kW (710 W)");
        assert_eq!(format_kw_and_watts(0.29), "0.29 kW (290 W)");
        assert_eq!(format_kw_and_watts(0.15), "0.15 kW (150 W)");
        assert_eq!(format_kw_and_watts(1.5), "1.5 kW (1500 W)");
        assert_eq!(format_kw_and_watts(22.4), "22.4 kW (22400 W)");
        assert_eq!(format_kw_and_watts(710.0), "710 kW (710000 W)");
    }

    #[test]
    fn warns_only_above_threshold() {
        assert_eq!(watts_warning(0.71), None);
        assert_eq!(watts_warning(22.4), None);
        assert_eq!(watts_warning(100.0), None);
        assert_eq!(watts_warning(f64::NAN), None);
        assert_eq!(watts_warning(f64::INFINITY), None);
        assert_eq!(watts_warning(-500.0), None);
        assert_eq!(
            watts_warning(710.0).as_deref(),
            Some("710 kW is more than any shipped machine has (22.4 kW). Did you mean 0.71 kW (710 W)?")
        );
        assert_eq!(watts_to_kw_text(710.0), "0.71");
        assert_eq!(watts_to_kw_text(1500.0), "1.5");
    }
}
