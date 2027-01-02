//! #3325: the edges of the flat Circular's way to its exit point: the exit
//! ray opposite the start ray, at each turn of the work frame; rings as small
//! as an arc can post; and a lead-out of nearly a stepover from the wall ring.
//!
//! Provenance: our own tests over polar angle about a centre and standard
//! circular interpolation (RS-274 G2/G3); no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (circular, circular_picks,
//! circular_turn, circular_flat, circular_exit).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{CircularParams, CircularPicks, GenError, Lead, PassStart, circular_picked};
use camcraft_motion::verify::verify_crossed_pairs;

const C: Point2 = Point2 { x: 5.0, y: -3.0 };
/// One step of the seats, degrees.
const STEP: f64 = 360.0 / 512.0;

fn region() -> Region {
    let sq = |x, y| Point2::new(C.x + x, C.y + y);
    Region::new(vec![Loop::new(vec![sq(-12.0, -12.0), sq(12.0, -12.0), sq(12.0, 12.0), sq(-12.0, 12.0)]).unwrap()]).unwrap()
}

/// A 6 mm cutter whose wall ring has the radius `rc`, one 2 mm level, Inside
/// first.
fn params(rc: f64, climb: bool) -> CircularParams {
    CircularParams {
        pass_start: PassStart::Inside,
        links: camcraft_motion::links::Links::PLANAR,
        center: C,
        radius: rc + 3.0,
        vault: false,
        bottom_z: -2.0,
        top_z: 0.0,
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        stepover: 2.0,
        stepdown: 2.0,
        clearance_z: 5.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
    }
}

/// One ring with a helix that winds against the cut: it stands beside the
/// start ray, and a link arc joins it to the ring.
fn against(rho: f64, helix: f64, climb: bool) -> CircularParams {
    let mut p = params(rho, climb);
    (p.entry, p.helix_radius) = (Entry3D::Helix, helix);
    p.links.approach.helix_cw = climb;
    p
}

fn at(deg: f64, rho: f64) -> Point2 {
    let t = deg.to_radians();
    Point2::new(C.x + rho * t.cos(), C.y + rho * t.sin())
}

/// The path from the start ray to the exit ray (degrees).
fn way(p: &CircularParams, from: f64, to: f64) -> Result<Toolpath, GenError> {
    let on = |deg| Some(at(deg, 0.5 * p.radius));
    circular_picked(&region(), p, &CircularPicks { start: on(from), exit: on(to), z_unread: false })
}

fn off(x: f64, y: f64) -> f64 {
    (x - C.x).hypot(y - C.y)
}

/// The path turned by `deg` about the centre, as a turned work frame does.
fn turned(t: &Toolpath, deg: f64) -> Toolpath {
    let (s, c) = deg.to_radians().sin_cos();
    let turn = |x: &mut f64, y: &mut f64| {
        let (dx, dy) = (*x - C.x, *y - C.y);
        (*x, *y) = (C.x + c * dx - s * dy, C.y + s * dx + c * dy);
    };
    let mut out = t.clone();
    for m in &mut out.moves {
        turn(&mut m.from.x, &mut m.from.y);
        turn(&mut m.to.x, &mut m.to.y);
        if let Some(a) = &mut m.arc {
            turn(&mut a.center.x, &mut a.center.y);
        }
    }
    out
}

fn last_feed(t: &Toolpath) -> Point2 {
    let m = t.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).expect("a feed");
    Point2::new(m.to.x, m.to.y)
}

/// The words of a path: each move's kind, and for an arc its way and if it is
/// a cut of a ring.
fn shape(t: &Toolpath) -> Vec<(MoveKind, Option<(bool, bool)>)> {
    t.moves.iter().map(|m| (m.kind, m.arc.map(|a| (a.ccw, off(a.center.x, a.center.y) < 1e-5)))).collect()
}

