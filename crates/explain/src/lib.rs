//! Says in plain words what a command does, what can't be undone, what an error
//! means and how to leave a program, in Arabic and English.
//!
//! Everything comes from fixed lists. Nothing is guessed, and what isn't known is
//! called unknown.

pub mod around;
pub mod danger;
pub mod errors;
pub mod lessons;
pub mod line;
pub mod meaning;
pub mod pasted;
pub mod power;
pub mod programs;
pub mod tasks;

/// The language to say it in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Language {
    /// Arabic.
    Arabic,
    /// English.
    #[default]
    English,
}

impl Language {
    /// The one of two texts that is in this language.
    #[must_use]
    pub fn of<'t>(self, arabic: &'t str, english: &'t str) -> &'t str {
        match self {
            Self::Arabic => arabic,
            Self::English => english,
        }
    }
}
