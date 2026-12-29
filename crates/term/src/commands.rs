//! Finds commands and what they printed, by the marks a shell puts around them.

use ghostty_vt::screen::{CellSemanticContent, RowSemanticPrompt, TrackedGridRef};
use ghostty_vt::selection::{FormatOptions, Selection};
use ghostty_vt::terminal::{Point, PointCoordinate, PointSpace, ScrollViewport};
use ghostty_vt::{Error, Terminal};

use crate::listings::{cursor, row_of};
use crate::mouse::is_full_screen;

/// Puts the command some places further on at the top. Up is negative. Before
/// the first one it stays; after the last one comes the end.
pub(crate) fn go_to_command(terminal: &mut Terminal, places: i32) -> Result<(), Error> {
    let top = u32::try_from(terminal.scrollbar()?.offset).unwrap_or(u32::MAX);
    let rows = u32::try_from(terminal.total_rows()?).unwrap_or(u32::MAX);
    let mut row = top;
    let mut left = places.unsigned_abs();
    let mut found = None;
    while left > 0 {
        let next = if places < 0 {
            row.checked_sub(1)
        } else {
            row.checked_add(1).filter(|next| *next < rows)
        };
        let Some(next) = next else { break };
        row = next;
        if begins_a_prompt(terminal, row)? {
            found = Some(row);
            left -= 1;
        }
    }
    match found.and_then(|row| usize::try_from(row).ok()) {
        Some(row) => terminal.scroll_viewport(ScrollViewport::Row(row)),
        None if places > 0 => terminal.scroll_viewport(ScrollViewport::Bottom),
        None => {}
    }
    Ok(())
}

/// Marks what the last command printed, and returns it. A command that printed
/// nothing is passed over. Empty when there is no such output.
///
/// `begins` is where the output of this session starts, below what was kept of
/// earlier ones. `marked` says that the shell tells of its commands.
pub(crate) fn take_last_output(
    terminal: &mut Terminal,
    begins: Option<&TrackedGridRef>,
    marked: bool,
) -> Result<String, Error> {
    let Some((output, text)) = last_output(terminal, begins, marked)? else {
        return Ok(String::new());
    };
    terminal.set_selection(Some(&output))?;
    Ok(text)
}

/// The same without marking it.
pub(crate) fn last_output<'t>(
    terminal: &'t Terminal,
    begins: Option<&TrackedGridRef>,
    marked: bool,
) -> Result<Option<(Selection<'t>, String)>, Error> {
    if is_full_screen(terminal)? {
        return Ok(None);
    }
    let begins = begins.map(row_of).transpose()?.flatten();
    let mut told = marked;
    let mut row = Some(cursor(terminal)?.0);
    while let Some(here) = row.filter(|row| *row >= begins.unwrap_or_default()) {
        row = here.checked_sub(1);
        if !is_output(terminal, here)? {
            told = true;
            continue;
        }
        let place = terminal.grid_ref(at(here))?;
        let Some(output) = terminal.select_output(place)? else {
            continue;
        };
        let first = terminal
            .point_from_grid_ref(&output.start(), PointSpace::Screen)?
            .map_or(0, |first| first.y);
        row = first.min(here).checked_sub(1);
        let of_a_command = match first.checked_sub(1) {
            Some(above) => !is_output(terminal, above)?,
            // Its command has left at the top, and so has the beginning.
            None => begins.is_none() && told,
        };
        if !of_a_command {
            continue;
        }
        let options = FormatOptions::new()
            .with_unwrap(true)
            .with_trim(true)
            .with_selection(&output);
        let Some(bytes) = terminal.format_selection_alloc(options)? else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let text = text.trim_end();
        if !text.is_empty() {
            return Ok(Some((output, text.to_owned())));
        }
    }
    Ok(None)
}

/// All of the text from the first row to the last, without the blanks behind it.
pub(crate) fn everything(terminal: &Terminal) -> Result<String, Error> {
    let rows = u32::try_from(terminal.total_rows()?).unwrap_or(u32::MAX);
    let last = Point::Screen(PointCoordinate {
        x: terminal.cols()?.saturating_sub(1),
        y: rows.saturating_sub(1),
    });
    let whole = Selection::new(terminal.grid_ref(at(0))?, terminal.grid_ref(last)?, false);
    let options = FormatOptions::new()
        .with_unwrap(true)
        .with_trim(true)
        .with_selection(&whole);
    let bytes = terminal.format_selection_alloc(options)?;
    let text = bytes.map_or_else(String::new, |bytes| {
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let text = text.trim_end();
    Ok(if text.is_empty() {
        String::new()
    } else {
        format!("{text}\n")
    })
}

fn at(row: u32) -> Point {
    Point::Screen(PointCoordinate { x: 0, y: row })
}

fn begins_a_prompt(terminal: &Terminal, row: u32) -> Result<bool, Error> {
    let row = terminal.grid_ref(at(row))?.row()?;
    Ok(row.semantic_prompt()? == RowSemanticPrompt::Prompt)
}

/// Whether a row is neither part of a prompt nor of what was typed there.
pub(crate) fn is_output(terminal: &Terminal, row: u32) -> Result<bool, Error> {
    let place = terminal.grid_ref(at(row))?;
    Ok(place.row()?.semantic_prompt()? == RowSemanticPrompt::None
        && place.cell()?.semantic_content()? == CellSemanticContent::Output)
}
