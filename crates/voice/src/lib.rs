//! Writes down what is said, in English or Arabic. Everything happens on this
//! computer: nothing is sent, and no sound is kept.

mod fixes;
mod hearing;
mod models;

pub use fixes::{Words, as_command};
pub use hearing::{Heard, Listening, Wishes};
pub use models::{Fault, Models};

/// How many values a second of sound has.
pub const RATE: u32 = 16_000;

/// A language that is understood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tongue {
    English,
    Arabic,
}

impl Tongue {
    fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Arabic => "ar",
        }
    }

    fn of(code: &str) -> Option<Self> {
        let all = [Self::English, Self::Arabic];
        all.into_iter().find(|tongue| tongue.code() == code)
    }
}
