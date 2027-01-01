//! What a row of the sidebar says about a conversation: the last words, what Claude
//! does now, or what it wants to know.

use claude::{Deed, Latest, Step};
use projects::State;

use crate::desk::plain;
use crate::ffi::WordsKind;
use crate::recent::end_of;

/// A row has no room for more, not even in a wide sidebar.
const LONGEST: usize = 200;

/// The words, and what kind they are. While Claude waits for the person, a step is
/// what it asks about.
pub(crate) fn words(latest: &Latest, state: State) -> (WordsKind, String) {
    let step = match state {
        // Another agent may ask in its place, and that is about something else.
        State::NeedsYou => latest
            .open
            .as_ref()
            .filter(|step| step.deed != Deed::Helper),
        State::Working => latest.step.as_ref(),
        _ => None,
    };
    if let Some(step) = step {
        let has_purpose = state == State::Working && !step.purpose.is_empty();
        let about = if has_purpose {
            &step.purpose
        } else {
            &step.about
        };
        return (kind_of(step, has_purpose), plain(about, LONGEST));
    }
    if latest.by_person {
        return (WordsKind::Asked, plain(&latest.words, LONGEST));
    }
    // What matters most stands at the end: the result, or a question.
    let said = end_of(&latest.words, LONGEST);
    match said.lines().last() {
        Some(last) => (WordsKind::Said, last.to_owned()),
        None => (WordsKind::Nothing, String::new()),
    }
}

fn kind_of(step: &Step, has_purpose: bool) -> WordsKind {
    match deed_kind(step.deed) {
        // Its purpose is a sentence of its own.
        WordsKind::Command if has_purpose => WordsKind::Said,
        // A row has no words of its own for pictures.
        WordsKind::Look => WordsKind::Read,
        WordsKind::Draw => WordsKind::Tool,
        kind => kind,
    }
}

pub(crate) fn deed_kind(deed: Deed) -> WordsKind {
    match deed {
        Deed::Command => WordsKind::Command,
        Deed::Change => WordsKind::Change,
        Deed::Read => WordsKind::Read,
        Deed::Look => WordsKind::Look,
        Deed::Draw => WordsKind::Draw,
        Deed::Search => WordsKind::Search,
        Deed::Page => WordsKind::Page,
        Deed::LookUp => WordsKind::LookUp,
        Deed::Helper => WordsKind::Helper,
        Deed::Question => WordsKind::Question,
        Deed::Plan => WordsKind::Plan,
        Deed::Tool => WordsKind::Tool,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(deed: Deed, about: &str, purpose: &str) -> Step {
        Step {
            deed,
            about: about.into(),
            purpose: purpose.into(),
        }
    }

    #[test]
    fn a_row_says_what_matters_at_the_moment() {
        let command = step(Deed::Command, "npm test", "Run the tests");
        let latest = Latest {
            words: "أصلحت الملفين.\n\nهل أشغّل **الاختبارات**؟".into(),
            by_person: false,
            step: Some(step(Deed::Read, "a.ts", "")),
            open: Some(command.clone()),
        };
        let is = |kind, text: &str| (kind, text.to_owned());
        assert_eq!(
            words(&latest, State::Idle),
            is(WordsKind::Said, "هل أشغّل الاختبارات؟")
        );
        assert_eq!(words(&latest, State::Working), is(WordsKind::Read, "a.ts"));
        // What the person must decide about is the command itself.
        assert_eq!(
            words(&latest, State::NeedsYou),
            is(WordsKind::Command, "npm test")
        );
        let runs = Latest {
            step: Some(command),
            ..Latest::default()
        };
        assert_eq!(
            words(&runs, State::Working),
            is(WordsKind::Said, "Run the tests")
        );
        let helps = Latest {
            words: "one\ntwo".into(),
            by_person: true,
            step: None,
            open: Some(step(Deed::Helper, "Look around", "")),
        };
        assert_eq!(
            words(&helps, State::NeedsYou),
            is(WordsKind::Asked, "one two")
        );
        assert_eq!(
            words(&Latest::default(), State::Idle),
            is(WordsKind::Nothing, "")
        );
    }
}
