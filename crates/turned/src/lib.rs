//! Puts right-to-left text back in its own order, where a program turned it
//! around itself.
//!
//! Claude Code does so on Windows, because the terminals there show letters in
//! the order they come. The first letter of an Arabic line then comes last. This
//! terminal wants the letters in the order they are read in, as from every other
//! program.
//!
//! The way back is guessed and proven: what comes out is turned around as the
//! program does it, and must be what is on the screen.

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

use grid::{Cell, Line, Role};
use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class};

mod words;

/// So many blanks part two texts that stand beside each other.
const GAP: usize = 3;

/// A row in its own order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned {
    /// The row as it is read.
    pub line: Arc<Line>,
    /// For each of its cells, the one of the program that it was.
    pub from: Vec<u16>,
}

impl Turned {
    /// Where some cells of the program are now, from the first to the last.
    #[must_use]
    pub fn now(&self, sent: &Range<u16>) -> Option<Range<u16>> {
        let mut now = (0u16..)
            .zip(&self.from)
            .filter(|(_, from)| sent.contains(from))
            .map(|(cell, _)| cell);
        let first = now.next()?;
        Some(first..now.last().unwrap_or(first) + 1)
    }
}

/// So many texts are remembered.
const MOST: usize = 200;

/// Some texts look the same whichever end was their first. Where somebody types,
/// the cursor tells, and the same text is known when it stands elsewhere.
#[derive(Debug, Default)]
pub struct Memory {
    /// Each text as it was sent, and whether it begins on the right.
    known: VecDeque<(String, bool)>,
}

impl Memory {
    fn get(&self, sent: &str) -> Option<bool> {
        let known = self.known.iter().find(|(text, _)| text == sent);
        known.map(|(_, from_the_right)| *from_the_right)
    }

    fn put(&mut self, sent: String, from_the_right: bool) {
        self.known.retain(|(text, _)| *text != sent);
        self.known.push_front((sent, from_the_right));
        self.known.truncate(MOST);
    }
}

/// The rows of a screen that were turned around, put right. `None` for those that
/// were not. `cursor` is the row and the cell where it stands. From the row
/// `believed` on, the program is known to do it, so a text that could be either was
/// turned.
#[must_use]
pub fn back(
    lines: &[Arc<Line>],
    cursor: Option<(usize, usize)>,
    believed: Option<usize>,
    memory: &mut Memory,
) -> Vec<Option<Turned>> {
    let mut above: Option<Block> = None;
    let mut rows = Vec::with_capacity(lines.len());
    for (row, line) in lines.iter().enumerate() {
        let cursor = cursor.filter(|(at, _)| *at == row).map(|(_, cell)| cell);
        // The shell and whoever types there turn nothing.
        let of_shell = line.cells.iter().any(|cell| cell.role != Role::Output);
        let units = units(line);
        let extent = if of_shell { 0 } else { extent(&units) };
        let believed = believed.is_some_and(|first| row >= first);
        if extent == 0 {
            above = None;
            rows.push(None);
            continue;
        }
        let widest = above.map_or(extent, |above| above.widest.max(extent));
        let room = above.map(|above| widest.saturating_sub(above.end));
        rows.push(row_back(line, &units, cursor, believed, room, memory));
        above = Some(Block {
            end: extent,
            widest,
        });
    }
    rows
}

/// A text that was turned around as a whole, put right.
#[must_use]
pub fn text_back(text: &str, believed: bool) -> String {
    let mut whole = String::with_capacity(text.len());
    for (at, line) in text.split('\n').enumerate() {
        if at > 0 {
            whole.push('\n');
        }
        let units: Vec<Unit<'_>> = letters(line);
        let order = order_of(&units, None, believed, None, &mut Memory::default());
        whole.extend(order.iter().filter_map(|at| units.get(*at)).map(|u| u.text));
    }
    whole
}

/// The rows right above that belong together.
#[derive(Clone, Copy)]
struct Block {
    /// Where the last one ends.
    end: usize,
    /// Where the longest one does.
    widest: usize,
}

/// A letter with its marks, and the cells it takes.
#[derive(Clone, Copy, Debug)]
struct Unit<'a> {
    text: &'a str,
    cell: usize,
    width: usize,
}

impl Unit<'_> {
    fn is_blank(&self) -> bool {
        self.text.chars().all(char::is_whitespace)
    }

    /// Lines around boxes and tables part the texts in them.
    fn is_border(&self) -> bool {
        self.text
            .starts_with(|c: char| matches!(c, '\u{2500}'..='\u{259F}' | '\u{23BF}'))
    }

    /// What Claude Code puts before a message. It is no part of the text.
    fn is_marker(&self) -> bool {
        matches!(self.text, "❯" | "●" | "⏺" | "✻" | "◯" | "☐" | "☒" | "✔")
    }
}

fn units(line: &Line) -> Vec<Unit<'_>> {
    let mut units: Vec<Unit<'_>> = Vec::with_capacity(line.cells.len());
    for (cell, own) in line.cells.iter().enumerate() {
        match units.last_mut() {
            Some(last) if own.width == 0 => last.width += 1,
            _ => units.push(Unit {
                text: line.text_of(cell),
                cell,
                width: 1,
            }),
        }
    }
    units
}

