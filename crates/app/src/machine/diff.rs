//! Compare two parsed [`Machine`] definitions and list what changed (#8745).
//!
//! Provenance: our own summary over [`Machine`] and [`AxisLimits`]; no vendor
//! material involved.

use super::{AxisDirection, Coolant, Machine};
use camcraft_post::post::CoolantMode;

const UNSTATED: &str = "not stated";

/// Describe what changes from `before` (the setup's mounted copy) to `after`
/// (the file on disk) as `(label, detail)` rows. Empty when the two are equal.
///
/// Structural guarantee: every named field checked below is written from
/// `after` into a scratch copy of `before`. If the scratch copy still differs
/// from `after` at the end, `"Other settings: updated"` is added so no changed
/// field on [`Machine`] can ever be silently dropped.
#[must_use]
pub fn describe(before: &Machine, after: &Machine) -> Vec<(String, String)> {
    if before == after {
        return Vec::new();
    }
    let inch = after.units.as_deref() == Some("inch");
    let mut covered = before.clone();
    let mut out = Vec::new();

    diff_axes(&mut covered, after, inch, &mut out);
    diff_spindle(&mut covered, after, inch, &mut out);
    diff_coolants(&mut covered, after, &mut out);
    diff_general_and_tooling(&mut covered, after, inch, &mut out);

    if covered != *after {
        out.push(("Other settings".to_owned(), "updated".to_owned()));
    }
    out
}

fn diff_axes(covered: &mut Machine, after: &Machine, inch: bool, out: &mut Vec<(String, String)>) {
    for a in &after.axes {
        let Some(b) = covered.axes.iter_mut().find(|x| x.name == a.name) else {
            let kind = if a.rotary { "rotary" } else { "linear" };
            out.push(("Axes".to_owned(), format!("added {} ({kind})", a.name)));
            covered.axes.push(a.clone());
            continue;
        };
        let (dist, rate, scale) = if a.rotary {
            ("deg", "deg/min", 1.0)
        } else if inch {
            ("in", "in/min", 1.0 / 25.4)
        } else {
            ("mm", "mm/min", 1.0)
        };
        if b.travel != a.travel {
            out.push((
                format!("{} travel", a.name),
                format!("{} -> {}", fmt_range(b.travel, dist, scale), fmt_range(a.travel, dist, scale)),
            ));
            b.travel = a.travel;
        }
        if b.stroke != a.stroke {
            out.push((
                format!("{} stroke", a.name),
                format!("{} -> {}", fmt_opt(b.stroke, dist, scale), fmt_opt(a.stroke, dist, scale)),
            ));
            b.stroke = a.stroke;
        }
        if b.feed != a.feed {
            out.push((
                format!("{} feed", a.name),
                format!("{} -> {}", fmt_opt(b.feed, rate, scale), fmt_opt(a.feed, rate, scale)),
            ));
            b.feed = a.feed;
        }
        if b.rapid != a.rapid {
            out.push((
                format!("{} rapid", a.name),
                format!("{} -> {}", fmt_opt(b.rapid, rate, scale), fmt_opt(a.rapid, rate, scale)),
            ));
            b.rapid = a.rapid;
        }
        if b.direction != a.direction {
            out.push((
                format!("{} direction", a.name),
                format!("{} -> {}", fmt_direction(b.direction), fmt_direction(a.direction)),
            ));
            b.direction = a.direction;
        }
        if *b != *a {
            out.push((format!("{} other settings", a.name), "updated".to_owned()));
            *b = a.clone();
        }
    }
    covered.axes.retain(|b| {
        if after.axes.iter().any(|a| a.name == b.name) {
            true
        } else {
            out.push(("Axes".to_owned(), format!("removed {}", b.name)));
            false
        }
    });
    if covered.safe_retract_z != after.safe_retract_z {
        let (unit, scale) = if inch { ("in", 1.0 / 25.4) } else { ("mm", 1.0) };
        out.push((
            "Z safe retract".to_owned(),
            format!(
                "{} -> {}",
                fmt_opt(covered.safe_retract_z, unit, scale),
                fmt_opt(after.safe_retract_z, unit, scale),
            ),
        ));
        covered.safe_retract_z = after.safe_retract_z;
    }
}

