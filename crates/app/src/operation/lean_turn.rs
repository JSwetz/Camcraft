//! #9463: classify whether the setup's mounted machine is known to turn a
//! leaning move along the canonical `Ry(B)·Rx(A)·Z` letters as they are.
//!
//! Only two machine configurations qualify:
//! - an A/B table where B rides on A (`TiltNest::Letters`, positive +X/+Y
//!   axes, `turns_part == Some(true)` on both, RTCP not disabled, and no
//!   other rotaries);
//! - a lone A rotary along X turning the work (`turns_part == Some(true)`,
//!   RTCP not disabled, and no other rotaries).
//!
//! Every other machine (no mounted machine, tilt heads, A/C or A/B-on-Z
//! trunnions, unstated nest or `turns_part`, `rtcp: false`, 3+ rotaries)
//! returns [`LeanTurnPath::Unknown`], failing closed on turning moves.
//!
//! Provenance: our own classification from `Machine` / `AxisLimits` (`cl::tilt_chain` rules); no vendor material consulted.

use crate::machine::{AxisLimits, Machine};
use crate::verify::LeanTurnPath;

/// True when `a`'s stated `axis` vector lies along coordinate `k` (0 = X,
/// 1 = Y) within the post-engine `0.998` squared-length bound, and if
/// `require_positive` is true, points along the positive axis.
fn axis_along(a: &AxisLimits, k: usize, require_positive: bool) -> bool {
    let Some(d) = a.axis else { return false };
    let n2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    n2.is_finite()
        && n2 > 0.0
        && d[k] * d[k] >= 0.998 * n2
        && (!require_positive || d[k] > 0.0)
}

/// Classify `m` into the turning-path rule `LeanSolid` may trust.
pub(super) fn lean_turn_path_of(m: Option<&Machine>) -> LeanTurnPath {
    let Some(m) = m else {
        return LeanTurnPath::Unknown;
    };
    if m.controller_rtcp == Some(false) {
        return LeanTurnPath::Unknown;
    }
    let rotaries = m.rotary_axes();
    match rotaries.as_slice() {
        [a] => {
            if a.name.eq_ignore_ascii_case("A")
                && a.turns_part == Some(true)
                && axis_along(a, 0, false)
            {
                LeanTurnPath::LoneATable
            } else {
                LeanTurnPath::Unknown
            }
        }
        [r0, r1] => {
            let (a, b) = if r0.name.eq_ignore_ascii_case("A") && r1.name.eq_ignore_ascii_case("B") {
                (*r0, *r1)
            } else if r1.name.eq_ignore_ascii_case("A") && r0.name.eq_ignore_ascii_case("B") {
                (*r1, *r0)
            } else {
                return LeanTurnPath::Unknown;
            };
            if a.turns_part == Some(true)
                && b.turns_part == Some(true)
                && b.parent.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("A"))
                && axis_along(a, 0, true)
                && axis_along(b, 1, true)
            {
                LeanTurnPath::AbTableLetters
            } else {
                LeanTurnPath::Unknown
            }
        }
        _ => LeanTurnPath::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::lean_turn_path_of;
    use crate::machine::{AxisLimits, Machine, parse_mch};
    use crate::verify::LeanTurnPath;

    fn read_mch(rel: &str) -> Machine {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{rel}: {e}"));
        parse_mch(&text).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    #[test]
    fn classifies_shipped_machines_fail_closed() {
        assert_eq!(lean_turn_path_of(None), LeanTurnPath::Unknown, "no machine");
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("assets/machines/3axis-vmc.mch"))),
            LeanTurnPath::Unknown,
            "3-axis mill"
        );
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("assets/machines/tilthead.mch"))),
            LeanTurnPath::Unknown,
            "A-carries-B tilt head must fail closed"
        );
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("assets/machines/ac-trunnion-mach4.mch"))),
            LeanTurnPath::Unknown,
            "A/C trunnion must fail closed"
        );
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("docs/tester-kits/haas-classic-tr210-airtest/haas-vf5-tr210-classic.mch"))),
            LeanTurnPath::Unknown,
            "Haas TR210 A/B-on-Z trunnion must fail closed"
        );
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("assets/machines/horizontal-ab-5axis-g550style.mch"))),
            LeanTurnPath::AbTableLetters,
            "horizontal A/B table with B on A"
        );
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("assets/machines/tormach-770mx-microarc4.mch"))),
            LeanTurnPath::LoneATable,
            "lone A along +X"
        );
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("assets/machines/tormach-770mx-microarc4-right.mch"))),
            LeanTurnPath::LoneATable,
            "lone A along -X"
        );
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("assets/machines/haas-vf2-hrt210.mch"))),
            LeanTurnPath::LoneATable,
            "Haas HRT210 lone A"
        );
        assert_eq!(
            lean_turn_path_of(Some(&read_mch("assets/machines/linuxcnc-4axis.mch"))),
            LeanTurnPath::Unknown,
            "rtcp: false lone A must fail closed on simultaneous turns"
        );
    }

    #[test]
    fn rejects_unstated_reversed_or_three_rotary_ab_tables() {
        let ab = read_mch("assets/machines/horizontal-ab-5axis-g550style.mch");
        let mut rtcp_off = ab.clone();
        rtcp_off.controller_rtcp = Some(false);
        assert_eq!(lean_turn_path_of(Some(&rtcp_off)), LeanTurnPath::Unknown);

        let mut neg_b = ab.clone();
        neg_b.axes.iter_mut().find(|a| a.name == "B").expect("B").axis = Some([0.0, -1.0, 0.0]);
        assert_eq!(lean_turn_path_of(Some(&neg_b)), LeanTurnPath::Unknown);

        let mut unstated = ab.clone();
        unstated.axes.iter_mut().find(|a| a.name == "B").expect("B").parent = None;
        assert_eq!(lean_turn_path_of(Some(&unstated)), LeanTurnPath::Unknown);

        let mut three = ab;
        three.axes.push(AxisLimits {
            name: "C".into(),
            rotary: true,
            axis: Some([0.0, 0.0, 1.0]),
            turns_part: Some(true),
            ..Default::default()
        });
        assert_eq!(lean_turn_path_of(Some(&three)), LeanTurnPath::Unknown);
    }
}
