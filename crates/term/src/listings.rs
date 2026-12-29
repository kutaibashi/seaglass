//! Remembers which rows the listing commands printed.

use std::collections::VecDeque;

use ghostty_vt::screen::TrackedGridRef;
use ghostty_vt::terminal::{Point, PointCoordinate, PointSpace};
use ghostty_vt::{Error, Terminal};

use crate::mouse::is_full_screen;

/// Older ones count as ordinary output.
const MOST: usize = 100;

/// The rows of one command. They move with their text.
struct Listing {
    first: TrackedGridRef,
    /// `None` while it still prints.
    last: Option<TrackedGridRef>,
}

#[derive(Default)]
pub(crate) struct Listings {
    all: VecDeque<Listing>,
}

impl Listings {
    /// A listing command starts to print where the cursor is.
    pub(crate) fn start(&mut self, terminal: &Terminal) -> Result<(), Error> {
        if self.all.len() == MOST {
            self.all.pop_front();
        }
        self.all.push_back(Listing {
            first: track(terminal, cursor(terminal)?.0)?,
            last: None,
        });
        Ok(())
    }

    /// The command has ended.
    pub(crate) fn end(&mut self, terminal: &Terminal) -> Result<(), Error> {
        let Some(mut listing) = self.all.pop_back_if(|listing| listing.last.is_none()) else {
            return Ok(());
        };
        let (row, cell) = cursor(terminal)?;
        // The cursor mostly waits in the row below.
        let last = if cell == 0 {
            row.checked_sub(1)
        } else {
            Some(row)
        };
        let first = row_of(&listing.first)?.unwrap_or_default();
        if let Some(last) = last.filter(|last| *last >= first) {
            listing.last = Some(track(terminal, last)?);
            self.all.push_back(listing);
        }
        Ok(())
    }

    /// A prompt appears. Whatever was at or below it has been wiped away.
    pub(crate) fn prompt(&mut self, terminal: &Terminal) -> Result<(), Error> {
        let (prompt, _) = cursor(terminal)?;
        let mut kept = VecDeque::with_capacity(self.all.len());
        for mut listing in self.all.drain(..) {
            let last = listing.last.as_ref().map(row_of).transpose()?.flatten();
            let first = row_of(&listing.first)?.unwrap_or_default();
            let Some(last) = last.filter(|_| first < prompt) else {
                continue;
            };
            if last >= prompt {
                listing.last = Some(track(terminal, prompt - 1)?);
            }
            kept.push_back(listing);
        }
        self.all = kept;
        Ok(())
    }

    /// For every visible row, whether it belongs to a listing.
    pub(crate) fn rows(&self, terminal: &Terminal) -> Result<Vec<bool>, Error> {
        let height = terminal.rows()?;
        if is_full_screen(terminal)? {
            // `git log` shows its list in a pager.
            let running = self.all.back().is_some_and(|last| last.last.is_none());
            return Ok(vec![running; usize::from(height)]);
        }
        let mut rows = vec![false; usize::from(height)];
        if self.all.is_empty() {
            return Ok(rows);
        }
        let top = u32::try_from(terminal.scrollbar()?.offset).unwrap_or(u32::MAX);
        for listing in &self.all {
            // The first rows may have left the scrollback already.
            let first = row_of(&listing.first)?.unwrap_or_default();
            let last = match &listing.last {
                Some(last) => row_of(last)?,
                None => Some(cursor(terminal)?.0),
            };
            let Some(last) = last.filter(|last| *last >= top) else {
                continue;
            };
            for (row, listed) in (top..).zip(&mut rows) {
                *listed |= (first..=last).contains(&row);
            }
        }
        Ok(rows)
    }
}

/// The row, counted from the start of the scrollback.
pub(crate) fn row_of(place: &TrackedGridRef) -> Result<Option<u32>, Error> {
    Ok(place.point(PointSpace::Screen)?.map(|point| point.y))
}

/// The row, counted likewise, and the cell of the cursor.
pub(crate) fn cursor(terminal: &Terminal) -> Result<(u32, u16), Error> {
    let cell = terminal.cursor_x()?;
    let here = terminal.grid_ref(Point::Active(PointCoordinate {
        x: cell,
        y: u32::from(terminal.cursor_y()?),
    }))?;
    let row = terminal
        .point_from_grid_ref(&here, PointSpace::Screen)?
        .map_or(0, |point| point.y);
    Ok((row, cell))
}

pub(crate) fn track(terminal: &Terminal, row: u32) -> Result<TrackedGridRef, Error> {
    terminal.track_grid_ref(Point::Screen(PointCoordinate { x: 0, y: row }))
}