fn diff_spindle(covered: &mut Machine, after: &Machine, inch: bool, out: &mut Vec<(String, String)>) {
    if covered.spindle_min != after.spindle_min || covered.spindle_max != after.spindle_max {
        out.push((
            "Spindle speed".to_owned(),
            format!("{} -> {}", fmt_spindle_speed(covered), fmt_spindle_speed(after)),
        ));
        covered.spindle_min = after.spindle_min;
        covered.spindle_max = after.spindle_max;
    }
    if covered.spindle_power != after.spindle_power {
        out.push((
            "Spindle power".to_owned(),
            format!("{} -> {}", fmt_opt(covered.spindle_power, "kW", 1.0), fmt_opt(after.spindle_power, "kW", 1.0)),
        ));
        covered.spindle_power = after.spindle_power;
    }
    if covered.spindle_ranges != after.spindle_ranges {
        out.push((
            "Spindle ranges".to_owned(),
            format!("{} -> {}", fmt_ranges(&covered.spindle_ranges), fmt_ranges(&after.spindle_ranges)),
        ));
        covered.spindle_ranges = after.spindle_ranges.clone();
    }
    if covered.rigid_tapping != after.rigid_tapping {
        out.push((
            "Rigid tapping".to_owned(),
            format!("{} -> {}", fmt_bool(covered.rigid_tapping), fmt_bool(after.rigid_tapping)),
        ));
        covered.rigid_tapping = after.rigid_tapping;
    }
    if covered.spindle_orientation != after.spindle_orientation {
        out.push((
            "Spindle orientation".to_owned(),
            format!("{} -> {}", fmt_bool(covered.spindle_orientation), fmt_bool(after.spindle_orientation)),
        ));
        covered.spindle_orientation = after.spindle_orientation;
    }
    if covered.spindles != after.spindles {
        out.push((
            "Spindles".to_owned(),
            format!("{} -> {}", fmt_usize(covered.spindles), fmt_usize(after.spindles)),
        ));
        covered.spindles = after.spindles;
    }
    if covered.spindle_d != after.spindle_d
        || covered.spindle_len != after.spindle_len
        || covered.spindle_nose_only != after.spindle_nose_only
    {
        let (unit, scale) = if inch { ("in", 1.0 / 25.4) } else { ("mm", 1.0) };
        let body = |m: &Machine| {
            let suffix = if m.spindle_nose_only { " (nose only)" } else { "" };
            format!(
                "D {} x L {}{suffix}",
                fmt_opt(m.spindle_d, unit, scale),
                fmt_opt(m.spindle_len, unit, scale),
            )
        };
        out.push(("Spindle body".to_owned(), format!("{} -> {}", body(covered), body(after))));
        covered.spindle_d = after.spindle_d;
        covered.spindle_len = after.spindle_len;
        covered.spindle_nose_only = after.spindle_nose_only;
    }
    if covered.spindle_direction_output != after.spindle_direction_output
        || covered.fine_bore_shift != after.fine_bore_shift
    {
        out.push(("Spindle".to_owned(), "updated".to_owned()));
        covered.spindle_direction_output = after.spindle_direction_output;
        covered.fine_bore_shift = after.fine_bore_shift.clone();
    }
}

fn diff_coolants(covered: &mut Machine, after: &Machine, out: &mut Vec<(String, String)>) {
    if covered.coolants != after.coolants {
        out.push((
            "Coolants".to_owned(),
            format!("{} -> {}", fmt_coolants(&covered.coolants), fmt_coolants(&after.coolants)),
        ));
        covered.coolants = after.coolants.clone();
    }
    if covered.default_coolant != after.default_coolant {
        out.push((
            "Default coolant".to_owned(),
            format!(
                "{} -> {}",
                fmt_default_coolant(covered.default_coolant),
                fmt_default_coolant(after.default_coolant),
            ),
        ));
        covered.default_coolant = after.default_coolant;
    }
}

