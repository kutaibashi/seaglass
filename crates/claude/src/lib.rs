//! Reads what Claude Code keeps about itself on this computer.
//!
//! None of these files are documented, so whatever is missing, damaged or
//! different is simply not known. Nothing here writes to them.

mod asked;
mod asking;
mod choices;
mod conversation;
mod fullness;
mod limits;
mod recent;
mod resume;
mod running;
mod told;

pub use asked::{Asked, asked};
pub use asking::{Asker, find, find_program, hear};
pub use choices::{Choice, choices};
pub use conversation::{
    Message, Part, Piece, Reply, Saved, Speaker, accounts, began, conversations, first_message,
    lines_in, messages, millis, read_from, replies, seconds,
};
pub use fullness::{Held, Room, Shortened, Shortenings, held, remember, usual};
pub use limits::{Limit, limits};
pub use recent::{
    Deed, Done, LastWords, Latest, Picture, Step, done_since, last_words, latest, picture,
};
pub use resume::{file_of, is_saved, quoted, resume_line};
pub use running::{Activity, Running, account, is_safe, running};
pub use told::{Told, folder_of, handed, told};
