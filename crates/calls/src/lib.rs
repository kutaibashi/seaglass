//! Which chat called which AI: Claude Code that asks Codex, Codex that asks
//! Antigravity, and so on. Only what is certain is told.

mod book;
mod older;
mod running;

pub use book::{Book, Call, Count, State};
pub use older::{Before, Older, is_typed, older, typed_in};
pub use running::{Look, Lookout, Other, Seen, home_of, went_on_with};