fn diff_general_and_tooling(covered: &mut Machine, after: &Machine, inch: bool, out: &mut Vec<(String, String)>) {
    if covered.model != after.model {
        out.push(("Model".to_owned(), format!("{} -> {}", fmt_text(&covered.model), fmt_text(&after.model))));
        covered.model = after.model.clone();
    }
    if covered.vendor != after.vendor {
        out.push(("Vendor".to_owned(), format!("{} -> {}", fmt_text(&covered.vendor), fmt_text(&after.vendor))));
        covered.vendor = after.vendor.clone();
    }
    if covered.kind != after.kind {
        out.push((
            "Kind".to_owned(),
            format!("{} -> {}", fmt_str(covered.kind.as_deref()), fmt_str(after.kind.as_deref())),
        ));
        covered.kind = after.kind.clone();
    }
    if covered.units != after.units {
        let unit = |u: Option<&str>| if u == Some("inch") { "inch" } else { "mm" };
        out.push((
            "Length unit".to_owned(),
            format!("{} -> {}", unit(covered.units.as_deref()), unit(after.units.as_deref())),
        ));
        covered.units = after.units.clone();
    }
    if covered.post != after.post {
        out.push((
            "Post".to_owned(),
            format!("{} -> {}", fmt_str(covered.post.as_deref()), fmt_str(after.post.as_deref())),
        ));
        covered.post = after.post.clone();
    }
    let (len_unit, scale) = if inch { ("in", 1.0 / 25.4) } else { ("mm", 1.0) };
    if covered.max_tool_length != after.max_tool_length {
        out.push((
            "Max tool length".to_owned(),
            format!(
                "{} -> {}",
                fmt_opt(covered.max_tool_length, len_unit, scale),
                fmt_opt(after.max_tool_length, len_unit, scale),
            ),
        ));
        covered.max_tool_length = after.max_tool_length;
    }
    if covered.max_tool_diameter != after.max_tool_diameter {
        out.push((
            "Max tool diameter".to_owned(),
            format!(
                "{} -> {}",
                fmt_opt(covered.max_tool_diameter, len_unit, scale),
                fmt_opt(after.max_tool_diameter, len_unit, scale),
            ),
        ));
        covered.max_tool_diameter = after.max_tool_diameter;
    }
    if covered.tool_count != after.tool_count {
        out.push(("Tools".to_owned(), format!("{} -> {}", fmt_usize(covered.tool_count), fmt_usize(after.tool_count))));
        covered.tool_count = after.tool_count;
    }
}

fn fmt_direction(dir: AxisDirection) -> &'static str {
    match dir {
        AxisDirection::Standard => "standard (+1)",
        AxisDirection::Inverted => "inverted (-1)",
    }
}

fn fmt_num(x: f64, scale: f64) -> String {
    let v = ((x * scale) * 10_000.0).round() / 10_000.0;
    let v = if v == 0.0 { 0.0 } else { v };
    format!("{v}")
}

fn fmt_opt(v: Option<f64>, unit: &str, scale: f64) -> String {
    match v {
        Some(x) => format!("{} {unit}", fmt_num(x, scale)),
        None => UNSTATED.to_owned(),
    }
}

fn fmt_range(v: Option<(f64, f64)>, unit: &str, scale: f64) -> String {
    match v {
        Some((lo, hi)) => format!("{} .. {} {unit}", fmt_num(lo, scale), fmt_num(hi, scale)),
        None => UNSTATED.to_owned(),
    }
}

fn fmt_spindle_speed(m: &Machine) -> String {
    match (m.spindle_min, m.spindle_max) {
        (None, None) => UNSTATED.to_owned(),
        (lo, hi) => format!(
            "{} .. {} rpm",
            lo.map_or_else(|| UNSTATED.to_owned(), |x| fmt_num(x, 1.0)),
            hi.map_or_else(|| UNSTATED.to_owned(), |x| fmt_num(x, 1.0)),
        ),
    }
}

fn fmt_ranges(ranges: &[(f64, f64)]) -> String {
    if ranges.is_empty() {
        return UNSTATED.to_owned();
    }
    ranges
        .iter()
        .map(|(lo, hi)| format!("{}..{} rpm", fmt_num(*lo, 1.0), fmt_num(*hi, 1.0)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn fmt_coolants(coolants: &[Coolant]) -> String {
    if coolants.is_empty() {
        return "none".to_owned();
    }
    coolants
        .iter()
        .map(|c| {
            if c.m_code.is_empty() {
                c.name.clone()
            } else {
                format!("{} ({})", c.name, c.m_code)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn fmt_default_coolant(mode: Option<CoolantMode>) -> &'static str {
    mode.map_or(UNSTATED, CoolantMode::label)
}

fn fmt_bool(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "yes",
        Some(false) => "no",
        None => UNSTATED,
    }
}

fn fmt_usize(v: Option<usize>) -> String {
    v.map_or_else(|| UNSTATED.to_owned(), |n| n.to_string())
}

fn fmt_str(v: Option<&str>) -> &str {
    v.filter(|s| !s.is_empty()).unwrap_or(UNSTATED)
}

fn fmt_text(v: &str) -> &str {
    if v.is_empty() { UNSTATED } else { v }
}
