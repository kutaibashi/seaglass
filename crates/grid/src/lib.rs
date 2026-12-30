//! The plain data one terminal screen is made of.
//!
//! Text is kept in the order the program sent it. Nothing here knows about
//! Arabic, programs or drawing.

use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

mod status;
mod typed;

pub use status::{Kind, Report, State};
pub use typed::Typed;

/// Who wrote a cell, as marked by the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    /// Written by a program, or not marked.
    #[default]
    Output,
    /// Part of the shell's prompt.
    Prompt,
    /// Typed by the person at the prompt.
    Input,
}

/// One cell of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cell {
    /// Where the cell's text starts, in bytes of [`Line::text`].
    pub at: u32,
    /// Columns the cell's letter takes. 0 marks the second half of a wide letter.
    pub width: u8,
    /// Index into [`Line::looks`].
    pub look: u16,
    /// Who wrote the cell.
    pub role: Role,
}

/// The line under a letter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Underline {
    /// No line.
    #[default]
    None,
    /// One straight line.
    Single,
    /// Two lines.
    Double,
    /// A wave, as editors mark mistakes.
    Curly,
    /// A row of dots.
    Dotted,
    /// A row of dashes.
    Dashed,
}

/// Colours and styles of a cell. `None` means the window's own colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "these are independent on/off styles, as the terminal defines them"
)]
pub struct Look {
    /// Text colour.
    pub fg: Option<[u8; 3]>,
    /// Background colour.
    pub bg: Option<[u8; 3]>,
    /// Bold.
    pub bold: bool,
    /// Dimmed.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// Text and background colours are exchanged.
    pub inverse: bool,
    /// Not to be shown, as programs ask for some secrets.
    pub hidden: bool,
    /// Struck through.
    pub strike: bool,
    /// The line under it.
    pub underline: Underline,
    /// Colour of that line. `None` means the colour of the text.
    pub line: Option<[u8; 3]>,
    /// Part of a link with a hidden address.
    pub link: bool,
}

/// One row of the screen. An empty cell is one space in the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The text of all cells, in the order it was sent.
    pub text: String,
    /// One entry per column.
    pub cells: Vec<Cell>,
    /// The looks the cells refer to.
    pub looks: Vec<Look>,
    /// The engine continued this line on the next row because it was full.
    pub wraps: bool,
}

impl Line {
    /// The bytes of `text` that cell `index` covers. Empty past the end.
    #[must_use]
    pub fn bytes_of(&self, index: usize) -> Range<usize> {
        let end = self.text.len();
        let start = |i: usize| self.cells.get(i).map_or(end, |cell| cell.at as usize);
        start(index)..start(index + 1)
    }

    /// The text of cell `index`. Empty past the end.
    #[must_use]
    pub fn text_of(&self, index: usize) -> &str {
        self.text.get(self.bytes_of(index)).unwrap_or_default()
    }

    /// The look of cell `index`.
    #[must_use]
    pub fn look_of(&self, index: usize) -> Look {
        self.cells
            .get(index)
            .and_then(|cell| self.looks.get(usize::from(cell.look)))
            .copied()
            .unwrap_or_default()
    }
}

/// Where the cursor is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// Row, from the top of the visible part.
    pub row: u16,
    /// Column.
    pub cell: u16,
    /// Whether the program shows it.
    pub visible: bool,
    /// A full-screen program asked for a block, as editors do to say that
    /// letters are commands. Everywhere else the cursor is a bar.
    pub block: bool,
}

/// Cells of one row that fit what somebody looks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Row, from the top of the visible part.
    pub row: u16,
    /// Its cells.
    pub cells: Range<u16>,
    /// The person is at this one now.
    pub current: bool,
}

/// The pixels of a picture.
#[derive(Clone, Debug)]
pub struct Image {
    /// Another number whenever the pixels are others.
    pub serial: u64,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Red, green, blue and strength of every pixel, row by row.
    pub pixels: Vec<u8>,
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.serial == other.serial
    }
}

impl Eq for Image {}

/// What a picture lies over and under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// Under the coloured grounds of the cells.
    UnderGrounds,
    /// Over the grounds and under the letters.
    UnderText,
    /// Over the letters.
    OverText,
}

/// A picture somewhere on the screen. It may reach past every edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// What it shows.
    pub image: Arc<Image>,
    /// What it lies over and under.
    pub layer: Layer,
    /// The cell of its top left corner. Negative before the first one.
    pub cell: i32,
    /// The row of that corner, from the top of the visible part.
    pub row: i32,
    /// How far into that cell it begins, in pixels.
    pub offset: (u32, u32),
    /// How wide and high it is drawn, in pixels.
    pub size: (u32, u32),
    /// The width and height of a cell in these pixels. Never 0.
    pub cell_px: (u32, u32),
    /// The part of the image to show: left, top, width and height.
    pub part: [u32; 4],
}

/// Which part of all the output is visible.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bar {
    /// All rows there are.
    pub total: u32,
    /// How many of them are above the visible part.
    pub above: u32,
}

/// A command that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    /// The row where its prompt begins, in all of the output.
    pub row: u32,
    /// What it ended with.
    pub code: i32,
    /// When it began.
    pub at: SystemTime,
    /// How long it ran.
    pub took: Duration,
}

/// The command whose output is visible while its own row is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnTop {
    /// The row where its prompt begins, in all of the output.
    pub row: u32,
    /// The first line of what was typed.
    pub line: String,
}

/// What is visible of a session at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    /// The visible rows. Rows that did not change are the same objects as before.
    pub lines: Vec<Arc<Line>>,
    /// Each row's identity, which stays with it when it moves.
    pub ids: Vec<[u64; 2]>,
    /// The cursor, when it is in the visible part.
    pub cursor: Option<Cursor>,
    /// The selected cells of each row, if it has any.
    pub selected: Vec<Option<Range<u16>>>,
    /// The pictures, the lowest first.
    pub pictures: Vec<Picture>,
    /// Where a text fits that somebody looks for.
    pub found: Vec<Found>,
    /// For every row, whether it is part of a list, such as the output of `ls`.
    pub listing: Vec<bool>,
    /// Width in cells.
    pub cols: u16,
    /// Where these rows are in all of the output.
    pub bar: Bar,
    /// The commands that failed, those above and below the visible part, too.
    pub failed: Vec<Failed>,
    /// The command to show above the first row, if that is wanted.
    pub on_top: Option<OnTop>,
    /// The command that is being typed, if that is wanted.
    pub typed: Option<Typed>,
    /// The program puts mixed text in order itself; show it as it came.
    pub as_received: bool,
    /// What the program calls itself, on one line. Never trust or run it.
    pub title: String,
    /// What the program says about its work.
    pub status: Option<Report>,
}
