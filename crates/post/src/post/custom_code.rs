//! User-authored Custom code operation validation, stream record, and emission (#7216).
//!
//! Provenance: RS-274 / ISO 6983 tracked machine-state words; original clean-room implementation.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::js::Script;
use super::PostError;

/// Stream record for a Custom code operation (#7216): verbatim NC lines emitted
/// without a tool change, spindle change, coolant change, or section preamble.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomCodeRec {
    pub op_name: String,
    pub code: String,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub accept_risk: bool,
}

impl CustomCodeRec {
    #[must_use]
    pub fn label(&self) -> String {
        format!("custom code {}", self.op_name)
    }

    /// Single-line `.cnc` serialization (`CUSTOM <json>\n`).
    #[must_use]
    pub fn line(&self) -> String {
        let payload = serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned());
        format!("CUSTOM {payload}\n")
    }

    /// Parse the payload after `CUSTOM `.
    pub fn parse(words: &str) -> Result<Self, String> {
        serde_json::from_str(words.trim()).map_err(|e| format!("CUSTOM: {e}"))
    }
}

/// Validated custom code lines and any tracked-state words found in them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomCodeCheck {
    /// Non-empty trimmed lines to emit verbatim.
    pub lines: Vec<String>,
    /// Distinct tracked-state words detected across all lines (in order of first appearance).
    pub tracked_words: Vec<String>,
}

/// Inspect `code` for structural errors (unconditional refusal) and tracked-state
/// words (refused unless `accept_risk` is true).
pub fn validate(code: &str, accept_risk: bool, op_name: &str) -> Result<CustomCodeCheck, String> {
    let mut lines = Vec::new();
    let mut tracked_words: Vec<String> = Vec::new();
    let mut first_violation: Option<(usize, Vec<String>)> = None;

    for (idx, raw) in code.split('\n').enumerate() {
        let line_no = idx + 1;
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(ch) = line.chars().find(|&c| !((0x20..=0x7E).contains(&(c as u32)) || c == '\t')) {
            return Err(format!(
                "Custom code '{op_name}' refuses line {line_no}: control or non-ASCII character U+{:04X} is not allowed",
                ch as u32
            ));
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let stripped = strip_comments(trimmed, op_name, line_no)?;
        let words = find_tracked_words(&stripped);
        if !words.is_empty() {
            if first_violation.is_none() {
                first_violation = Some((line_no, words.clone()));
            }
            for w in words {
                if !tracked_words.contains(&w) {
                    tracked_words.push(w);
                }
            }
        }
        lines.push(trimmed.to_owned());
    }

    if !accept_risk
        && let Some((line_no, words)) = first_violation
    {
        return Err(format!(
            "Custom code '{op_name}' refuses line {line_no}: tracked-state word(s) {} change machine state the post tracks (remove them or enable 'I accept the risk')",
            words.join(", ")
        ));
    }

    Ok(CustomCodeCheck { lines, tracked_words })
}

/// Check only unconditional structural validity (ASCII/tab characters, balanced parens).
#[must_use]
pub fn structural_refusal(code: &str, comment: &str) -> Option<String> {
    if let Some(ch) = comment.chars().find(|&c| !((0x20..=0x7E).contains(&(c as u32)) || c == '\t')) {
        return Some(format!(
            "Custom Code comment contains disallowed character U+{:04X}",
            ch as u32
        ));
    }
    validate(code, true, "Custom Code").err()
}

/// Emit a [`CustomCodeRec`] through the post script without touching tracked post state.
pub(super) fn emit(script: &mut Script, rec: &CustomCodeRec) -> Result<(), PostError> {
    let check = validate(&rec.code, rec.accept_risk, &rec.op_name).map_err(PostError::Refused)?;
    let comment = rec.comment.trim();
    if !comment.is_empty() {
        script.call("onComment", &json!(comment).to_string())?;
    }
    for line in &check.lines {
        script.call("onCustomCode", &json!(line).to_string())?;
    }
    Ok(())
}

/// Strip `( ... )` and `; ...` comments from a single ASCII line, refusing
/// unclosed `(` comments and unbalanced `[` / `]` expressions.
fn strip_comments(line: &str, op_name: &str, line_no: usize) -> Result<String, String> {
    let mut out = String::with_capacity(line.len());
    let mut in_paren = false;
    let mut bracket_depth = 0usize;
    for ch in line.chars() {
        if in_paren {
            if ch == ')' {
                in_paren = false;
                out.push(' ');
            }
        } else if ch == '(' {
            in_paren = true;
        } else if ch == ';' {
            break;
        } else {
            if ch == '[' {
                bracket_depth += 1;
            } else if ch == ']' {
                if bracket_depth == 0 {
                    return Err(format!(
                        "Custom code '{op_name}' refuses line {line_no}: unmatched ']' expression"
                    ));
                }
                bracket_depth -= 1;
            }
            out.push(ch);
        }
    }
    if in_paren {
        return Err(format!(
            "Custom code '{op_name}' refuses line {line_no}: unclosed '(' comment"
        ));
    }
    if bracket_depth != 0 {
        return Err(format!(
            "Custom code '{op_name}' refuses line {line_no}: unclosed '[' expression"
        ));
    }
    Ok(out)
}

/// Scan comment-stripped RS-274 text for words that change tracked machine state.
fn find_tracked_words(code: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut i = 0usize;
    let mut found = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        if !b.is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let letter = b.to_ascii_uppercase() as char;
        i += 1;
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        let start = i;
        // Consume optional sign and optional whitespace before dynamic expr or number.
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                i += 1;
            }
        }
        let dynamic = i < bytes.len() && (bytes[i] == b'#' || bytes[i] == b'[');
        if dynamic {
            let mut depth = 0usize;
            while i < bytes.len() {
                let c = bytes[i];
                if c == b'[' {
                    depth += 1;
                } else if c == b']' && depth > 0 {
                    depth -= 1;
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                    continue;
                } else if depth == 0 && (c.is_ascii_whitespace() || c.is_ascii_alphabetic()) {
                    break;
                }
                i += 1;
            }
            let raw = &code[start..i];
            if matches!(letter, 'X' | 'Y' | 'Z' | 'A' | 'B' | 'C' | 'T' | 'S' | 'G' | 'M') {
                push_unique(&mut found, format!("{letter}{raw}"));
            }
            continue;
        }

        // Parse numeric literal (digits, optional dot, digits).
        let num_start = i;
        let mut saw_digit = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            saw_digit = true;
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                saw_digit = true;
                i += 1;
            }
        }
        let num_str = if saw_digit { &code[start..i] } else { "" };
        if !saw_digit {
            i = num_start;
        }

        if matches!(letter, 'X' | 'Y' | 'Z' | 'A' | 'B' | 'C' | 'T' | 'S') {
            push_unique(&mut found, format!("{letter}{num_str}"));
            continue;
        }

        if let Ok(val) = num_str.parse::<f64>()
            && is_tracked_gm(letter, val)
        {
            push_unique(&mut found, format!("{letter}{num_str}"));
        }
    }
    found
}

