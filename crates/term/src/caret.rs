//! Puts the cursor of a shell where the person clicks, by pressing the arrow
//! keys for them. No shell can be told a place.

use ghostty_vt::screen::{CellSemanticContent, CellWide};
use ghostty_vt::terminal::{Point, PointCoordinate, PointSpace};
use ghostty_vt::{Error, Terminal};

use crate::keys::{KeyPress, encode};
use crate::listings::cursor;
use crate::mouse::{At, point};

/// Longer commands are not searched to their end.
const MOST_ROWS: u32 = 500;

const LEFT: u32 = 105;
const RIGHT: u32 = 106;

/// The keys that bring the cursor to a letter of the command being typed, or
/// behind it. None when the click was not at that command.
pub(crate) fn keys_to(terminal: &Terminal, at: At, after: bool) -> Result<Vec<u8>, Error> {
    let clicked = terminal.grid_ref(point(at, terminal)?)?;
    let Some(clicked) = terminal.point_from_grid_ref(&clicked, PointSpace::Screen)? else {
        return Ok(Vec::new());
    };
    let Some(command) = Typed::read(terminal)? else {
        return Ok(Vec::new());
    };
    if !(command.first..=command.last).contains(&clicked.y) {
        return Ok(Vec::new());
    }
    // A wide letter may be clicked in its second cell.
    let to = command.before((clicked.y, clicked.x.saturating_add(1)));
    let on_a_letter = command.is_inside(clicked.y, clicked.x);
    let to = to - usize::from(on_a_letter && !after);
    let from = command.before(cursor(terminal)?);
    let arrow = KeyPress {
        position: if to < from { LEFT } else { RIGHT },
        ..KeyPress::default()
    };
    Ok(encode(&arrow, terminal)?.repeat(to.abs_diff(from)))
}

/// The command at the prompt, as far as it can still be changed.
struct Typed {
    first: u32,
    last: u32,
    /// Where each letter stands. The end of a line counts as one, too.
    letters: Vec<(u32, u16)>,
    /// The cell behind the last letter of each row.
    ends: Vec<u16>,
}

impl Typed {
    fn read(terminal: &Terminal) -> Result<Option<Self>, Error> {
        let here = cursor(terminal)?.0;
        let mut first = here;
        // Lines that were sent already end in a prompt of their own.
        while !Row::read(terminal, first)?.has_prompt {
            match first.checked_sub(1) {
                Some(above) if here - above < MOST_ROWS => first = above,
                _ => return Ok(None),
            }
        }
        let rows = u32::try_from(terminal.total_rows()?).unwrap_or(u32::MAX);
        let mut command = Self {
            first,
            last: first,
            letters: Vec::new(),
            ends: Vec::new(),
        };
        let mut row = Row::read(terminal, first)?;
        loop {
            let y = command.last;
            command.letters.extend(row.letters.iter().map(|x| (y, *x)));
            command.ends.push(row.end);
            let below = y + 1;
            if below >= rows || below - first >= MOST_ROWS {
                break;
            }
            let next = Row::read(terminal, below)?;
            if next.has_prompt || (next.letters.is_empty() && below > here) {
                break;
            }
            if !row.wraps {
                command.letters.push((y, u16::MAX));
            }
            command.last = below;
            row = next;
        }
        Ok(Some(command))
    }

    /// How many letters stand before a place.
    fn before(&self, place: (u32, u16)) -> usize {
        self.letters.partition_point(|letter| *letter < place)
    }

    fn is_inside(&self, row: u32, cell: u16) -> bool {
        let end = usize::try_from(row - self.first)
            .ok()
            .and_then(|row| self.ends.get(row));
        let begins = self.letters.iter().find(|letter| letter.0 == row);
        end.is_some_and(|end| cell < *end) && begins.is_some_and(|first| cell >= first.1)
    }
}

/// What was typed in one row.
#[derive(Default)]
struct Row {
    has_prompt: bool,
    wraps: bool,
    letters: Vec<u16>,
    end: u16,
}

impl Row {
    fn read(terminal: &Terminal, y: u32) -> Result<Self, Error> {
        let mut found = Self::default();
        for x in 0..terminal.cols()? {
            let place = terminal.grid_ref(Point::Screen(PointCoordinate { x, y }))?;
            if x == 0 {
                found.wraps = place.row()?.is_wrapped()?;
            }
            let cell = place.cell()?;
            match cell.semantic_content()? {
                CellSemanticContent::Prompt => {
                    found = Self {
                        has_prompt: true,
                        wraps: found.wraps,
                        ..Self::default()
                    };
                }
                CellSemanticContent::Input if cell.codepoint()? != 0 => {
                    let width = match cell.wide()? {
                        CellWide::Wide => 2,
                        CellWide::Narrow => 1,
                        CellWide::SpacerTail | CellWide::SpacerHead => continue,
                    };
                    found.letters.push(x);
                    found.end = x + width;
                }
                _ => {}
            }
        }
        Ok(found)
    }
}
