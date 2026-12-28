// Provenance: our own timing probe of the post job's stop (#7054 S5). It
// reads the public API only. Run it with:
// cargo test -p camcraft-app --release --test files_d_to_h -- probe_stop --ignored --nocapture --test-threads=1
use std::sync::Arc;
use std::time::{Duration, Instant};

use camcraft_app::document_copy::{NotCopyable, Staged};
use camcraft_app::posting::{self, Refusal};
use camcraft_app::posting::job::{check_with_inputs, publish, Checked, Inputs, PostRequest, Watch, CANCELLED};

use super::catalog::case_file;
use super::job::two_mounts;
use super::support::{open, Folder};

/// How a stopped probe run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StopEnd {
    /// The check passed before the stop arrived, and publish refused to write.
    EndedBeforeStop,
    /// The check stopped with `CANCELLED`.
    Stopped,
}

/// Check that a whole post without a stop passed.
fn require_whole_pass(case: &str, end: Checked) -> Result<(), String> {
    match end {
        Checked::Passed(_) => Ok(()),
        Checked::Refused(why) => Err(format!("{case}: whole post refused: {}", why.reason)),
        Checked::NotCopied(why) => Err(format!("{case}: whole post not copied: {why}")),
    }
}

/// Classify a stopped post run. Only `CANCELLED` counts as a stop.
/// Each other refusal or copy failure fails and shows its reason.
fn classify_stopped(case: &str, end: Checked) -> Result<StopEnd, String> {
    match end {
        Checked::Passed(post) => match publish(post) {
            Ok(_) => Err(format!("{case}: stopped post wrote its files instead of refusing")),
            Err(why) if why == CANCELLED => Ok(StopEnd::EndedBeforeStop),
            Err(why) => Err(format!("{case}: stopped post publish failed with wrong reason: {why}")),
        },
        Checked::Refused(why) if why.reason == CANCELLED => Ok(StopEnd::Stopped),
        Checked::Refused(why) => Err(format!("{case}: stopped post refused for another reason: {}", why.reason)),
        Checked::NotCopied(why) => Err(format!("{case}: stopped post not copied: {why}")),
    }
}

/// A whole post with and without a watch, then one that is stopped at each
/// tenth of its time: how long the worker runs on after the stop. The time is
/// measured one time, thus a later run can end before its stop (#9507). Such
/// a post passed its check, and the stop must then refuse its files.
#[test]
#[ignore = "measurement probe (#7054 S5): run with --release -- --ignored --nocapture --test-threads=1"]
fn probe_how_fast_a_stop_ends_a_long_post() {
    for case in ["2d/adaptive-pocket", "multiaxis/wrapped", "multiaxis/wrap-right-inch", "3d/rough-finish"] {
        let live = open(&case_file(case));
        let dir = Folder::new("probe-stop");
        let request = PostRequest::Program(dir.0.join("job.nc"));
        let run = |stop: Option<Duration>| {
            let (staged, inputs, watch) = (Staged::of(&live).expect("stage"), Inputs::capture(&live, &request), Arc::new(Watch::default()));
            let (on, ask) = (Arc::clone(&watch), request.clone());
            let from = Instant::now();
            let worker = std::thread::spawn(move || check_with_inputs(staged, ask, None, inputs, on));
            let Some(after) = stop else {
                let end = worker.join().expect("ends");
                require_whole_pass(case, end).unwrap_or_else(|why| panic!("{why}"));
                return (from.elapsed(), Duration::ZERO, watch.reading(), true);
            };
            std::thread::sleep(after);
            let at = watch.reading();
            let pressed = Instant::now();
            watch.stop();
            let end = worker.join().expect("ends");
            let took = pressed.elapsed();
            let outcome = classify_stopped(case, end).unwrap_or_else(|why| panic!("{why}"));
            (from.elapsed(), took, at, outcome == StopEnd::EndedBeforeStop)
        };
        let from = Instant::now();
        let posted = posting::post_mounts(&live, &dir.0.join("window.nc")).is_ok();
        let window = from.elapsed();
        let (whole, _, _, passed) = run(None);
        println!("STOP|{case}|window {window:.1?} posted {posted}|job {whole:.1?} passed {passed}");
        let mut stopped = 0;
        for tenth in 1..10 {
            let (_, took, at, early) = run(Some(whole * tenth / 10));
            stopped += usize::from(!early);
            let end = if early { "ended before the stop, files refused" } else { "ended after" };
            println!("STOP|{case}|at {tenth}0 %|{:?} {}/{} meter {:.2}|{end} {took:.1?}", at.stage, at.record, at.records, at.fraction());
        }
        assert!(stopped > 0, "{case}: no stop came during a post, so nothing was measured");
    }
}

/// Pin the whole-post verdict helper for pass, refusal, and copy failure (#9550).
#[test]
fn whole_post_verdict_requires_passed() {
    let dir = Folder::new("probe-stop-whole");
    let live = two_mounts();
    let request = PostRequest::Program(dir.0.join("job.nc"));
    let (staged, inputs, watch) = (Staged::of(&live).expect("stage"), Inputs::capture(&live, &request), Arc::new(Watch::default()));
    let passed = check_with_inputs(staged, request, None, inputs, watch);
    assert_eq!(require_whole_pass("case", passed), Ok(()));

    let refused = Checked::Refused(Refusal { reason: "gate blocked".into(), ..Refusal::default() });
    let err = require_whole_pass("case", refused).expect_err("refusal must fail");
    assert!(err.contains("gate blocked"), "{err}");

    let not_copied = Checked::NotCopied(NotCopyable { cause: "copy failed".into() });
    let err = require_whole_pass("case", not_copied).expect_err("copy failure must fail");
    assert!(err.contains("copy failed"), "{err}");
}

/// Pin the stopped-run verdict helper: only `CANCELLED` counts as a stop (#9550).
#[test]
fn stopped_verdict_counts_only_cancelled_refusal() {
    let cancelled = Checked::Refused(Refusal { reason: CANCELLED.into(), ..Refusal::default() });
    assert_eq!(classify_stopped("case", cancelled), Ok(StopEnd::Stopped));

    let other_refusal = Checked::Refused(Refusal { reason: "post blocked - collision".into(), ..Refusal::default() });
    let err = classify_stopped("case", other_refusal).expect_err("other refusal must fail");
    assert!(err.contains("post blocked - collision"), "{err}");

    let not_copied = Checked::NotCopied(NotCopyable { cause: "unsupported fixture".into() });
    let err = classify_stopped("case", not_copied).expect_err("copy failure must fail");
    assert!(err.contains("unsupported fixture"), "{err}");

    let dir = Folder::new("probe-stop-early");
    let live = two_mounts();
    let request = PostRequest::Program(dir.0.join("early.nc"));
    let (staged, inputs, watch) = (Staged::of(&live).expect("stage"), Inputs::capture(&live, &request), Arc::new(Watch::default()));
    let passed = check_with_inputs(staged, request, None, inputs, Arc::clone(&watch));
    watch.stop();
    assert_eq!(classify_stopped("case", passed), Ok(StopEnd::EndedBeforeStop));

    let request = PostRequest::Program(dir.0.join("written.nc"));
    let (staged, inputs, watch) = (Staged::of(&live).expect("stage"), Inputs::capture(&live, &request), Arc::new(Watch::default()));
    let passed = check_with_inputs(staged, request, None, inputs, watch);
    let err = classify_stopped("case", passed).expect_err("unstopped publish must fail");
    assert!(err.contains("wrote its files"), "{err}");
}
