//! Reads the file of a conversation, and then only what is new in it.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use assistants::Assistant;
use claude::{Speaker, lines_in};
use ruzstd::decoding::StreamingDecoder;

use crate::{By, Name, Piece, Talk, Words, antigravity, claude_code, codex};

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
        let take = take_of(self.assistant);
        let (talk, open) = (&mut self.talk, &mut self.open);
        let line = |line: &[u8], after: u64| {
            talk.place = after;
            take(talk, open, line);
            true
        };
        self.read = if packed {
            lines_in(unpacked(file)?, 0, line)?
        } else {
            file.seek(SeekFrom::Start(self.read))?;
            lines_in(BufReader::with_capacity(256 * 1024, file), self.read, line)?
        };
        self.talk.open = self.open.values().flatten().min().copied();
        self.stamp = stamp;
        Ok(true)
    }

    /// What is known of it, without following it any longer.
    #[must_use]
    pub fn into_talk(self) -> Talk {
        self.talk
    }
}

/// A piece of a conversation's record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    /// What was said and done, in order.
    pub pieces: Vec<Piece>,
    /// The folder it works in, if this part tells.
    pub folder: Option<PathBuf>,
    /// What it is about, if this part tells.
    pub title: Option<String>,
    /// Who began it. Only the beginning tells.
    pub by: By,
    /// Where to go on reading.
    pub read: u64,
}

/// Reads a conversation from a place in its record on, about `most` bytes of it and
/// at least one line. Only whole lines count. At the end, `read` stays where it was.
/// A packed record is read whole, if it wasn't before.
///
/// # Errors
///
/// When it can't be read.
pub fn read_from(name: &Name, file: &Path, begin: u64, most: u64) -> io::Result<Part> {
    if name.assistant == Assistant::Claude {
        let part = claude::read_from(file, begin, most)?;
        let piece = |piece: claude::Piece| {
            let words = Words {
                at: piece.at,
                text: piece.text,
                place: 0,
            };
            match piece.by {
                Speaker::Person => Piece::Asked(words),
                Speaker::Claude => Piece::Said(words),
            }
        };
        return Ok(Part {
            pieces: part.pieces.into_iter().map(piece).collect(),
            folder: part.folder,
            title: part.title,
            by: By::Unknown,
            read: part.read,
        });
    }
    let (talk, read) = if is_packed(file) {
        let size = std::fs::metadata(file)?.len();
        if begin >= size {
            (Talk::default(), begin)
        } else {
            (after(name.assistant, file, 0, u64::MAX)?.0, size)
        }
    } else {
        after(name.assistant, file, begin, most)?
    };
    Ok(Part {
        pieces: talk.pieces,
        folder: talk.folder,
        title: None,
        by: if begin == 0 { talk.by } else { By::Unknown },
        read,
    })
}

/// Whether a record can be read on from a place. Codex unpacks one to go on with it,
/// and what was read of the packed one is no place in that.
#[must_use]
pub fn goes_on_from(file: &Path, place: u64) -> bool {
    let Some(before) = place.checked_sub(1).filter(|_| !is_packed(file)) else {
        return true;
    };
    let byte = || {
        let mut file = File::open(file)?;
        file.seek(SeekFrom::Start(before))?;
        let mut byte = [0];
        file.read_exact(&mut byte)?;
        io::Result::Ok(byte)
    };
    // One that can't be read now is read later.
    byte().map_or(true, |byte| byte == *b"\n")
}

/// What a record tells behind a place, about `most` bytes of it, and where that ends.
/// The place counts as if it were not packed.
pub(crate) fn after(
    assistant: Assistant,
    file: &Path,
    begin: u64,
    most: u64,
) -> io::Result<(Talk, u64)> {
    let (mut talk, mut open) = (Talk::default(), Open::new());
    let take = take_of(assistant);
    let end = begin.saturating_add(most);
    let line = |line: &[u8], after: u64| {
        if after > begin {
            talk.place = after;
            take(&mut talk, &mut open, line);
        }
        after < end
    };
    let mut opened = File::open(file)?;
    let read = if is_packed(file) {
        lines_in(unpacked(opened)?, 0, line)?
    } else {
        opened.seek(SeekFrom::Start(begin))?;
        lines_in(BufReader::with_capacity(256 * 1024, opened), begin, line)?
    };
    talk.open = open.values().flatten().min().copied();
    Ok((talk, read))
}

/// When a conversation began, in seconds since 1970, without reading all of it. 0
/// when that is not known yet.
#[must_use]
pub fn began(name: &Name, file: &Path) -> i64 {
    let (mut talk, mut open) = (Talk::default(), Open::new());
    let take = take_of(name.assistant);
    let line = |line: &[u8], _: u64| {
        take(&mut talk, &mut open, line);
        talk.began == 0
    };
    let read = File::open(file).and_then(|opened| {
        if is_packed(file) {
            lines_in(unpacked(opened)?, 0, line)
        } else {
            lines_in(BufReader::new(opened), 0, line)
        }
    });
    // What was known before it broke off counts.
    let _whole = read.is_ok();
    talk.began
}

fn take_of(assistant: Assistant) -> fn(&mut Talk, &mut Open, &[u8]) {
    match assistant {
        Assistant::Claude => claude_code::take,
        Assistant::Antigravity => antigravity::take,
        _ => codex::take,
    }
}

fn unpacked(file: File) -> io::Result<impl BufRead> {
    let unpacked = StreamingDecoder::new(BufReader::new(file)).map_err(io::Error::other)?;
    Ok(BufReader::with_capacity(256 * 1024, unpacked))
}

pub(crate) fn is_packed(file: &Path) -> bool {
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
