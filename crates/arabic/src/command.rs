//! Commands and sentences at the left that hold Arabic. Where nothing in them is a
//! column, their letters need not keep to the boxes of the terminal.

use std::ops::Range;

use grid::{Line, Role};

use crate::letters::{Script, script};
use crate::regions::Region;

/// So many blanks lie between a command and what a shell puts at the right edge.
const APART: usize = 3;

/// The cells of a line that hold a typed command, up to the edge or to whatever
/// stands behind it.
pub(crate) fn typed(line: &Line) -> Range<usize> {
    let is_input = |cell: &grid::Cell| cell.role == Role::Input;
    let Some(start) = line.cells.iter().position(is_input) else {
        return 0..0;
    };
    let mut blanks = 0;
    for (at, cell) in line.cells.iter().enumerate().skip(start) {
        if is_blank(line, at) {
            blanks += 1;
        } else if !is_input(cell) || blanks >= APART {
            return start..at;
        } else {
            blanks = 0;
        }
    }
    start..line.cells.len()
}

/// The parts of some printed cells that hold Arabic and no column: two blanks may
/// part columns, and so does a bar.
pub(crate) fn printed(line: &Line, cells: Range<usize>) -> Vec<Range<usize>> {
    let is_bar = |at: usize| {
        let alone =
            |at: Option<usize>| at.is_none_or(|at| !cells.contains(&at) || is_blank(line, at));
        line.text_of(at) == "|" && alone(at.checked_sub(1)) && alone(Some(at + 1))
    };
    let mut parts = Vec::new();
    let mut start = cells.start;
    let mut blanks = 0;
    for at in cells.clone() {
        if is_blank(line, at) {
            blanks += 1;
            continue;
        }
        if blanks >= 2 || is_bar(at) {
            parts.push(start..at);
            start = at;
        }
        if is_bar(at) {
            parts.push(at..at + 1);
            start = at + 1;
        }
        blanks = 0;
    }
    parts.push(start..cells.end);
    parts.retain(|part| {
        let bytes = line.bytes_of(part.start).start..line.bytes_of(part.end).start;
        line.text[bytes].contains(|letter| script(letter) == Script::Rtl)
    });
    parts
}

/// Whether a line points at places in the one above it, as compilers do.
pub(crate) fn points(line: &Line) -> bool {
    let text = line.text.trim_start_matches(|letter: char| {
        letter.is_whitespace() || letter.is_ascii_digit() || matches!(letter, '|' | '│' | ':')
    });
    text.starts_with(['^', '~'])
}

/// How many cells of the last word of a typed line stand in the row above, if
/// the whole word may be drawn below. `lent` are the last cells of this line
/// that its next row draws.
pub(crate) fn led(above: &Line, line: &Line, lent: usize) -> Option<usize> {
    let columns = above.cells.len();
    let (upper, lower) = (typed(above), typed(line));
    let holds_arabic = |line: &Line, cells: &Range<usize>| {
        line.text[line.bytes_of(cells.start).start..line.bytes_of(cells.end).start]
            .contains(|letter| script(letter) == Script::Rtl)
    };
    let goes_on = above.wraps && upper.end == columns && lower.start == 0 && !lower.is_empty();
    if !goes_on || !(holds_arabic(above, &upper) || holds_arabic(line, &lower)) {
        return None;
    }
    if is_blank(above, columns - 1) || is_blank(line, 0) {
        return None;
    }
    let start = (upper.start..columns)
        .rev()
        .find(|cell| is_blank(above, *cell))?
        + 1;
    let many = columns - start;
    let used = (0..line.cells.len() - lent)
        .rev()
        .find(|cell| !is_blank(line, *cell))?
        + 1;
    // A long path would leave a hole behind.
    let fits = many * CELL + width_of(line, 0..used) <= columns * CELL;
    (many <= columns / 2 && fits).then_some(many)
}

/// A line with the last cells of the one above in front of it, and without its
/// own last ones.
pub(crate) fn moved(line: &Line, above: Option<(&Line, usize)>, lent: usize) -> Line {
    let mut new = Line {
        looks: line.looks.clone(),
        wraps: line.wraps,
        ..Line::default()
    };
    if let Some((above, led)) = above {
        let known = u16::try_from(new.looks.len()).unwrap_or(u16::MAX);
        new.looks.extend(&above.looks);
        for cell in above.cells.len() - led..above.cells.len() {
            push(&mut new, above, cell, known);
        }
    }
    let kept = line.cells.len() - lent;
    for cell in 0..kept {
        push(&mut new, line, cell, 0);
    }
    for cell in &line.cells[kept..] {
        let at = u32::try_from(new.text.len()).unwrap_or(u32::MAX);
        new.cells.push(grid::Cell {
            at,
            width: 1,
            ..*cell
        });
        new.text.push(' ');
    }
    new
}

