//! What a post script's manifest answers, kept by the script's whole text
//! (#9692). One post asks the same script many things before it runs it
//! (which spindle, which machines, which options, which file extension),
//! and each question alone loads the prelude and the script again. The
//! answer depends on the text only, so the second same question about the
//! same text gets the first answer.
//!
//! - The key is the whole text, not a digest of it: another text never gets
//!   this text's answer. An edited script file is another text.
//! - Only an answer is kept. A refusal is asked again each time.
//! - The run of the program itself (`Script::load_for_program`) is not a
//!   question: it always loads the script.
//!
//! Provenance: our own design, a small least-recently-used list.

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::js::Script;
use super::PostError;

/// The most script texts that are kept. A document has one post for each
/// setup, and the longest shipped script is about 150 KB.
const MAX_TEXTS: usize = 16;

type Answer = Arc<dyn Any + Send + Sync>;

/// One script text, and its answers by the name of the question.
struct Kept {
    cps: String,
    answers: Vec<(&'static str, Answer)>,
}

/// The kept texts, the last used one at the end.
static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

fn kept() -> MutexGuard<'static, Vec<Kept>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The kept answer to `question` about `cps`, if there is one.
fn find<T: Clone + 'static>(list: &mut Vec<Kept>, cps: &str, question: &str) -> Option<T> {
    let at = list.iter().position(|k| k.cps == cps)?;
    let text = list.remove(at);
    let answer = text.answers.iter().find(|(q, _)| *q == question).and_then(|(_, a)| a.downcast_ref::<T>()).cloned();
    list.push(text);
    answer
}

/// Keep `answer`, and drop the text that was not used for the longest time
/// when there are more than [`MAX_TEXTS`].
fn keep(list: &mut Vec<Kept>, cps: &str, question: &'static str, answer: Answer) {
    let mut text = match list.iter().position(|k| k.cps == cps) {
        Some(at) => list.remove(at),
        None => Kept { cps: cps.to_owned(), answers: Vec::new() },
    };
    text.answers.retain(|(q, _)| *q != question);
    text.answers.push((question, answer));
    list.push(text);
    let over = list.len().saturating_sub(MAX_TEXTS);
    list.drain(..over);
}

