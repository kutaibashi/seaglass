//! What is looked for inside one text: words as people spell them, or a pattern.

use std::ops::Range;

use regex::{Regex, RegexBuilder};

use crate::Phrase;

/// No pattern may take more memory than this once it is made ready.
const MOST: usize = 2_000_000;

/// Words that stand together, or a pattern.
#[derive(Clone, Debug)]
pub enum Sought {
    /// Spelled one way or another.
    Words(Phrase),
    /// Exactly as the pattern says, but in capitals or not.
    Pattern(Regex),
}

impl Sought {
    /// `None` when nothing was typed that could be found, or no pattern can be
    /// made of it.
    #[must_use]
    pub fn new(typed: &str, pattern: bool) -> Option<Self> {
        if !pattern {
            return Phrase::new(typed).map(Self::Words);
        }
        if typed.is_empty() {
            return None;
        }
        let made = RegexBuilder::new(typed)
            // As in editors: a capital letter means a capital letter.
            .case_insensitive(!typed.chars().any(char::is_uppercase))
            .size_limit(MOST)
            .build();
        made.ok().map(Self::Pattern)
    }

    /// Every place where a text fits, one after the other.
    #[must_use]
    pub fn places(&self, text: &str) -> Vec<Range<usize>> {
        match self {
            Self::Words(phrase) => phrase.places(text),
            Self::Pattern(pattern) => pattern
                .find_iter(text)
                .map(|found| found.range())
                // Between two letters there is nothing to show.
                .filter(|place| !place.is_empty())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(typed: &str, pattern: bool, text: &'a str) -> Vec<&'a str> {
        let sought = Sought::new(typed, pattern).expect("it can be found");
        let places = sought.places(text).into_iter();
        places.map(|place| &text[place]).collect()
    }

    #[test]
    fn a_pattern_is_one_only_when_wanted() {
        let text = "error E12, Error e345, a.c abc أحمد";
        assert_eq!(found(r"e\d+", true, text), ["E12", "e345"]);
        assert_eq!(found(r"E\d+", true, text), ["E12"]);
        assert_eq!(found("a.c", true, text), ["a.c", "abc"]);
        assert_eq!(found("a.c", false, text), ["a.c"]);
        assert_eq!(found("احمد", false, text), ["أحمد"]);
        assert_eq!(found("x*", true, text), [""; 0]);
    }

    #[test]
    fn what_is_no_pattern_finds_nothing() {
        for wrong in ["", "(", "[a", r"\", "(a{1000}){1000}"] {
            assert!(Sought::new(wrong, true).is_none(), "{wrong}");
        }
        assert!(Sought::new("(", false).is_some());
    }
}