/// The exit ray opposite the start ray: the line over the middle went through
/// the end of the helix, and the last bit of a number decided if the law saw a
/// crossing. 320 pairs, and each in turned work frames: one answer.
#[test]
fn the_opposite_ray_has_one_answer_at_each_turn_of_the_frame() {
    let (mut pairs, mut bad) = (0, Vec::new());
    for (rho, helix) in [(1.5, 0.5), (1.9, 0.6), (1.2, 0.4), (1.0, 0.3), (0.8, 0.25)] {
        for climb in [true, false] {
            let p = against(rho, helix, climb);
            let mut first: Option<Vec<_>> = None;
            for k in 0..32 {
                let from = f64::from(16 * k) * STEP;
                pairs += 1;
                for yaw in [0.0, 90.0, 33.0, -45.0, 121.7] {
                    let what = format!("rho {rho} helix {helix} climb {climb} from {from} yaw {yaw}");
                    let t = match way(&p, from - yaw, from - yaw + 180.0) {
                        Ok(t) => turned(&t, yaw),
                        Err(e) => {
                            bad.push(format!("{what}: {e}"));
                            continue;
                        }
                    };
                    if !verify_crossed_pairs(&t, 0.01).is_empty() {
                        bad.push(format!("{what}: crosses"));
                    }
                    let end = last_feed(&t);
                    let want = at(from + 180.0, rho);
                    assert!((end.x - want.x).hypot(end.y - want.y) <= rho * STEP.to_radians(), "{what}: ends at {end:?}");
                    let words = shape(&t);
                    if *first.get_or_insert_with(|| words.clone()) != words {
                        bad.push(format!("{what}: another path"));
                    }
                }
            }
        }
    }
    assert_eq!(pairs, 320);
    assert!(bad.is_empty(), "{} of {} jobs:\n{}", bad.len(), 5 * pairs, bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

/// The same bow with each other way down: none of them crosses it, in no
/// turned frame.
#[test]
fn the_opposite_ray_is_reached_with_each_entry() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp] {
        for climb in [true, false] {
            for helix in [0.3, 0.9] {
                let mut p = against(1.5, helix, climb);
                p.entry = entry;
                // The helix winds the way of the cut.
                p.links.approach.helix_cw = !climb;
                for k in 0..32 {
                    let from = f64::from(16 * k) * STEP;
                    for yaw in [0.0, 33.0] {
                        let what = format!("{entry:?} helix {helix} climb {climb} from {from} yaw {yaw}");
                        let t = way(&p, from - yaw, from - yaw + 180.0).unwrap_or_else(|e| panic!("{what}: {e}"));
                        assert!(verify_crossed_pairs(&turned(&t, yaw), 0.01).is_empty(), "{what}: crosses");
                        assert!(t.moves.iter().all(|m| m.kind == MoveKind::Rapid || off(m.to.x, m.to.y) <= 1.5 + 1e-6), "{what}");
                    }
                }
            }
        }
    }
}