/// The answer of `ask` to the loaded script `cps`. `question` names `ask`:
/// one name for one function of the script's text.
///
/// # Errors
/// A script that does not load, or the refusal of `ask`. Neither is kept.
pub(super) fn answer<T: Clone + Send + Sync + 'static>(
    cps: &str,
    question: &'static str,
    ask: impl FnOnce(&mut Script) -> Result<T, PostError>,
) -> Result<T, PostError> {
    if let Some(known) = find(&mut kept(), cps, question) {
        return Ok(known);
    }
    // The script runs without the lock: a long one holds no other post.
    let told = ask(&mut Script::load(cps)?)?;
    keep(&mut kept(), cps, question, Arc::new(told.clone()));
    Ok(told)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// The number that `cps` states as `n`, and one more in `asked`.
    fn n_of(cps: &str, question: &'static str, asked: &Cell<u32>) -> Result<Option<f64>, PostError> {
        answer(cps, question, |s| {
            asked.set(asked.get() + 1);
            s.number_global("n")
        })
    }

    #[test]
    fn the_same_question_about_the_same_text_is_asked_one_time() {
        let asked = Cell::new(0);
        for _ in 0..3 {
            assert_eq!(n_of("n = 7; // one time", "n", &asked).expect("loads"), Some(7.0));
        }
        assert_eq!(asked.get(), 1);
    }

    #[test]
    fn another_text_and_another_question_get_their_own_answer() {
        let asked = Cell::new(0);
        // The same length, and one character apart.
        assert_eq!(n_of("n = 1; // own", "n", &asked).expect("loads"), Some(1.0));
        assert_eq!(n_of("n = 2; // own", "n", &asked).expect("loads"), Some(2.0));
        assert_eq!(n_of("n = 1; // own", "n", &asked).expect("loads"), Some(1.0));
        assert_eq!(asked.get(), 2);
        let twice = answer("n = 1; // own", "twice n", |s| Ok(s.number_global("n")?.map(|n| n * 2.0)));
        assert_eq!(twice.expect("loads"), Some(2.0));
    }

    #[test]
    fn a_refusal_is_not_kept() {
        let text = "n = 3; // refused first";
        let refused: Result<Option<f64>, _> = answer(text, "n", |_| Err(PostError::Refused("no".into())));
        assert!(refused.is_err());
        let asked = Cell::new(0);
        assert_eq!(n_of(text, "n", &asked).expect("loads"), Some(3.0));
        assert_eq!(asked.get(), 1);
        for _ in 0..2 {
            assert!(n_of("n = ;", "n", &asked).is_err(), "a script that does not load refuses each time");
        }
    }

    #[test]
    fn the_list_is_bounded_and_drops_the_text_not_used_for_longest() {
        let mut list = Vec::new();
        for i in 0..MAX_TEXTS {
            keep(&mut list, &format!("n = {i};"), "n", Arc::new(i));
        }
        assert_eq!(find::<usize>(&mut list, "n = 0;", "n"), Some(0), "used again, so it is not the oldest");
        keep(&mut list, "more", "n", Arc::new(99_usize));
        assert_eq!(list.len(), MAX_TEXTS);
        assert_eq!(find::<usize>(&mut list, "n = 0;", "n"), Some(0));
        assert_eq!(find::<usize>(&mut list, "n = 1;", "n"), None);
        assert_eq!(find::<usize>(&mut list, "more", "n"), Some(99));
    }

    /// Each manifest question of a post gives the answer of the text that it
    /// is asked about, also right after the same question about another text.
    #[test]
    fn each_question_follows_its_own_text() {
        use crate::machine::Kind;
        use crate::post::{dialect, end_units, engine, options};
        let a = "capabilities = 1; toolTipControl = true; serves = [\"mill\"]; axisInversion = true; extension = \"tap\"; endUnits = \"G20 G21\"; \
                 declaredOptions = { depth: { type: \"number\", title: \"Depth\", default: 1 } };";
        let b = "capabilities = 2; wireEdm = true; extension = \"ngc\";";
        for _ in 0..2 {
            assert_eq!(dialect::work_voice(a).expect("a"), dialect::WorkVoice::ToolSpindle);
            assert_eq!(dialect::work_voice(b).expect("b"), dialect::WorkVoice::WorkSpindle);
            let voice = |t: &str| dialect::script_voice(t).map(|v| (v.work, v.tip_control)).expect("loads");
            assert_eq!(voice(a), (dialect::WorkVoice::ToolSpindle, true));
            assert_eq!(voice(b), (dialect::WorkVoice::WorkSpindle, false));
            assert_eq!(dialect::declared_serves(a).expect("a"), Some(vec![Kind::Mill]));
            assert_eq!(dialect::declared_serves(b).expect("b"), None);
            assert!(!dialect::voices_wire_edm(a).expect("a"));
            assert!(dialect::voices_wire_edm(b).expect("b"));
            assert!(dialect::translates_inverted_axes(a).expect("a"));
            assert!(!dialect::translates_inverted_axes(b).expect("b"));
            assert_eq!(engine::extension_of(a).expect("a"), "tap");
            assert_eq!(engine::extension_of(b).expect("b"), "ngc");
            assert_eq!(end_units::words(a).expect("a"), Some(("G20".to_owned(), "G21".to_owned())));
            assert_eq!(end_units::words(b).expect("b"), None);
            let keys = |t: &str| options::declared_options(t).map(|o| o.into_iter().map(|d| d.key).collect::<Vec<_>>()).expect("loads");
            assert_eq!(keys(a), ["depth"]);
            assert!(keys(b).is_empty());
        }
    }
}
