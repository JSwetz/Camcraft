//! #3325: the flat Circular's start and exit picks. A pick is a ray from
//! the circle's centre. The first ring of the pass order starts on the
//! start ray, the last ring cuts one full turn that ends on the exit ray,
//! and a pick that is not a ray inside the circle is refused by name.
//! No pick is the plain path, byte for byte.
//!
//! Provenance: our own tests over polar angle about a centre and standard
//! circular interpolation (RS-274 G2/G3); no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (circular, circular_picks,
//! circular_turn, circular_flat).

use camcraft_motion::cl::{MoveKind, Toolpath, text::to_text};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{CircularParams, CircularPicks, Lead, PassStart, circular, circular_picked};
use camcraft_motion::verify::verify_crossed_pairs;

const C: Point2 = Point2 { x: 5.0, y: -3.0 };

fn region() -> Region {
    let sq = |x, y| Point2::new(C.x + x, C.y + y);
    Region::new(vec![Loop::new(vec![sq(-12.0, -12.0), sq(12.0, -12.0), sq(12.0, 12.0), sq(-12.0, 12.0)]).unwrap()]).unwrap()
}

/// A 10 mm radius disk, a 6 mm cutter, a 2 mm stepover: the cutter-centre
/// rings stand at 7, 5, 3 and 1 mm, in one 2 mm level.
fn params(start: PassStart, climb: bool) -> CircularParams {
    CircularParams {
        pass_start: start,
        links: camcraft_motion::links::Links::PLANAR,
        center: C,
        radius: 10.0,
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
        entry: camcraft_motion::entry::Entry3D::Plunge,
        helix_radius: 1.0,
    }
}

fn at(angle_deg: f64, rho: f64) -> Point2 {
    let t = angle_deg.to_radians();
    Point2::new(C.x + rho * t.cos(), C.y + rho * t.sin())
}

fn picks(start: Option<Point2>, exit: Option<Point2>) -> CircularPicks {
    CircularPicks { start, exit, z_unread: false }
}

fn cut(p: &CircularParams, k: &CircularPicks) -> Toolpath {
    circular_picked(&region(), p, k).expect("a legal Circular")
}

/// The polar angle of a point about the centre, degrees in [0, 360).
fn angle(x: f64, y: f64) -> f64 {
    (y - C.y).atan2(x - C.x).to_degrees().rem_euclid(360.0)
}

/// Is `a` within `tol` degrees of `b`, round the turn?
fn near(a: f64, b: f64, tol: f64) -> bool {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d) <= tol
}

fn feeds(t: &Toolpath) -> Vec<&camcraft_motion::cl::Move> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some()).collect()
}

fn why(r: Result<Toolpath, camcraft_motion::machining2d::GenError>) -> String {
    match r {
        Ok(_) => panic!("a pick that cannot be kept was cut"),
        Err(e) => e.to_string(),
    }
}

/// One grid step (360 / 512 degrees) and a margin.
const SEAT_TOL: f64 = 0.5;

#[test]
fn no_pick_is_the_plain_path_to_the_byte() {
    for start in [PassStart::Auto, PassStart::Inside, PassStart::Outside] {
        for climb in [true, false] {
            let p = params(start, climb);
            let plain = circular(&region(), &p).unwrap();
            let none = circular_picked(&region(), &p, &CircularPicks::default()).unwrap();
            assert_eq!(to_text(&plain).unwrap(), to_text(&none).unwrap(), "{start:?} climb {climb}");
        }
    }
}

#[test]
fn the_start_pick_seats_the_first_ring_on_its_ray() {
    for climb in [true, false] {
        // Inside first: the ring of radius 1 cuts first.
        let p = params(PassStart::Inside, climb);
        let t = cut(&p, &picks(Some(at(90.0, 1.0)), None));
        let first = feeds(&t)[0];
        let (rho, a) = ((first.from.x - C.x).hypot(first.from.y - C.y), angle(first.from.x, first.from.y));
        assert!((rho - 1.0).abs() < 1e-6, "climb {climb}: first ring radius {rho}");
        assert!(near(a, 90.0, SEAT_TOL), "climb {climb}: first ring starts at {a}");
        // The next ring starts on the opposite ray, for the tangent link.
        let second = feeds(&t).into_iter().find(|m| ((m.from.x - C.x).hypot(m.from.y - C.y) - 3.0).abs() < 1e-6).unwrap();
        assert!(near(angle(second.from.x, second.from.y), 270.0, SEAT_TOL), "climb {climb}");
    }
}

