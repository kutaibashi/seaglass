//! Looks for a text in the output of a session.

use std::ops::Range;
use std::time::{Duration, Instant};

use find::Sought;
use ghostty_vt::screen::TrackedGridRef;
use ghostty_vt::selection::{FormatOptions, Selection};
use ghostty_vt::terminal::{Point, PointCoordinate, ScrollViewport};
use ghostty_vt::{Error, Terminal};
use grid::{Found, Screen};

use crate::listings::{row_of, track};

/// How soon it looks again after something was printed.
const AFTER_OUTPUT: Duration = Duration::from_millis(250);

/// How often a text was found, and which one the person is at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Matches {
    /// All of them.
    pub count: u32,
    /// Counted from the top, from 1. 0 when there is none.
    pub current: u32,
    /// Nothing can be found, because no pattern can be made of the text.
    pub wrong: bool,
}

/// Where a match begins: its row in all of the output, and the byte in it.
type Place = (u32, usize);

/// One search, while the person looks at it.
pub(crate) struct Search {
    text: String,
    pattern: bool,
    /// `None` when nothing can fit.
    phrase: Option<Sought>,
    /// From the top.
    places: Vec<Place>,
    current: Option<usize>,
    /// The row of the current one, which moves with its text.
    held: Option<TrackedGridRef>,
    /// Whether the program turns text around, as in [`turned`].
    pub(crate) turns: Option<bool>,
    /// When to look again.
    pub(crate) due: Option<Instant>,
}

impl Search {
    pub(crate) fn new() -> Self {
        Self {
            text: String::new(),
            pattern: false,
            phrase: None,
            places: Vec::new(),
            current: None,
            held: None,
            turns: None,
            due: None,
        }
    }

    pub(crate) fn matches(&self) -> Matches {
        let number = |many: usize| u32::try_from(many).unwrap_or(u32::MAX);
        Matches {
            count: number(self.places.len()),
            current: self.current.map_or(0, |at| number(at + 1)),
            wrong: self.pattern && self.phrase.is_none() && !self.text.is_empty(),
        }
    }

    /// Something was printed.
    pub(crate) fn printed(&mut self) {
        self.due
            .get_or_insert_with(|| Instant::now() + AFTER_OUTPUT);
    }

    /// Looks for a text, goes on by some places, and shows where that is.
    pub(crate) fn find(
        &mut self,
        terminal: &mut Terminal,
        text: &str,
        pattern: bool,
        step: i32,
    ) -> Result<(), Error> {
        if text != self.text || pattern != self.pattern {
            text.clone_into(&mut self.text);
            self.pattern = pattern;
            self.phrase = Sought::new(text, pattern);
        }
        self.look(terminal)?;
        let count = self.places.len();
        if let Some(at) = self.current.filter(|_| step != 0) {
            // Beyond the last one comes the first.
            let step = step.rem_euclid(i32::try_from(count).unwrap_or(i32::MAX));
            self.current = Some((at + usize::try_from(step).unwrap_or_default()) % count);
        }
        self.hold(terminal)?;
        let Some((row, _)) = self.place() else {
            return Ok(());
        };
        let height = usize::from(terminal.rows()?);
        let top = usize::try_from(terminal.scrollbar()?.offset).unwrap_or_default();
        let row = usize::try_from(row).unwrap_or(usize::MAX);
        if !(top..top + height).contains(&row) {
            terminal.scroll_viewport(ScrollViewport::Row(row.saturating_sub(height / 2)));
        }
        Ok(())
    }

    /// Looks again. The person stays where they are.
    pub(crate) fn look(&mut self, terminal: &Terminal) -> Result<(), Error> {
        self.due = None;
        let row = self.held.as_ref().map(row_of).transpose()?.flatten();
        let before = row.zip(self.place().map(|(_, byte)| byte));
        self.places = match &self.phrase {
            Some(phrase) => places(terminal, phrase, self.turns)?,
            None => Vec::new(),
        };
        let last = self.places.len().checked_sub(1);
        self.current = match before {
            // The same one, or the nearest above it.
            Some(before) => last.map(|_| {
                let after = self.places.partition_point(|place| *place <= before);
                after.saturating_sub(1)
            }),
            None => last,
        };
        self.hold(terminal)
    }

    fn place(&self) -> Option<Place> {
        self.current.and_then(|at| self.places.get(at)).copied()
    }

    fn hold(&mut self, terminal: &Terminal) -> Result<(), Error> {
        if let Some((row, _)) = self.place() {
            self.held = Some(track(terminal, row)?);
        }
        Ok(())
    }

