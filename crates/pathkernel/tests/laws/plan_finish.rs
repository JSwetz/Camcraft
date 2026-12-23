//! #7613: the finish step of a plan. One finish lap (lead in, lap, lead out)
//! is one step, held as the proved points and the arcs of the fit stage. It
//! takes the place of a cut in the step law (`plan.rs`). Each refusal is
//! pinned by name: a run whose arcs do not run along its points from end to
//! end, runs that do not join, a finish lap with no entry or stay-down link
//! before it, a plan that ends after a finish lap.

use super::common::{pts, square_region, tool};
use camcraft_pathkernel::entry::{Area, Entry, EntryChoice, EntryKind, Exit, Proof};
use camcraft_pathkernel::fit::{FitArc, fit_round};
use camcraft_pathkernel::link::Hop;
use camcraft_pathkernel::plan::{BAD_FINISH_RUN, FINISH_RUNS_APART, FINISH_WITHOUT_ENTRY, FinishRun, FinishStep, NO_EXIT, Plan, STRAY_EXIT, Step};
use camcraft_pathkernel::{PlanePoint, Point2};
use std::f64::consts::{PI, TAU};

/// The points of a circle (centre `c`, radius `r`) from angle `a0` over `sweep`, one every half degree, rising by `rise` over the sweep.
fn circle(c: Point2, r: f64, a0: f64, sweep: f64, rise: f64) -> Vec<PlanePoint> {
    let n = (sweep.abs() / (PI / 360.0)).ceil() as usize;
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let a = a0 + sweep * t;
            PlanePoint::new(Point2::new(c.x + r * a.cos(), c.y + r * a.sin()), rise * t).unwrap()
        })
        .collect()
}

fn fit(p: &[PlanePoint]) -> Vec<FitArc> {
    let run: Vec<(Point2, f64)> = p.iter().map(|q| (q.at(), q.depth())).collect();
    match fit_round(&run).unwrap() {
        camcraft_pathkernel::Verdict::Done { out, .. } => out,
        other => panic!("the fit of a round run: {other:?}"),
    }
}

fn run(p: Vec<PlanePoint>) -> FinishRun {
    let arcs = fit(&p);
    FinishRun::new(p, arcs).unwrap()
}

/// The lap R20 about the origin from (20, 0) counter-clockwise, with a lead in R5 from the inside and a lead out R5 that rises 0.5.
pub fn parts() -> [Vec<PlanePoint>; 3] {
    let o = Point2::new(15.0, 0.0);
    [circle(o, 5.0, -PI / 3.0, PI / 3.0, 0.0), circle(Point2::new(0.0, 0.0), 20.0, 0.0, TAU, 0.0), circle(o, 5.0, 0.0, PI / 6.0, 0.5)]
}

pub fn step() -> FinishStep {
    let [a, b, c] = parts();
    FinishStep::new(run(a), run(b), run(c)).unwrap()
}

fn entry() -> Step {
    let c = EntryChoice::new(EntryKind::Air, 2.0, vec![]).unwrap();
    let proof = Proof::InAir(Area::new(square_region(-1.0, -1.0, 20.0)).unwrap());
    Step::Entry(Entry::new(EntryKind::Air, vec![], pts(&[(0.0, 0.0)]), proof, &c, tool(3.0, false)).unwrap())
}

fn exit() -> Step {
    Step::Exit(Exit::new(None, 5.0, 0.0).unwrap())
}

fn stay() -> Step {
    Step::Link(Hop::stay(vec![Point2::new(5.0, 1.0)]).unwrap())
}

fn law(steps: Vec<Step>) -> Result<(), &'static str> {
    Plan::new(steps).map(|_| ()).map_err(|e| e.reason())
}

#[test]
fn a_plan_holds_the_entry_the_finish_laps_and_the_exit() {
    let f = || Step::Finish(step());
    assert!(law(vec![entry(), f(), exit()]).is_ok());
    assert!(law(vec![entry(), f(), stay(), f(), exit()]).is_ok());
    let plan = Plan::new(vec![entry(), f(), exit()]).unwrap();
    assert!(matches!(plan.steps()[1], Step::Finish(_)));
}

#[test]
fn a_finish_lap_follows_an_entry_or_a_stay_down_link() {
    let f = || Step::Finish(step());
    assert_eq!(law(vec![f(), exit()]).unwrap_err(), FINISH_WITHOUT_ENTRY);
    assert_eq!(law(vec![entry(), f(), f(), exit()]).unwrap_err(), FINISH_WITHOUT_ENTRY);
    assert_eq!(law(vec![entry(), f(), exit(), f(), exit()]).unwrap_err(), FINISH_WITHOUT_ENTRY);
}

#[test]
fn a_plan_does_not_end_after_a_finish_lap_and_a_finish_lap_does_not_exit_itself() {
    assert_eq!(law(vec![entry(), Step::Finish(step())]).unwrap_err(), NO_EXIT);
    assert_eq!(law(vec![entry(), exit()]).unwrap_err(), STRAY_EXIT);
}

#[test]
fn a_run_needs_arcs_that_run_along_its_points_from_end_to_end() {
    let [a, ..] = parts();
    let arcs = fit(&a);
    let bad = |p: Vec<PlanePoint>, arcs: Vec<FitArc>| FinishRun::new(p, arcs).map(|_| ()).map_err(|e| e.reason());
    assert!(bad(a.clone(), arcs.clone()).is_ok());
    assert_eq!(bad(a.clone(), vec![]).unwrap_err(), BAD_FINISH_RUN, "no arc");
    assert_eq!(bad(vec![a[0]], arcs.clone()).unwrap_err(), BAD_FINISH_RUN, "one point");
    assert_eq!(bad(vec![], arcs.clone()).unwrap_err(), BAD_FINISH_RUN, "no point");
    // The points start and end elsewhere than the arcs.
    assert_eq!(bad(a[1..].to_vec(), arcs.clone()).unwrap_err(), BAD_FINISH_RUN, "first point off the first arc");
    assert_eq!(bad(a[..a.len() - 1].to_vec(), arcs.clone()).unwrap_err(), BAD_FINISH_RUN, "last point off the last arc");
    // A depth that differs from the arcs' depth (the lead out rises).
    let lifted: Vec<PlanePoint> = a.iter().map(|q| PlanePoint::new(q.at(), q.depth() + 0.1).unwrap()).collect();
    assert_eq!(bad(lifted, arcs).unwrap_err(), BAD_FINISH_RUN, "depth off the arcs");
}

#[test]
fn the_arcs_of_a_run_meet_end_to_start() {
    // The lap is more than one arc (a full turn is at most half turns each).
    let [_, b, _] = parts();
    let arcs = fit(&b);
    assert!(arcs.len() >= 2);
    let mut gap = arcs.clone();
    gap.remove(1);
    assert_eq!(FinishRun::new(b, gap).map(|_| ()).map_err(|e| e.reason()).unwrap_err(), BAD_FINISH_RUN);
}

#[test]
fn the_runs_of_a_lap_join() {
    let [a, b, c] = parts();
    let join = |x: &[PlanePoint], y: &[PlanePoint], z: &[PlanePoint]| {
        FinishStep::new(run(x.to_vec()), run(y.to_vec()), run(z.to_vec())).map(|_| ()).map_err(|e| e.reason())
    };
    assert!(join(&a, &b, &c).is_ok());
    assert_eq!(join(&c, &b, &a).unwrap_err(), FINISH_RUNS_APART, "lead in not at the lap start");
    assert_eq!(join(&a, &b, &a).unwrap_err(), FINISH_RUNS_APART, "lead out not at the lap end");
}