#[test]
fn the_last_ring_ends_on_the_exit_ray() {
    for climb in [true, false] {
        // Outside first: the ring of radius 1 is the last.
        let p = params(PassStart::Outside, climb);
        let t = cut(&p, &picks(Some(at(0.0, 5.0)), Some(at(135.0, 2.0))));
        let end = t.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).unwrap();
        let rho = (end.to.x - C.x).hypot(end.to.y - C.y);
        assert!((rho - 1.0).abs() < 1e-6, "climb {climb}: the last cut ends on ring {rho}");
        assert!(near(angle(end.to.x, end.to.y), 135.0, SEAT_TOL), "climb {climb}: ends at {}", angle(end.to.x, end.to.y));
        // It ends the way of the cut: it never doubles back.
        assert_eq!(end.arc.map(|a| a.ccw), Some(climb));
    }
}

#[test]
fn an_exit_on_the_ray_where_the_last_ring_ends_adds_no_arc() {
    for climb in [true, false] {
        let p = params(PassStart::Outside, climb);
        // Rings 7, 5, 3, 1 from the start ray at 0 deg: the 4th ring starts on 180.
        let a = cut(&p, &picks(Some(at(0.0, 5.0)), None));
        let b = cut(&p, &picks(Some(at(0.0, 5.0)), Some(at(180.0, 4.0))));
        assert_eq!(to_text(&a).unwrap(), to_text(&b).unwrap(), "climb {climb}");
    }
}

/// An exit alone leaves the start to the planner: the whole ring plan turns
/// until the last of its four rings stands on the exit ray.
#[test]
fn an_exit_alone_turns_the_ring_plan_to_its_ray() {
    for climb in [true, false] {
        let p = params(PassStart::Outside, climb);
        let t = cut(&p, &picks(None, Some(at(270.0, 3.0))));
        let turned = cut(&p, &picks(Some(at(90.0, 3.0)), None));
        assert_eq!(to_text(&t).unwrap(), to_text(&turned).unwrap(), "climb {climb}");
        let end = last_feed(&t);
        assert!(near(angle(end.to.x, end.to.y), 270.0, SEAT_TOL));
        // The planner's own last ray is the plan with no pick.
        let own = cut(&p, &picks(None, Some(at(180.0, 3.0))));
        assert_eq!(to_text(&own).unwrap(), to_text(&cut(&p, &CircularPicks::default())).unwrap(), "climb {climb}");
    }
}

fn last_feed(t: &Toolpath) -> &camcraft_motion::cl::Move {
    t.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).expect("a feed")
}

/// The distance of a point from the centre.
fn off(x: f64, y: f64) -> f64 {
    (x - C.x).hypot(y - C.y)
}

/// No two feed moves cross, by the law that holds the post.
fn no_crossing(t: &Toolpath, what: &str) {
    assert_eq!(verify_crossed_pairs(t, 0.01), Vec::<[usize; 2]>::new(), "{what}");
}

/// The turn (degrees) that the path cuts on the circle of radius `rho` about
/// the centre, at the plane `z`.
fn turned_on(t: &Toolpath, rho: f64, z: f64) -> f64 {
    let mut sum = 0.0;
    for m in feeds(t).into_iter().filter(|m| m.from.z == z && m.to.z == z) {
        let Some(a) = m.arc else { continue };
        if off(a.center.x, a.center.y) < 1e-5 && (off(m.from.x, m.from.y) - rho).abs() < 1e-5 {
            let d = angle(m.to.x, m.to.y) - angle(m.from.x, m.from.y);
            sum += if a.ccw { d } else { -d }.rem_euclid(360.0);
        }
    }
    sum
}

