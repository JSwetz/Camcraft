//! Cutter radius compensation (#4785, #6205): `G40` on a Z-only retract or before program end.
//! Provenance: RS-274/NGC (NISTIR 6556 §3.5.16) and ISO 6983 G40 cancel mode.
//! Gate map: covers camcraft_gcode::{comp, comp_offset}.

use camcraft_cl::cl::CompSide;

use crate::cutter_comp::{arc, assert_centre_path, line, moves_between, with_d};
use crate::parse_in_time;

const TOL: f64 = 1e-6;

#[test]
fn g40_z_retract_followed_by_m30_retracts_at_offset_xy_and_ends_cleanly() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect("G40 Z-only retract before M30 must succeed");
    assert_centre_path(&p, 3, 6, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (9.0, 1.0)),
        line(5, (9.0, 1.0), (9.0, 10.0)),
        line(6, (9.0, 10.0), (9.0, 10.0)),
    ]);
    let retract = moves_between(&p, 6, 6);
    assert_eq!(retract.len(), 1);
    assert!((retract[0].1.from.z - 0.0).abs() <= TOL && (retract[0].1.to.z - 25.0).abs() <= TOL);
    let tp = &p.sections[0].toolpath;
    assert!(tp.comps.is_empty(), "program end without an XY cancel records no CompSpan");
    assert!(tp.notes.is_empty(), "no dropped-span note on a clean G40 Z-retract end: {:?}", tp.notes);
}

#[test]
fn g40_z_retract_followed_by_xy_move_retracts_at_offset_xy_then_cancels() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25.
G0 X15. Y15.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect("G40 Z-only retract then XY cancel");
    assert_centre_path(&p, 3, 7, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (9.0, 1.0)),
        line(5, (9.0, 1.0), (9.0, 10.0)),
        line(6, (9.0, 10.0), (9.0, 10.0)),
        line(7, (9.0, 10.0), (15.0, 15.0)),
    ]);
    let retract = moves_between(&p, 6, 6);
    assert_eq!(retract.len(), 1);
    assert!((retract[0].1.from.z - 0.0).abs() <= TOL && (retract[0].1.to.z - 25.0).abs() <= TOL);
    let tp = &p.sections[0].toolpath;
    assert_eq!(tp.comps.len(), 1, "XY cancel after G40 Z retract records one CompSpan");
    assert_eq!((tp.comps[0].side, tp.comps[0].radius), (CompSide::Left, 1.0));
    assert!(tp.comps[0].is_sane(&tp.moves));
    assert!(tp.notes.is_empty(), "unexpected notes: {:?}", tp.notes);
}

#[test]
fn g40_z_retract_followed_by_arc_is_refused_by_line() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25.
G3 X15. Y15. I0. J5.
M30";
    let err = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect_err("arc cancel after G40 Z retract must be refused");
    assert_eq!(err.line(), 7, "{err}");
}

#[test]
fn g40_z_retract_same_block_m30_retracts_at_offset_xy() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25. M30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect("same-block G40 Z retract + M30 must succeed");
    assert_centre_path(&p, 3, 6, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (9.0, 1.0)),
        line(5, (9.0, 1.0), (9.0, 10.0)),
        line(6, (9.0, 10.0), (9.0, 10.0)),
    ]);
    let retract = moves_between(&p, 6, 6);
    assert_eq!(retract.len(), 1);
    assert!((retract[0].1.from.z - 0.0).abs() <= TOL && (retract[0].1.to.z - 25.0).abs() <= TOL);
    let tp = &p.sections[0].toolpath;
    assert!(tp.comps.is_empty(), "same-block G40 Z retract + M30 records no CompSpan");
    assert!(tp.notes.is_empty(), "no dropped-span note: {:?}", tp.notes);
}

#[test]
fn g40_z_retract_followed_by_m2_or_eof_retracts_at_offset_xy() {
    let body = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25.";
    for nc in [format!("{body}\nM2"), body.to_string()] {
        let p = parse_in_time(&nc, &with_d(&[(1, 1.0)])).expect("G40 Z-only retract before M2/EOF");
        assert_centre_path(&p, 3, 6, &[
            line(3, (0.0, -5.0), (0.0, 1.0)),
            line(4, (0.0, 1.0), (9.0, 1.0)),
            line(5, (9.0, 1.0), (9.0, 10.0)),
            line(6, (9.0, 10.0), (9.0, 10.0)),
        ]);
        let retract = moves_between(&p, 6, 6);
        assert_eq!(retract.len(), 1);
        assert!((retract[0].1.from.z - 0.0).abs() <= TOL && (retract[0].1.to.z - 25.0).abs() <= TOL);
        let tp = &p.sections[0].toolpath;
        assert!(tp.comps.is_empty(), "G40 Z retract before M2/EOF records no CompSpan");
        assert!(tp.notes.is_empty(), "no dropped-span note: {:?}", tp.notes);
    }
}

#[test]
fn g40_alone_and_arc_tail_before_program_end_emit_no_span_or_note() {
    let g40_alone = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G40
M30";
    let p1 = parse_in_time(g40_alone, &with_d(&[(1, 1.0)])).expect("G40 alone before M30");
    assert_centre_path(&p1, 3, 4, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (10.0, 1.0)),
    ]);
    let tp1 = &p1.sections[0].toolpath;
    assert!(tp1.comps.is_empty());
    assert!(tp1.notes.is_empty(), "unexpected notes: {:?}", tp1.notes);

    let arc_tail = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G2 X10. Y10. I10. J0.
G40
M30";
    let p2 = parse_in_time(arc_tail, &with_d(&[(1, 1.0)])).expect("arc contour then G40 before M30");
    assert_centre_path(&p2, 3, 4, &[
        line(3, (0.0, -5.0), (-1.0, 0.0)),
        arc(4, (-1.0, 0.0), (10.0, 11.0), (10.0, 0.0), false),
    ]);
    let tp2 = &p2.sections[0].toolpath;
    assert!(tp2.comps.is_empty());
    assert!(tp2.notes.is_empty(), "unexpected notes: {:?}", tp2.notes);
}

#[test]
fn g40_xy_cancel_same_block_m30_records_cancel_move_in_span() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 X15. Y15. M30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect("same-block G40 XY + M30");
    assert_centre_path(&p, 3, 6, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (9.0, 1.0)),
        line(5, (9.0, 1.0), (9.0, 10.0)),
        line(6, (9.0, 10.0), (15.0, 15.0)),
    ]);
    let tp = &p.sections[0].toolpath;
    assert_eq!(tp.comps.len(), 1, "same-block G40 XY + M30 records one CompSpan");
    assert_eq!((tp.comps[0].side, tp.comps[0].radius), (CompSide::Left, 1.0));
    assert!(tp.comps[0].is_sane(&tp.moves));
    assert!(tp.notes.is_empty(), "unexpected notes: {:?}", tp.notes);
}