/// Two rings: the link to the wall ring can cross the way down of the level
/// (the arc of a helix about the centre, the feed of a plunge). The tool then
/// does not lift and go down beside uncut stock on the wall, also where the
/// stock is thinner than the core of the cutter: the exit point is refused by
/// name.
#[test]
fn a_link_that_crosses_the_way_down_never_plunges_on_the_wall() {
    let (mut made, mut refused) = (0, 0);
    for (rc, stepover, lead) in [(3.0, 2.0, None), (2.5, 1.4, None), (7.0, 1.4, Some(1.38))] {
        for entry in [Entry3D::Helix, Entry3D::Plunge] {
            for climb in [true, false] {
                let mut p = params(rc, climb);
                (p.stepover, p.entry, p.helix_radius) = (stepover, entry, 2.5);
                p.links.approach.helix_cw = !climb;
                p.links.approach.lead_out = lead.map(|length| Lead::Perpendicular { length });
                for k in 0..128 {
                    let to = f64::from(4 * k) * STEP;
                    let what = format!("rc {rc} {entry:?} climb {climb} to {to}");
                    match way(&p, 0.0, to) {
                        Ok(t) => {
                            assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "{what}: crosses");
                            assert_eq!(downs_on_the_wall(&t, rc), 0, "{what}: a plunge on the wall");
                            made += 1;
                        }
                        Err(e) => {
                            assert!(e.to_string().contains("the exit point ("), "{what}: {e}");
                            refused += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(made > 0 && refused > 0, "made {made}, refused {refused}");
}

/// Outside first the last ring is the inner one, not the wall. Where the link
/// crosses the way down, the tool lifts and goes down there as it did at the
/// first ring: no exit ray is lost.
#[test]
fn outside_first_each_exit_ray_of_two_rings_is_made() {
    for climb in [true, false] {
        let mut p = params(3.0, climb);
        p.pass_start = PassStart::Outside;
        for k in 0..128 {
            let to = f64::from(4 * k) * STEP;
            let t = way(&p, 0.0, to).unwrap_or_else(|e| panic!("climb {climb} to {to}: {e}"));
            assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "climb {climb} to {to}: crosses");
        }
    }
}

/// A circle of one ring has little room for a lead-out: some rays are
/// refused. The words then ask for a shorter one, not for one shorter than a
/// stepover that it is already shorter than.
#[test]
fn the_words_of_a_refusal_fit_the_lead_out() {
    let mut refused = 0;
    let mut p = params(1.5, true);
    p.links.approach.lead_out = Some(Lead::Perpendicular { length: 0.9 });
    for e in 1..64 {
        match way(&p, 45.0, f64::from(8 * e) * STEP) {
            Ok(t) => assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "{e}"),
            Err(why) => {
                let why = why.to_string();
                assert!(why.contains("the exit point (") && why.contains("make the lead-out shorter, or"), "{why}");
                refused += 1;
            }
        }
    }
    assert!(refused > 0, "the fixture reaches the refusal");
}

/// Each exit ray of a ring so small that a step of the seats is shorter than
/// the shortest arc that posts (0.01 mm): the path is made, no feeds cross,
/// and no arc is shorter than that.
#[test]
fn the_exit_rays_of_a_tiny_ring_have_no_short_arc_and_no_crossing() {
    let mut bad = Vec::new();
    for (rho, helix) in [(0.4, 0.1), (0.2, 0.05), (0.1, 0.03), (0.05, 0.015), (0.012, 0.006), (0.006, 0.006)] {
        for climb in [true, false] {
            for plunge in [true, false] {
                let mut p = against(rho, helix, climb);
                if plunge {
                    p.entry = Entry3D::Plunge;
                }
                // Without the points: a ring with no room for its helix is no case here.
                if circular_picked(&region(), &p, &CircularPicks::default()).is_err() {
                    continue;
                }
                for d in 1..512 {
                    let what = format!("rho {rho} climb {climb} plunge {plunge} step {d}");
                    let t = match way(&p, 45.0, 45.0 + f64::from(d) * STEP) {
                        Ok(t) => t,
                        Err(e) => {
                            bad.push(format!("{what}: {e}"));
                            continue;
                        }
                    };
                    if !verify_crossed_pairs(&t, 0.01).is_empty() {
                        bad.push(format!("{what}: crosses"));
                    }
                    let end = last_feed(&t);
                    let want = at(45.0 + f64::from(d) * STEP, rho);
                    if (end.x - want.x).hypot(end.y - want.y) > 0.01f64.min(2.0 * rho) + 1e-6 && rho >= 0.01 {
                        bad.push(format!("{what}: ends off the ray"));
                    }
                    for m in t.moves.iter().filter(|m| m.arc.is_some() && m.from.z == m.to.z) {
                        let chord = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
                        if chord < 0.01 - 1e-6 {
                            bad.push(format!("{what}: an arc with the chord {chord}"));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

/// The places where the tool goes down onto the wall ring.
fn downs_on_the_wall(t: &Toolpath, rc: f64) -> usize {
    t.moves.iter().filter(|m| m.to.z < m.from.z - 1e-9 && m.to.z < 0.0 && (off(m.to.x, m.to.y) - rc).abs() < 1e-3).count()
}

/// A lead-out from the wall ring that is shorter than the stepover: the link
/// stays clear of it, so the wall ring is never entered by a plunge into the
/// stock on the finished wall.
#[test]
fn a_lead_out_under_the_stepover_never_plunges_on_the_wall() {
    let mut refused = 0;
    for entry in [Entry3D::Plunge, Entry3D::Helix] {
        for climb in [true, false] {
            for length in [0.5, 1.0, 1.1, 1.5, 1.9, 1.95, 1.99] {
                let mut p = params(7.0, climb);
                p.entry = entry;
                p.links.approach.lead_out = Some(Lead::Perpendicular { length });
                for k in 0..64 {
                    let to = 8.0 * f64::from(k) * STEP;
                    let what = format!("{entry:?} climb {climb} lead-out {length} to {to}");
                    match way(&p, 90.0, to) {
                        Ok(t) => {
                            assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "{what}: crosses");
                            assert_eq!(downs_on_the_wall(&t, 7.0), 0, "{what}: a plunge on the wall");
                            assert!((off(last_feed(&t).x, last_feed(&t).y) - (7.0 - length)).abs() < 1e-5, "{what}");
                        }
                        // The last hundredths of the stepover leave the link no room.
                        Err(e) => {
                            let e = e.to_string();
                            assert!(length > 1.93, "{what}: {e}");
                            assert!(e.contains("the exit point (") && e.contains("make the lead-out shorter,"), "{what}: {e}");
                            refused += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(refused > 0, "the fixture reaches the refusal");
}