/// The same for a text without cells: marks stay with their letter.
fn letters(text: &str) -> Vec<Unit<'_>> {
    let mut starts: Vec<usize> = Vec::new();
    for (at, letter) in text.char_indices() {
        if starts.is_empty() || bidi_class(letter) != BidiClass::NSM {
            starts.push(at);
        }
    }
    let ends = starts.iter().skip(1).copied().chain([text.len()]);
    (starts.iter().zip(ends).enumerate())
        .map(|(cell, (start, end))| Unit {
            text: &text[*start..end],
            cell,
            width: 1,
        })
        .collect()
}

/// The cell behind the last letter.
fn extent(units: &[Unit<'_>]) -> usize {
    let last = units.iter().rfind(|unit| !unit.is_blank());
    last.map_or(0, |unit| unit.cell + unit.width)
}

fn row_back(
    line: &Line,
    units: &[Unit<'_>],
    cursor: Option<usize>,
    believed: bool,
    room: Option<usize>,
    memory: &mut Memory,
) -> Option<Turned> {
    let order = order_of(units, cursor, believed, room, memory);
    if order.iter().enumerate().all(|(at, from)| at == *from) {
        return None;
    }
    let mut new = Line {
        text: String::with_capacity(line.text.len()),
        cells: Vec::with_capacity(line.cells.len()),
        looks: line.looks.clone(),
        wraps: line.wraps,
    };
    let mut from = Vec::with_capacity(line.cells.len());
    for unit in order.iter().filter_map(|at| units.get(*at)) {
        let at = u32::try_from(new.text.len()).unwrap_or(u32::MAX);
        new.text.push_str(unit.text);
        let end = u32::try_from(new.text.len()).unwrap_or(u32::MAX);
        for cell in unit.cell..unit.cell + unit.width {
            let own = line.cells.get(cell).copied().unwrap_or_default();
            let at = if cell == unit.cell { at } else { end };
            new.cells.push(Cell { at, ..own });
            from.push(u16::try_from(cell).unwrap_or(u16::MAX));
        }
    }
    Some(Turned {
        line: Arc::new(new),
        from,
    })
}

/// For every place, the unit that belongs there.
fn order_of(
    units: &[Unit<'_>],
    cursor: Option<usize>,
    believed: bool,
    room: Option<usize>,
    memory: &mut Memory,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..units.len()).collect();
    let mut is_first = true;
    for mut part in parts(units) {
        let texts: Vec<&str> = units[part.clone()].iter().map(|unit| unit.text).collect();
        // Only the text at the beginning of a row goes on from the row above.
        let room = room.filter(|_| std::mem::take(&mut is_first));
        // While somebody types at the end, a blank for the cursor stands there. Where
        // the text begins on the right, that was turned to the front, and pushed the
        // text one cell on.
        let last = &units[part.end - 1];
        let behind = last.cell + last.width;
        let pushed = cursor.is_some_and(|cell| (last.cell..behind).contains(&cell))
            && part.start >= 2
            && units[part.start - 1].is_blank()
            && !units[part.start - 2].is_marker();
        let sent = texts.concat();
        let from_the_right = match cursor {
            Some(_) if pushed => Some(true),
            Some(cell) if cell == behind => Some(false),
            _ => memory.get(&sent),
        };
        let Some(way) = way_back(&texts, believed, from_the_right, room) else {
            continue;
        };
        if cursor.is_some() && from_the_right == Some(way.from_the_right) {
            memory.put(sent, way.from_the_right);
        }
        let base = part.start;
        let mut own: Vec<usize> = way.order.iter().map(|at| base + at).collect();
        if pushed && way.from_the_right {
            part.start -= 1;
            own.push(part.start);
        }
        order.splice(part, own);
    }
    order
}

/// The texts of a row, without what stands before and between them.
fn parts(units: &[Unit<'_>]) -> Vec<Range<usize>> {
    let mut parts: Vec<Range<usize>> = Vec::new();
    let first = units.iter().position(|unit| !unit.is_blank());
    let begins = first.filter(|at| units[*at].is_marker());
    let mut start = None;
    let mut last = 0;
    let from = begins.map_or(0, |at| at + 1);
    for (at, unit) in units.iter().enumerate().skip(from) {
        let gap = start.is_some() && at - last > GAP;
        if (unit.is_border() || gap)
            && let Some(start) = start.take()
        {
            parts.push(start..last + 1);
        }
        if !unit.is_blank() && !unit.is_border() {
            start.get_or_insert(at);
            last = at;
        }
    }
    if let Some(start) = start {
        parts.push(start..last + 1);
    }
    parts
}

struct Way {
    order: Vec<usize>,
    from_the_right: bool,
}

/// How a text that was turned around comes back in order. `None` when it was not.
fn way_back(
    texts: &[&str],
    believed: bool,
    from_the_right: Option<bool>,
    room: Option<usize>,
) -> Option<Way> {
    let is_rtl = |text: &&str| text.chars().any(|c| is_right_to_left(bidi_class(c)));
    if !texts.iter().any(is_rtl) {
        return None;
    }
    match words::turned(texts) {
        words::Sign::InOrder => return None,
        words::Sign::Unclear if !believed => return None,
        words::Sign::Unclear | words::Sign::Turned => {}
    }
    let guess = |base: Level| {
        let from_the_right = base.is_rtl();
        let mut guesses = vec![turn(texts, Some(base))];
        if from_the_right {
            guesses.push(from_behind(texts));
        }
        let wrong = |order: &Vec<usize>| {
            let now: Vec<&str> = order.iter().map(|at| texts[*at]).collect();
            let again = turn(&now, None);
            let same = again.iter().zip(texts);
            same.filter(|(at, shown)| now[**at] != **shown).count()
        };
        let best = guesses.into_iter().min_by_key(|order| wrong(order))?;
        let faults = wrong(&best);
        let order = best;
        Some((
            faults,
            Way {
                order,
                from_the_right,
            },
        ))
    };
    let (right, left) = (guess(Level::rtl())?, guess(Level::ltr())?);
    if right.0 != left.0 {
        return Some(if right.0 < left.0 { right.1 } else { left.1 });
    }
    // Both would look the same.
    if let Some(from_the_right) = from_the_right {
        return Some(if from_the_right { right.1 } else { left.1 });
    }
    // Nothing begins with what ends a sentence.
    let odd = |way: &Way| {
        let first = way.order.first().and_then(|at| texts[*at].chars().next());
        first.is_some_and(|first| ".,:;!?)]}،؛؟»…".contains(first))
            && !starts_with_a_name(way, texts)
    };
    match (odd(&right.1), odd(&left.1)) {
        (true, false) => return Some(left.1),
        (false, true) => return Some(right.1),
        _ => {}
    }
    // A row goes on only where its first word had no room
    // in the row above.
    let fits = |way: &Way| {
        let words = way.order.iter().map(|at| texts[*at]);
        let first = words.take_while(|text| !text.trim().is_empty()).count();
        room.is_some_and(|room| first < room)
    };
    match (fits(&right.1), fits(&left.1)) {
        (true, false) => return Some(left.1),
        (false, true) => return Some(right.1),
        _ => {}
    }
    let (arabic, others) = words::count(texts);
    Some(if arabic >= others { right.1 } else { left.1 })
}

/// Such as `.gitignore`, where a word follows right behind the full stop.
fn starts_with_a_name(way: &Way, texts: &[&str]) -> bool {
    let mut letters = way.order.iter().map(|at| texts[*at]);
    letters.next() == Some(".")
        && letters
            .next()
            .is_some_and(|next| next.starts_with(|c: char| c.is_ascii_lowercase()))
}

fn is_right_to_left(class: BidiClass) -> bool {
    matches!(class, BidiClass::R | BidiClass::AL)
}

/// Turns a text around as Claude Code does: every letter with its marks has the
/// level of its first sign. Without a direction, the first letter gives it.
fn turn(texts: &[&str], base: Option<Level>) -> Vec<usize> {
    let whole = texts.concat();
    let levels = levels(&whole, base);
    let mut at = 0;
    let mut own: Vec<u8> = Vec::with_capacity(texts.len());
    for text in texts {
        own.push(levels.get(at).map_or(0, Level::number));
        at += text.len();
    }
    let mut order: Vec<usize> = (0..texts.len()).collect();
    turn_by(&mut order, &mut own);
    order
}

fn levels(text: &str, base: Option<Level>) -> Vec<Level> {
    // A sign that ends a paragraph can't stand in a row.
    BidiInfo::new(text, base).levels
}

/// Turns every run of at least a level around, from the highest down to 1.
fn turn_by(order: &mut [usize], levels: &mut [u8]) {
    let highest = levels.iter().copied().max().unwrap_or_default();
    for level in (1..=highest).rev() {
        let mut at = 0;
        while at < levels.len() {
            let run = levels[at..].iter().take_while(|own| **own >= level).count();
            order[at..at + run].reverse();
            levels[at..at + run].reverse();
            at += run.max(1);
        }
    }
}

/// The other guess for a text that begins on the right: all of it turned around,
/// and then its numbers and Latin words again. They know better there what stood
/// before them.
fn from_behind(texts: &[&str]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..texts.len()).rev().collect();
    let now: Vec<&str> = order.iter().map(|at| texts[*at]).collect();
    let whole = now.concat();
    let levels = levels(&whole, Some(Level::rtl()));
    let mut at = 0;
    let mut own: Vec<u8> = Vec::with_capacity(now.len());
    for text in &now {
        own.push(levels.get(at).map_or(1, Level::number));
        at += text.len();
    }
    let mut start = 0;
    while start < own.len() {
        let run = own[start..].iter().take_while(|level| **level >= 2).count();
        order[start..start + run].reverse();
        start += run.max(1);
    }
    order
}

#[cfg(test)]
mod tests;
