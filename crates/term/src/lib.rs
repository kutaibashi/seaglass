//! Runs programs in a terminal and keeps their screens.
//!
//! A [`Session`] is one program with its own terminal. Its engine lives on its
//! own thread; the window sends [`Command`]s and takes [`grid::Screen`]s.

mod bell;
mod caret;
mod commands;
mod copied;
mod door;
mod environment;
mod glance;
mod history;
mod inbox;
mod keep;
mod keys;
mod lasting;
mod link;
mod links;
mod listings;
mod messages;
mod mouse;
mod outline;
mod paste;
mod pictures;
mod pty;
mod ran;
mod screen;
mod search;
mod session;
mod shell;
pub mod signals;
pub mod status;
mod tidy;
mod wire;

pub use bell::Bell;
pub use copied::{Copied, Origin, has_hidden_controls, safe_copy};
pub use environment::child_environment;
pub use glance::Glance;
pub use keep::Keep;
pub use keys::{KeyPress, encode};
pub use lasting::keep_session;
pub use link::{Found as FoundSession, Lasting, end_lasting, find_lasting};
pub use links::{Link, Target, addresses, follow};
pub use messages::{Message, Progress};
pub use mouse::{At, MouseButton, MouseEvent, MouseKind};
pub use outline::Section;
pub use paste::{PasteCheck, Reason, check, paste};
pub use processes::is_below;
pub use screen::ScreenReader;
pub use search::Matches;
pub use session::{
    Asked, Colours, Command, Ending, Found, Hint, Question, Session, SessionError, SessionOptions,
    Shown, USUAL_LINES,
};
pub use shell::{Program, Run, Shell, leads_away, shell_program, usual_shell};
