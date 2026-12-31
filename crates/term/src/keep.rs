//! Keeps the output of a session in a file, for the next time it is opened.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ghostty_vt::screen::TrackedGridRef;
use ghostty_vt::selection::{FormatOptions, Selection};
use ghostty_vt::terminal::{Point, PointCoordinate};
use ghostty_vt::{Error, Terminal};

use crate::listings::{cursor, row_of, track};
use crate::mouse::is_full_screen;

/// Rows further up are not kept.
const MOST_ROWS: u32 = 3000;
/// Neither is text beyond this.
const MOST_BYTES: usize = 512 * 1024;
/// How long output may go on before it is kept.
const DURING: Duration = Duration::from_secs(5);
/// How soon it is kept when a prompt appears.
const AFTER: Duration = Duration::from_millis(100);

/// Where the output of a session is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keep {
    /// The file for this run. Its folder is made when it is missing.
    pub file: PathBuf,
    /// The files of earlier runs, which stand above. They are deleted once the
    /// person has cleared them from the screen.
    pub older: Vec<PathBuf>,
}

#[derive(Default)]
pub(crate) struct Keeper {
    keep: Option<Keep>,
    /// Where the output of this run begins.
    begins: Option<TrackedGridRef>,
    /// Something was printed since the last time.
    pub(crate) due: Option<Instant>,
    /// What the file holds.
    written: String,
    /// Whether the program turns text around, as in [`turned`].
    pub(crate) turns: Option<bool>,
}

impl Keeper {
    pub(crate) fn new(keep: Option<Keep>) -> Self {
        Self {
            keep,
            ..Self::default()
        }
    }

    /// Shows output of earlier runs, dimmed. This run begins below it.
    pub(crate) fn show_older(&mut self, terminal: &mut Terminal, older: &str) {
        terminal.vt_write(&dimmed(older));
        self.begin_here(terminal);
    }

    /// Nobody knows any more where this run begins, so all of it counts.
    pub(crate) fn begin_above(&mut self) {
        self.begins = None;
    }

    pub(crate) fn file(&self) -> Option<&Path> {
        self.keep.as_ref().map(|keep| &*keep.file)
    }

    fn begin_here(&mut self, terminal: &Terminal) {
        self.begins = cursor(terminal)
            .and_then(|(row, _)| track(terminal, row))
            .ok();
    }

    /// Keeps the output elsewhere from now on, or nowhere.
    pub(crate) fn change(&mut self, terminal: &Terminal, keep: Option<Keep>) {
        if self.keep.is_none() && keep.is_some() {
            self.begin_here(terminal);
        }
        self.written.clear();
        self.due = None;
        self.keep = keep;
    }

    pub(crate) fn printed(&mut self) {
        if self.keep.is_some() && self.due.is_none() {
            self.due = Some(Instant::now() + DURING);
        }
    }

    pub(crate) fn prompt(&mut self) {
        if self.due.is_some() {
            self.due = Some(Instant::now() + AFTER);
        }
    }

    /// Writes the output down, up to the prompt if one waits.
    pub(crate) fn save(&mut self, terminal: &Terminal, prompt: Option<&TrackedGridRef>) {
        self.due = None;
        // The next time may do better; output is no reason to stop a session.
        let _lost = self.try_to_save(terminal, prompt).is_err();
    }

    fn try_to_save(
        &mut self,
        terminal: &Terminal,
        prompt: Option<&TrackedGridRef>,
    ) -> Result<(), Error> {
        let Some(keep) = &mut self.keep else {
            return Ok(());
        };
        if is_full_screen(terminal)? {
            return Ok(());
        }
        let begins = self.begins.as_ref().map(row_of).transpose()?.flatten();
        if begins.is_none() {
            // It was cleared away, and what stood above it, too.
            for file in keep.older.drain(..) {
                let _gone = std::fs::remove_file(file).is_err();
            }
        }
        let mut text = text(terminal, begins.unwrap_or_default(), prompt)?;
        if let Some(believed) = self.turns {
            text = turned::text_back(&text, believed);
        }
        if text != self.written && write(&keep.file, &text).is_ok() {
            self.written = text;
        }
        Ok(())
    }
}

/// Older output as a program would print it, with nothing in it that acts.
pub(crate) fn dimmed(older: &str) -> Vec<u8> {
    if older.is_empty() {
        return Vec::new();
    }
    let mut bytes = b"\x1b[2m".to_vec();
    for letter in older.chars() {
        match letter {
            '\n' => bytes.extend(b"\r\n"),
            _ if letter.is_control() && letter != '\t' => {}
            _ => bytes.extend(letter.encode_utf8(&mut [0; 4]).bytes()),
        }
    }
    if !older.ends_with('\n') {
        bytes.extend(b"\r\n");
    }
    bytes.extend(b"\x1b[0m");
    bytes
}

/// The rows from one on, with wrapped ones joined, each line with its end.
fn text(terminal: &Terminal, first: u32, prompt: Option<&TrackedGridRef>) -> Result<String, Error> {
    let rows = u32::try_from(terminal.total_rows()?).unwrap_or(u32::MAX);
    let end = match prompt.map(row_of).transpose()?.flatten() {
        Some(prompt) => prompt,
        None => cursor(terminal)?.0 + 1,
    };
    let first = first.max(rows.saturating_sub(MOST_ROWS));
    if end <= first {
        return Ok(String::new());
    }
    let place = |x, y| terminal.grid_ref(Point::Screen(PointCoordinate { x, y }));
    let last_cell = terminal.cols()?.saturating_sub(1);
    let rows = Selection::new(place(0, first)?, place(last_cell, end - 1)?, false);
    let options = FormatOptions::new()
        .with_unwrap(true)
        .with_trim(true)
        .with_selection(&rows);
    let bytes = terminal.format_selection_alloc(options)?;
    let mut text = bytes.map_or_else(String::new, |bytes| {
        String::from_utf8_lossy(&bytes).trim_end().to_owned()
    });
    if text.len() > MOST_BYTES {
        let from = text.len() - MOST_BYTES;
        let line = text.as_bytes()[from..].iter().position(|b| *b == b'\n');
        text = line.map_or_else(String::new, |line| text[from + line + 1..].to_owned());
    }
    if !text.is_empty() {
        text.push('\n');
    }
    Ok(text)
}

/// Writes a file only its owner can read, so that it is never there by half.
fn write(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        private::folder(folder)?;
    }
    let draft = file.with_extension("draft");
    private::file()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&draft)?
        .write_all(text.as_bytes())?;
    std::fs::rename(&draft, file)
}
