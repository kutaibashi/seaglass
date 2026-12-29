//! Projects, their sessions, how each one stands, and what is kept of them.
//!
//! Nothing here runs a program or draws.

mod layout;
mod state;
mod store;
mod texts;

pub use layout::{
    Closed, Conversation, Layout, Lines, MOST_BESIDE, Place, Project, ProjectId, SessionId, Window,
};
pub use state::{Alert, Facts, State, Tracker};
pub use store::{Kept, Opened, Piece, Saving, Store, is_open, number_of};
pub use texts::{SavedText, TextKind, blanks, filled};