fn push_unique(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn is_tracked_gm(letter: char, val: f64) -> bool {
    if !val.is_finite() || val < 0.0 {
        return false;
    }
    let whole = val.trunc() as u32;
    let is_int = (val - f64::from(whole)).abs() < 1e-9;
    match letter {
        'G' => {
            if is_int && matches!(whole, 0..=3 | 17..=19 | 20 | 21 | 49 | 53) {
                return true;
            }
            // G28/G28.1, G30/G30.1, G43/G43.x, G54-G59/G54.1/G59.x, G90-G92/G92.x
            matches!(whole, 28 | 30 | 43 | 54..=59 | 90 | 91 | 92)
        }
        'M' => is_int && matches!(whole, 3 | 4 | 5 | 6 | 13 | 14 | 61 | 72 | 73),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_camera_and_accessory_codes_pass_by_default() {
        let check = validate(
            "M301\nG4 P0.5\n(G0 X10 T1 M6 S1000 M3)\nM303 ; X10 Y20 G54\nM302",
            false,
            "Camera",
        )
        .expect("safe lines pass");
        assert!(check.tracked_words.is_empty());
        assert_eq!(check.lines.len(), 5);
    }

    #[test]
    fn tracked_words_refused_by_default_and_allowed_when_risk_accepted() {
        for sample in [
            "G0 X10", "G00X10", "G1 Z-1", "g01z-1", "G2 X5 Y5 I2 J0", "G3 X0 Y0 I-2 J0",
            "X10", "Y-5", "Z0", "A90", "B0", "C180",
            "G17", "G18", "G19", "G20", "G21", "G28", "G30", "G53",
            "G43 H1", "G43.1", "G49",
            "G54", "G54.1 P1", "G55", "G59", "G59.3",
            "G90", "G91", "T2", "M6", "M06", "S1000", "M3", "M03S1000", "M4", "M04", "M5", "M05",
            "N10G0X5", "(foo ; bar) G1 Z-1", "G#1", "M[3]", "M61 Q1", "M72", "M73",
            "G+#1", "G+[0]", "G-[#1]", "M+[3]", "M+#1", "G28.1", "G30.1", "G92", "G92.1", "G92.2", "G92.3",
        ] {
            let err = validate(sample, false, "Custom 1")
                .expect_err(&format!("'{sample}' must be refused by default"));
            assert!(err.contains("Custom code 'Custom 1' refuses"), "{sample}: {err}");

            let ok = validate(sample, true, "Custom 1")
                .unwrap_or_else(|e| panic!("'{sample}' must pass with accept_risk: {e}"));
            assert!(!ok.tracked_words.is_empty(), "{sample} must report tracked words");
        }
    }

    #[test]
    fn control_chars_and_unclosed_parens_refused_even_with_accept_risk() {
        for bad in [
            "M301 (unclosed", "M301\rM302", "M301\u{2028}G0 X0", "M301\0",
            "P[1 G0 X10", "M301 [unclosed", "M301 ]",
        ] {
            assert!(validate(bad, true, "Bad").is_err(), "{bad:?} must refuse");
        }
    }

    #[test]
    fn record_round_trips_through_single_line_cnc() {
        let rec = CustomCodeRec {
            op_name: "Camera start".into(),
            code: "M301\n(start)".into(),
            comment: "Begin recording".into(),
            accept_risk: false,
        };
        let line = rec.line();
        assert_eq!(line.lines().count(), 1);
        let payload = line.strip_prefix("CUSTOM ").expect("CUSTOM prefix");
        let back = CustomCodeRec::parse(payload).expect("parse");
        assert_eq!(back, rec);
    }
}
