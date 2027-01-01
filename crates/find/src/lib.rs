//! Finds what was said and what was run, as people spell it.

mod fold;
mod sought;
mod store;

pub use fold::{Folded, Phrase, Rank, Wanted, fold};
pub use sought::Sought;
pub use store::{Excerpt, Kind, News, Ran, RanFound, Said, Source, Store, TalkFound};
