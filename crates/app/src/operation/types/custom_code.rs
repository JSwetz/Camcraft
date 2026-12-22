//! The Custom Code operation's stored parameters (#7216): user-authored
//! verbatim NC lines, an optional comment, and an explicit risk-acceptance flag
//! for tracked-state words.
//!
//! Provenance: original domain model for issue #7216.

use crate::post::custom_code;

/// Stored parameters for a Custom Code operation (#7216).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomCodeOp {
    /// Multi-line user G-code / M-code text.
    pub code: String,
    /// Optional operator comment written before the lines (empty emits none).
    pub comment: String,
    /// Explicit acknowledgement allowing motion or modal words that change
    /// machine state tracked by the post (default `false`).
    pub accept_risk: bool,
}

impl CustomCodeOp {
    /// Structural sanity (no world): printable ASCII/tab only, balanced parens.
    /// Tracked-state word refusal (when `!accept_risk`) is enforced at
    /// generation, verification, and posting so the user can author/toggle the
    /// flag and see the diagnostic clearly.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.refusal().is_none()
    }

    /// Unconditional structural refusal (disallowed control characters or
    /// unclosed parenthesized comments).
    #[must_use]
    pub fn refusal(&self) -> Option<String> {
        custom_code::structural_refusal(&self.code, &self.comment)
    }

    /// Number of non-empty lines that will be written.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.code
            .split('\n')
            .filter(|l| !l.strip_suffix('\r').unwrap_or(l).trim().is_empty())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_camera_lines_are_sane() {
        assert!(CustomCodeOp::default().is_sane());
        let cam = CustomCodeOp {
            code: "M301\n(start video)".into(),
            comment: "Camera on".into(),
            accept_risk: false,
        };
        assert!(cam.is_sane());
        assert_eq!(cam.line_count(), 2);
    }

    #[test]
    fn control_chars_and_unclosed_comment_are_refused() {
        let bad = CustomCodeOp {
            code: "M301 (unclosed".into(),
            comment: String::new(),
            accept_risk: true,
        };
        assert!(!bad.is_sane());
        let bad_comment = CustomCodeOp {
            code: "M301".into(),
            comment: "bad\u{0007}".into(),
            accept_risk: false,
        };
        assert!(!bad_comment.is_sane());
    }
}