/// #3325: from each start ray to each exit ray the last ring cuts one turn
/// and the path ends on the exit ray, and no two feed moves cross. On four
/// rings and on one, on two levels, in both orders and both ways of the cut.
#[test]
fn each_exit_ray_ends_one_turn_and_no_feeds_cross() {
    for (radius, wall) in [(10.0, 7.0), (4.5, 1.5)] {
        for start in [PassStart::Inside, PassStart::Outside] {
            for climb in [true, false] {
                let mut p = params(start, climb);
                p.radius = radius;
                p.bottom_z = -4.0;
                let last = if start == PassStart::Inside || wall < 2.0 { wall } else { 1.0 };
                for from in [None, Some(0.0), Some(97.0)] {
                    for k in 0..24 {
                        let deg = 15.0 * f64::from(k);
                        let t = cut(&p, &picks(from.map(|a| at(a, 1.0)), Some(at(deg, 1.0))));
                        let what = format!("radius {radius} {start:?} climb {climb} from {from:?} to {deg}");
                        no_crossing(&t, &what);
                        let end = last_feed(&t).to;
                        assert!(near(angle(end.x, end.y), deg, SEAT_TOL), "{what}: ends at {}", angle(end.x, end.y));
                        assert!((off(end.x, end.y) - last).abs() < 1e-5, "{what}: ends off the last ring");
                        for z in [-2.0, -4.0] {
                            let turn = turned_on(&t, last, z);
                            assert!((turn - 360.0).abs() < 0.01, "{what}: the last ring turns {turn} at {z}");
                        }
                    }
                }
            }
        }
    }
}

/// A link that may not stay down that long lifts, and the last ring is
/// entered on the exit ray.
#[test]
fn a_link_over_the_stay_down_limit_lifts_to_the_exit_ray() {
    let mut p = params(PassStart::Inside, true);
    // The plain half circles are at most 6 pi long; the turn is longer.
    p.links.max_stay_down = 19.0;
    let t = cut(&p, &picks(Some(at(0.0, 5.0)), Some(at(90.0, 5.0))));
    let down = t.moves.iter().rev().find(|m| m.kind == MoveKind::Plunge).expect("a plunge").to;
    assert!(near(angle(down.x, down.y), 90.0, SEAT_TOL), "{down:?}");
    assert!((turned_on(&t, 7.0, -2.0) - 360.0).abs() < 0.01);
    no_crossing(&t, "lifted");
}

/// The helix of a one-ring circle that winds against the cut stands beside
/// the start ray: the way to an exit ray behind it is a bow, not a line.
#[test]
fn one_ring_goes_round_its_helix_to_the_exit_ray() {
    let mut bows = 0;
    for climb in [true, false] {
        let mut p = params(PassStart::Inside, climb);
        p.radius = 4.5;
        p.entry = camcraft_motion::entry::Entry3D::Helix;
        p.helix_radius = 0.5;
        p.links.approach.helix_cw = climb;
        for k in 0..24 {
            let deg = 15.0 * f64::from(k);
            let t = cut(&p, &picks(Some(at(0.0, 1.0)), Some(at(deg, 1.0))));
            let what = format!("climb {climb} to {deg}");
            no_crossing(&t, &what);
            let end = last_feed(&t);
            assert!(near(angle(end.to.x, end.to.y), deg, SEAT_TOL), "{what}");
            bows += usize::from(end.arc.is_some_and(|a| off(a.center.x, a.center.y) > 1e-3));
            assert!(feeds(&t).iter().all(|m| off(m.to.x, m.to.y) <= 1.5 + 1e-6), "{what}: leaves the disk");
        }
    }
    assert!(bows > 0, "the fixture asks for the bow");
}

