//! #9377: each kind of operation and of tool is on one side of the list. The two matches have no arm for "each other", so a new kind does
//! not compile here until its author reads the list.
//! Provenance: our own rules, by the shape of each cut.

use super::*;
use crate::operation::{KindInfo, OpType, seed_params};

fn side_of(kind: OpType) -> Reading {
    use OpType as T;
    match kind {
        T::Face | T::Contour | T::Pocket | T::Slot | T::Trace | T::Adaptive2D | T::Offset2D | T::Engrave | T::Chamfer2D | T::Circular
        | T::Drill | T::Bore | T::Pocket3D | T::Finish3D | T::Deburr | T::TrochoidalSlot | T::VCarve => Reading::Columns,
        // The groove of a thread is wider than its core, and a head under a roof is wider than its neck.
        T::Thread | T::SlotUndercut => Reading::Reach,
        // The tool leans.
        T::Contour5D | T::Parallel5D | T::Swarf | T::AdvancedSwarf | T::MultiAxisRough | T::Flow5D | T::MultiAxisContour | T::MultiAxisDeburr => Reading::Reach,
        // The work turns.
        T::RotaryContour | T::RotaryParallel | T::RotaryOffset | T::RotaryFlow | T::RotaryGuided => Reading::None,
        T::Facing | T::ProfileRough | T::ProfileFinish | T::GrooveRough | T::GrooveFinish | T::Part | T::Threading | T::Chamfering
        | T::TaperTurning | T::MultiPassTurning | T::FormTurning | T::BoringTurning => Reading::None,
        // No milling tool cuts.
        T::Probe | T::PlasmaProfile | T::WireContour | T::SinkerBurn | T::SinkerSideBurn | T::WaterjetProfile | T::LaserProfile | T::CenterPunch => Reading::None,
    }
}

#[test]
fn each_kind_of_operation_is_on_its_side() {
    for info in KindInfo::ALL {
        assert_eq!(of_kind(&seed_params(info.ty.ordinal())), side_of(info.ty), "{}", info.label);
    }
}

/// With one rotary axis the machine can turn the work for this kind.
#[test]
fn a_deburr_about_one_axis_is_no_proof() {
    let mut deburr = seed_params(OpType::MultiAxisDeburr.ordinal());
    if let OpParams::MultiAxisDeburr { axis_mode, .. } = &mut deburr {
        *axis_mode = DeburrAxisMode::Axis4;
    }
    assert_eq!(of_kind(&deburr), Reading::None);
}

fn side_of_tool(kind: ToolKind) -> Reading {
    use ToolKind as K;
    match kind {
        K::EndMill | K::BallNose | K::BullNose | K::Drill | K::SpotDrill | K::Taper => Reading::Columns,
        // Wider than its neck; a point or a form that is not read; a front that the columns leave out; a thread; a bar that moves off its axis.
        K::TSlot | K::Keyseat | K::Dovetail | K::Lollipop | K::CenterDrill | K::FormMill | K::Reamer | K::Counterbore | K::Tap
        | K::ThreadMill | K::ThreadMillSingle | K::Bore => Reading::Reach,
        K::Turning | K::Groove | K::Thread | K::Form | K::Probe | K::Torch | K::Waterjet | K::Laser | K::Electrode | K::Wire => Reading::None,
    }
}

#[test]
fn each_kind_of_tool_is_on_its_side() {
    use ToolKind as K;
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    for kind in [
        K::EndMill, K::BallNose, K::BullNose, K::Drill, K::Tap, K::Bore, K::Turning, K::Groove, K::Thread, K::Form, K::Taper, K::Probe,
        K::Torch, K::Waterjet, K::Laser, K::Electrode, K::ThreadMill, K::ThreadMillSingle, K::Wire, K::TSlot, K::Keyseat, K::Dovetail,
        K::Lollipop, K::FormMill, K::Reamer, K::Counterbore, K::SpotDrill, K::CenterDrill,
    ] {
        assert_eq!(of_tool(&Tool { kind, ..mill.clone() }), side_of_tool(kind), "{kind:?}");
    }
    let ball = Tool { kind: K::Taper, tip_form: camcraft_tools::taper::TaperTip::Ball, ..mill };
    assert_eq!(of_tool(&ball), Reading::Reach, "a taper with a ball tip");
}