    /// What fits in the visible part.
    pub(crate) fn visible(
        &self,
        terminal: &Terminal,
        screen: &Screen,
    ) -> Result<Vec<Found>, Error> {
        let Some(phrase) = &self.phrase else {
            return Ok(Vec::new());
        };
        let top = u32::try_from(terminal.scrollbar()?.offset).unwrap_or(u32::MAX);
        let held = self.held.as_ref().map(row_of).transpose()?.flatten();
        let current = held.zip(self.place().map(|(_, byte)| byte));
        let mut found = Vec::new();
        let mut first = 0;
        while first < screen.lines.len() {
            let wraps = |line: &std::sync::Arc<grid::Line>| line.wraps;
            let more = screen.lines[first..]
                .iter()
                .take_while(|line| wraps(line))
                .count();
            let end = (first + more + 1).min(screen.lines.len());
            let texts: Vec<&str> = screen.lines[first..end]
                .iter()
                .map(|line| &*line.text)
                .collect();
            for place in phrase.places(&texts.concat()) {
                let mut begins = 0;
                let mut is_current = None;
                for (row, text) in (first..).zip(&texts) {
                    let part = place.start.max(begins)..place.end.min(begins + text.len());
                    if part.start < part.end {
                        let here = u32::try_from(row).unwrap_or(u32::MAX).saturating_add(top);
                        let is_current =
                            *is_current.get_or_insert(current == Some((here, part.start - begins)));
                        found.push(Found {
                            row: u16::try_from(row).unwrap_or(u16::MAX),
                            cells: cells(
                                &screen.lines[row],
                                part.start - begins..part.end - begins,
                            ),
                            current: is_current,
                        });
                    }
                    begins += text.len();
                }
            }
            first = end;
        }
        Ok(found)
    }
}

/// The cells that hold a part of the text of a row.
fn cells(line: &grid::Line, part: Range<usize>) -> Range<u16> {
    let holds = |cell: &usize| line.bytes_of(*cell).end > part.start;
    let first = (0..line.cells.len())
        .find(holds)
        .unwrap_or(line.cells.len());
    let more = (first..line.cells.len()).take_while(|cell| line.bytes_of(*cell).start < part.end);
    let last = first + more.count();
    u16::try_from(first).unwrap_or(u16::MAX)..u16::try_from(last).unwrap_or(u16::MAX)
}

/// How often something is in the output.
pub(crate) fn count(
    terminal: &Terminal,
    text: &str,
    pattern: bool,
    turns: Option<bool>,
) -> Result<u32, Error> {
    let places = match Sought::new(text, pattern) {
        Some(sought) => places(terminal, &sought, turns)?.len(),
        None => 0,
    };
    Ok(u32::try_from(places).unwrap_or(u32::MAX))
}

/// Every place in the output where a phrase begins, from the top.
fn places(terminal: &Terminal, phrase: &Sought, turns: Option<bool>) -> Result<Vec<Place>, Error> {
    let mut places = Vec::new();
    each_line(terminal, turns, |begins, line| {
        for at in phrase.places(line) {
            let known = begins.partition_point(|(_, begin)| *begin <= at.start);
            let (row, begin) = begins[known - 1];
            places.push((row, at.start - begin));
        }
    })?;
    Ok(places)
}

/// Goes through every line of the output from the top. Comes with its rows, and
/// where each begins in it. `turns` says whether the program turns text around.
pub(crate) fn each_line(
    terminal: &Terminal,
    turns: Option<bool>,
    mut look: impl FnMut(&[(u32, usize)], &str),
) -> Result<(), Error> {
    let rows = u32::try_from(terminal.total_rows()?).unwrap_or(u32::MAX);
    let cols = terminal.cols()?;
    let place = |x, y| terminal.grid_ref(Point::Screen(PointCoordinate { x, y }));
    let all = Selection::new(
        place(0, 0)?,
        place(cols.saturating_sub(1), rows.saturating_sub(1))?,
        false,
    );
    let options = FormatOptions::new()
        .with_unwrap(false)
        .with_trim(true)
        .with_selection(&all);
    let Some(bytes) = terminal.format_selection_alloc(options)? else {
        return Ok(());
    };
    let output = String::from_utf8_lossy(&bytes);
    let mut line = String::new();
    let mut begins: Vec<(u32, usize)> = Vec::new();
    for (row, text) in (0..rows).zip(output.lines()) {
        begins.push((row, line.len()));
        match turns {
            Some(believed) => line.push_str(&turned::text_back(text, believed)),
            None => line.push_str(text),
        }
        if place(0, row)?.row()?.is_wrapped()? {
            // A blank at the end of a full row was trimmed.
            if place(cols.saturating_sub(1), row)?.cell()?.codepoint()? == 0x20 {
                line.push(' ');
            }
            continue;
        }
        look(&begins, &line);
        line.clear();
        begins.clear();
    }
    Ok(())
}