/// A job that is refused without the exit point too keeps its own reason:
/// the words do not blame the point.
#[test]
fn a_mill_with_no_room_for_its_entry_is_not_the_fault_of_the_exit_point() {
    let mut p = params(PassStart::Outside, false);
    (p.radius, p.tool_diameter, p.stepover) = (6.086, 3.175, 1.468);
    (p.bottom_z, p.stepdown, p.helix_radius) = (-2.5, 2.5, 0.4727);
    p.links.approach.center_cutting = false;
    let plain = why(circular(&region(), &p));
    assert!(plain.contains("not centre-cutting"), "{plain}");
    for deg in [0.0, 63.0, 180.0, 275.0] {
        let r = why(circular_picked(&region(), &p, &picks(None, Some(at(deg, 1.0)))));
        assert!(r.contains("not centre-cutting") && !r.contains("exit point"), "{deg}: {r}");
    }
}

/// A lead-out longer than the stepover runs over the ring beside the last
/// one: the exit point is refused by name. A shorter one is cut.
#[test]
fn a_lead_out_over_a_ring_refuses_the_exit_point_by_name() {
    for from in [None, Some(at(33.0, 5.0))] {
        let mut p = params(PassStart::Inside, true);
        p.links.approach.lead_out = Some(Lead::Perpendicular { length: 3.0 });
        let r = why(circular_picked(&region(), &p, &picks(from, Some(at(200.0, 5.0)))));
        assert!(r.contains("the exit point (") && r.contains("lead-out shorter than the stepover"), "{r}");
        p.links.approach.lead_out = Some(Lead::Perpendicular { length: 1.5 });
        let t = cut(&p, &picks(from, Some(at(200.0, 5.0))));
        no_crossing(&t, "a short lead-out");
        let end = last_feed(&t).to;
        assert!(near(angle(end.x, end.y), 200.0, SEAT_TOL) && (off(end.x, end.y) - 5.5).abs() < 1e-5, "{end:?}");
    }
}

#[test]
fn no_cut_leaves_the_cutter_centre_disk() {
    for climb in [true, false] {
        let p = params(PassStart::Inside, climb);
        let t = cut(&p, &picks(Some(at(37.0, 4.0)), Some(at(211.0, 9.0))));
        for m in feeds(&t) {
            for q in [m.from, m.to] {
                assert!((q.x - C.x).hypot(q.y - C.y) <= 7.0 + 1e-6, "climb {climb}: a cut leaves the disk");
            }
        }
    }
}

#[test]
fn the_picked_path_is_pinned() {
    let p = params(PassStart::Inside, true);
    let t = cut(&p, &picks(Some(at(60.0, 4.0)), Some(at(200.0, 4.0))));
    let text = to_text(&t).expect("a valid CL text form");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/circular_start_exit.cl");
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&file, text).expect("cannot write the golden CL file");
        return;
    }
    let want = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("cannot read golden {}: {e}", file.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale", file.display());
}

#[test]
fn an_unfit_pick_is_refused_by_name() {
    let p = params(PassStart::Inside, true);
    for role in [0, 1] {
        let put = |q: Point2| if role == 0 { picks(Some(q), None) } else { picks(None, Some(q)) };
        let word = if role == 0 { "start" } else { "exit" };
        let at_centre = why(circular_picked(&region(), &p, &put(C)));
        assert!(at_centre.contains(word) && at_centre.contains("centre"), "{at_centre}");
        let outside = why(circular_picked(&region(), &p, &put(at(10.0, 10.5))));
        assert!(outside.contains(word) && outside.contains("outside the circle"), "{outside}");
        let bad = why(circular_picked(&region(), &p, &put(Point2::new(f64::NAN, 0.0))));
        assert!(bad.contains(word) && bad.contains("finite"), "{bad}");
    }
    // A pick on the rim is inside the circle.
    cut(&p, &picks(Some(at(45.0, 10.0)), None));
}

#[test]
fn a_vault_circular_refuses_a_pick_by_name() {
    let mut p = params(PassStart::Inside, true);
    p.vault = true;
    let r = why(circular_picked(&region(), &p, &picks(Some(at(0.0, 5.0)), None)));
    assert!(r.contains("vault Circular"), "{r}");
    // No pick on a vault Circular is the plain path.
    assert!(circular_picked(&region(), &p, &CircularPicks::default()).is_ok());
}
