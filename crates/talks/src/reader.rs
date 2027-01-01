//! Reads the file of a conversation, and then only what is new in it.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use assistants::Assistant;
use claude::lines_in;
use ruzstd::decoding::StreamingDecoder;

use crate::{Name, Talk, antigravity, claude_code, codex};

/// What is not over yet, by the name the program gave it, with its place in the
/// conversation.
pub(crate) type Open = HashMap<String, Option<usize>>;

/// One conversation that is followed.
#[derive(Debug)]
pub struct Reader {
    assistant: Assistant,
    file: PathBuf,
    /// How far it was read.
    read: u64,
    stamp: Option<(u64, Option<SystemTime>)>,
    talk: Talk,
    open: Open,
}

/// Codex packs its older files.
const PACKED: &str = ".zst";

impl Reader {
    /// Follows a conversation from its beginning on.
    #[must_use]
    pub fn open(name: &Name, file: PathBuf) -> Self {
        Self {
            assistant: name.assistant,
            file,
            read: 0,
            stamp: None,
            talk: Talk::default(),
            open: Open::new(),
        }
    }

    /// What is known of it by now.
    #[must_use]
    pub fn talk(&self) -> &Talk {
        &self.talk
    }

    /// Reads what is new. Tells whether there was anything.
    ///
    /// # Errors
    ///
    /// When the file is gone or can't be read. What was known stays.
    pub fn look(&mut self) -> io::Result<bool> {
        let now = there(&self.file).ok_or(io::ErrorKind::NotFound)?;
        let is_other = now != self.file;
        self.file = now;
        let mut file = File::open(&self.file)?;
        let facts = file.metadata()?;
        let stamp = Some((facts.len(), facts.modified().ok()));
        if self.stamp == stamp && !is_other {
            return Ok(false);
        }
        let packed = is_packed(&self.file);
        if packed || is_other || facts.len() < self.read {
            self.read = 0;
            self.talk = Talk::default();
            self.open.clear();
        }
        let take = match self.assistant {
            Assistant::Claude => claude_code::take,
            Assistant::Antigravity => antigravity::take,
            _ => codex::take,
        };
        let (talk, open) = (&mut self.talk, &mut self.open);
        let line = |line: &[u8], _: u64| {
            take(talk, open, line);
            true
        };
        self.read = if packed {
            let unpacked = StreamingDecoder::new(BufReader::new(file)).map_err(io::Error::other)?;
            lines_in(BufReader::with_capacity(256 * 1024, unpacked), 0, line)?
        } else {
            file.seek(SeekFrom::Start(self.read))?;
            lines_in(BufReader::with_capacity(256 * 1024, file), self.read, line)?
        };
        self.stamp = stamp;
        Ok(true)
    }
}

fn is_packed(file: &Path) -> bool {
    file.to_string_lossy().ends_with(PACKED)
}

/// A file as it is called now. It may have been packed or unpacked since, or there
/// is a better one.
#[must_use]
pub fn there(file: &Path) -> Option<PathBuf> {
    if let Some(whole) = antigravity::whole_of(file).filter(|whole| whole.is_file()) {
        return Some(whole);
    }
    if file.is_file() {
        return Some(file.to_owned());
    }
    let name = file.to_str()?;
    let other = match name.strip_suffix(PACKED) {
        Some(unpacked) => unpacked.to_owned(),
        None => format!("{name}{PACKED}"),
    };
    let other = PathBuf::from(other);
    other.is_file().then_some(other)
}
