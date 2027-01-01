//! Which chat called which AI: Claude Code that asks Codex, Codex that asks
//! Antigravity, and so on. Only what is certain is told.

mod book;
mod older;
mod running;

pub use book::{Book, Call, Count, State};
pub use older::{Older, older};
pub use running::{Lookout, Seen};
