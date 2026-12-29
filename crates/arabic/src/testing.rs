//! Lines for the tests, without a terminal engine.

use grid::{Cell, Line, Look};

use crate::letters::is_mark;

/// A line of `cols` cells. Letters whose place `coloured` accepts get a look
/// of their own.
pub(crate) fn painted(text: &str, cols: usize, coloured: impl Fn(usize) -> bool) -> Line {
    let bold = Look {
        bold: true,
        ..Look::default()
    };
    let mut line = Line {
        looks: vec![Look::default(), bold],
        ..Line::default()
    };
    let cell = |at: usize, look: u16| Cell {
        at: u32::try_from(at).expect("a short text"),
        width: 1,
        look,
        ..Cell::default()
    };
    for letter in text.chars() {
        if !is_mark(letter) {
            let look = u16::from(coloured(line.cells.len()));
            line.cells.push(cell(line.text.len(), look));
        }
        line.text.push(letter);
    }
    while line.cells.len() < cols {
        line.cells.push(cell(line.text.len(), 0));
        line.text.push(' ');
    }
    line
}

/// A line of `cols` cells in one look.
pub(crate) fn plain(text: &str, cols: usize) -> Line {
    painted(text, cols, |_| false)
}