fn push(new: &mut Line, from: &Line, cell: usize, looks: u16) {
    let at = u32::try_from(new.text.len()).unwrap_or(u32::MAX);
    let old = from.cells[cell];
    new.cells.push(grid::Cell {
        at,
        look: old.look.saturating_add(looks),
        ..old
    });
    new.text += from.text_of(cell);
}

/// The regions of a line that has `led` more cells in front.
pub(crate) fn moved_regions(regions: &[Region], led: usize) -> Vec<Region> {
    let led = u16::try_from(led).unwrap_or(u16::MAX);
    let later = |cell: u16| cell.saturating_add(led);
    let mut regions: Vec<Region> = regions
        .iter()
        .map(|region| Region {
            cells: later(region.cells.start)..later(region.cells.end),
            ..region.clone()
        })
        .collect();
    if let Some(first) = regions.first_mut() {
        first.cells.start = 0;
    }
    regions
}

/// Whether a cell holds a blank and nothing else.
pub(crate) fn is_blank(line: &Line, cell: usize) -> bool {
    line.text_of(cell).starts_with(char::is_whitespace)
}

/// The width of a cell in the measure of `width_of`.
pub(crate) const CELL: usize = 100;

/// About how wide some cells of a text with Arabic are drawn, rather too much
/// than too little. The window has the last word: it can set a row a little
/// narrower.
pub(crate) fn width_of(line: &Line, cells: Range<usize>) -> usize {
    const LETTER: usize = 85;
    const BLANK: usize = 45;
    let is_arabic = |cell: usize| {
        let letter = line.text_of(cell).chars().next();
        letter.is_some_and(|letter| script(letter) == Script::Rtl)
    };
    cells
        .map(|cell| {
            let beside = || is_arabic(cell + 1) || cell.checked_sub(1).is_some_and(is_arabic);
            if is_arabic(cell) {
                LETTER
            } else if line.text_of(cell) == " " && beside() {
                BLANK
            } else {
                CELL
            }
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::plain;

    /// A line whose prompt ends behind `|`. The rest was typed.
    fn line(text: &str, cols: usize) -> Line {
        let (prompt, rest) = text.split_once('|').unwrap_or(("", text));
        let mut line = plain(&format!("{prompt}{rest}"), cols);
        let start = prompt.chars().count();
        for (at, cell) in line.cells.iter_mut().enumerate() {
            cell.role = if at < start {
                Role::Prompt
            } else {
                Role::Input
            };
        }
        line.wraps = rest.chars().count() + start == cols;
        line
    }

    #[test]
    fn a_command_ends_at_the_edge_or_before_what_stands_there() {
        assert_eq!(typed(&line("$ |echo a", 20)), 2..20);
        assert_eq!(typed(&line("$ |echo a     12:30", 19)), 2..13);
        assert_eq!(typed(&line("$ |echo a  b", 20)), 2..20);
        assert_eq!(typed(&plain("echo a", 20)), 0..0);
        // What was printed behind it is no part of it.
        let mut mixed = line("$ |echo a (ok)", 20);
        for cell in &mut mixed.cells[9..] {
            cell.role = Role::Output;
        }
        assert_eq!(typed(&mixed), 2..9);
    }

    #[test]
    fn a_cut_word_goes_below_when_there_is_room() {
        let above = line("$ |echo 'مرحبا على W", 19);
        assert!(above.wraps);
        assert_eq!(led(&above, &line("indows'", 19), 0), Some(1));
        // Arabic in the row below is enough.
        let english = line("$ |echo some more wo", 19);
        assert_eq!(led(&english, &line("rds مرحبا", 19), 0), Some(2));
        // No Arabic, no change to what every terminal does.
        assert_eq!(led(&english, &line("rds", 19), 0), None);
        // Nothing is cut here.
        assert_eq!(led(&above, &line(" indows'", 19), 0), None);
        // This row is full of letters that fill their cells.
        let full = line("indows' and some mo", 19);
        assert_eq!(led(&above, &full, 0), None);
        assert_eq!(led(&above, &full, 2), Some(1));
        // The word is all there is, or most of the row.
        let long = line("$ |مرحبا/abcdefghij", 18);
        assert_eq!(led(&long, &line("k", 18), 0), None);
        let long = line("$ |ls مرحبا/abcdefg", 18);
        assert_eq!(led(&long, &line("k", 18), 0), None);
        // It was printed and not typed.
        let mut printed = plain("echo 'مرحبا على W", 17);
        printed.wraps = true;
        assert_eq!(led(&printed, &plain("indows'", 17), 0), None);
    }

    #[test]
    fn a_moved_line_keeps_its_letters_and_looks() {
        let above = crate::testing::painted("ab نص", 5, |cell| cell == 4);
        let line = plain("ف cd ef", 7);
        let new = moved(&line, Some((&above, 2)), 2);
        assert_eq!(new.text, "نصف cd   ");
        assert_eq!(new.cells.len(), 9);
        assert!(new.look_of(1).bold && !new.look_of(0).bold && !new.look_of(2).bold);
        assert_eq!(new.text_of(2), "ف");
        assert_eq!(moved(&line, None, 0), line);
    }
}
