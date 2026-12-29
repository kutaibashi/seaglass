//! Splits a line into parts that never mix: borders and gutters that stay
//! where they are, and the texts between them.

use std::ops::Range;

use grid::{Line, Role};

use crate::letters::{Script, script};
use crate::words::{WordKind, words};

/// What a region holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegionKind {
    /// Borders, line numbers and the like, which never move.
    Fixed,
    /// Text, which may have a side.
    Text,
}

/// Neighbouring cells that belong together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    /// The columns it covers.
    pub cells: Range<u16>,
    /// What it holds.
    pub kind: RegionKind,
    /// It has a border on both sides, like a table cell.
    pub bounded: bool,
}

impl Region {
    /// The bytes of the line's text that it covers.
    #[must_use]
    pub fn bytes(&self, line: &Line) -> Range<usize> {
        let start = |cell: u16| line.bytes_of(usize::from(cell)).start;
        start(self.cells.start)..start(self.cells.end)
    }
}

/// The regions of a line, in order. They cover every cell once.
#[must_use]
pub fn regions(line: &Line) -> Vec<Region> {
    let cells = Cells::new(line);
    let fixed = cells.fixed();
    let mut regions = Vec::new();
    let mut start = 0;
    while start < fixed.len() {
        let kind = fixed[start];
        let end = (start..fixed.len())
            .find(|cell| fixed[*cell] != kind)
            .unwrap_or(fixed.len());
        if kind {
            regions.push(region(start..end, RegionKind::Fixed, false));
        } else {
            let mut columns = cells.columns(start..end);
            let bounded = columns.len() == 1
                && start
                    .checked_sub(1)
                    .is_some_and(|before| cells.is_border(before))
                && cells.is_border(end);
            regions.extend(
                columns
                    .drain(..)
                    .map(|column| region(column, RegionKind::Text, bounded)),
            );
        }
        start = end;
    }
    regions
}

fn region(cells: Range<usize>, kind: RegionKind, bounded: bool) -> Region {
    // A terminal is at most 65,535 columns wide.
    let column = |cell: usize| u16::try_from(cell).unwrap_or(u16::MAX);
    Region {
        cells: column(cells.start)..column(cells.end),
        kind,
        bounded,
    }
}

/// Whether a line starts and ends with `|`, as `wp`, `mysql` and Markdown draw
/// the rows of a table.
fn is_table_row(letters: &[char]) -> bool {
    let mut texts = letters.iter().filter(|letter| !letter.is_whitespace());
    texts.next() == Some(&'|') && texts.next_back() == Some(&'|')
}

/// The line, with the first letter of every cell at hand.
struct Cells<'a> {
    line: &'a Line,
    letters: Vec<char>,
    /// The line is a row of a table drawn with `|`.
    bars: bool,
}

impl<'a> Cells<'a> {
    fn new(line: &'a Line) -> Self {
        let letter = |cell| {
            // The second half of a wide letter is not blank.
            line.text_of(cell).chars().next().unwrap_or('\u{FFFC}')
        };
        let letters: Vec<char> = (0..line.cells.len()).map(letter).collect();
        Self {
            line,
            bars: is_table_row(&letters),
            letters,
        }
    }

    fn is_blank(&self, cell: usize) -> bool {
        self.letters.get(cell).is_none_or(|c| c.is_whitespace())
    }

    fn is_border(&self, cell: usize) -> bool {
        match self.letters.get(cell) {
            Some('\u{2500}'..='\u{259F}') => true,
            Some('|') => self.bars && !(cell > 0 && self.letters[cell - 1] == '\\'),
            _ => false,
        }
    }

    /// The shell's own prompt, which typing must not move.
    fn is_prompt(&self, cell: usize) -> bool {
        let role = self.line.cells.get(cell).map(|cell| cell.role);
        role == Some(Role::Prompt) && !self.is_blank(cell)
    }

    /// The first cell from `start` on that is not blank.
    fn next_text(&self, start: usize) -> Option<usize> {
        (start..self.letters.len()).find(|cell| !self.is_blank(*cell))
    }

    /// Which cells never move.
    fn fixed(&self) -> Vec<bool> {
        let is_tree = |cell: usize| self.letters[cell] == '⎿';
        let mut fixed: Vec<bool> = (0..self.letters.len())
            .map(|cell| self.is_border(cell) || is_tree(cell) || self.is_prompt(cell))
            .collect();
        for cell in self.delimiters() {
            fixed[cell] = true;
        }
        if let Some(cells) = self.line_number(&fixed) {
            fixed[cells].fill(true);
        }
        // Blanks belong to the text beside them, or else to the borders.
        let mut start = 0;
        while start < fixed.len() {
            let end = self.next_text(start).unwrap_or(fixed.len());
            let beside_text =
                (start > 0 && !fixed[start - 1]) || (end < fixed.len() && !fixed[end]);
            let line_is_empty = start == 0 && end == fixed.len();
            fixed[start..end].fill(!beside_text && !line_is_empty);
            start = end + 1;
        }
        fixed
    }

    /// The digits at the start of the line, when they number it, with the sign
    /// of a change after them.
    fn line_number(&self, fixed: &[bool]) -> Option<Range<usize>> {
        let start = self.next_text(0)?;
        let digits = self.letters[start..]
            .iter()
            .take_while(|letter| letter.is_ascii_digit())
            .count();
        let end = start + digits;
        let after = self.next_text(end)?;
        if digits == 0 {
            return None;
        }
        if fixed[after] {
            return Some(start..end);
        }
        if after == end {
            return None;
        }
        let look = |cell: usize| self.line.look_of(cell);
        if matches!(self.letters[after], '+' | '-') {
            let text = self.next_text(after + 1)?;
            return (look(start) != look(text)).then_some(start..after + 1);
        }
        (look(start) != look(after)).then_some(start..end)
    }

    /// The commas of a record such as `903,عنوان,مؤلف,2014`.
    fn delimiters(&self) -> Vec<usize> {
        let at = |cell: Option<usize>| cell.and_then(|cell| self.letters.get(cell));
        let digit = |cell| at(cell).is_some_and(char::is_ascii_digit);
        let arabic = |cell| at(cell).is_some_and(|c| script(*c) == Script::Rtl);
        for delimiter in [',', ';'] {
            let places: Vec<usize> = (0..self.letters.len())
                .filter(|cell| self.letters[*cell] == delimiter)
                .filter(|cell| !(digit(cell.checked_sub(1)) && digit(Some(cell + 1))))
                .collect();
            let beside_arabic = places
                .iter()
                .filter(|cell| arabic(cell.checked_sub(1)) || arabic(Some(*cell + 1)))
                .count();
            // After a comma of a sentence comes a blank.
            if beside_arabic >= 2 && places.iter().all(|cell| !self.is_blank(cell + 1)) {
                return places;
            }
        }
        Vec::new()
    }

    /// Splits a text at wide gaps.
    fn columns(&self, cells: Range<usize>) -> Vec<Range<usize>> {
        let mut columns = Vec::new();
        let mut start = cells.start;
        let mut blanks = 0;
        for cell in cells.clone() {
            if self.is_blank(cell) {
                blanks += 1;
                continue;
            }
            let gap = cell - blanks..cell;
            blanks = 0;
            if gap.len() >= 2 && gap.start > cells.start && self.separates(start, &gap) {
                columns.push(start..cell);
                start = cell;
            }
        }
        columns.push(start..cells.end);
        columns
    }

    /// Whether a gap after the text that begins at `start` separates columns.
    fn separates(&self, start: usize, gap: &Range<usize>) -> bool {
        let before =
            &self.line.text[self.line.bytes_of(start).start..self.line.bytes_of(gap.start).start];
        if matches!(&words(before)[..], [only] if only.kind == WordKind::Marker) {
            return false;
        }
        // Two blanks between Arabic words are a slip in a sentence.
        let last = before.chars().rev().find(|c| c.is_alphanumeric());
        let next = self.letters[gap.end];
        let sentence = last.map(script) == Some(Script::Rtl) && script(next) == Script::Rtl;
        gap.len() > 2 || !sentence
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{painted, plain};

    /// Shows regions as text, with fixed ones in brackets.
    fn shown(line: &Line) -> String {
        let mut out = String::new();
        let mut next = 0;
        let mut before = RegionKind::Fixed;
        for region in regions(line) {
            assert_eq!(region.cells.start, next, "regions leave no gap");
            next = region.cells.end;
            let text: String = region
                .cells
                .clone()
                .map(|cell| line.text_of(usize::from(cell)))
                .collect();
            let text = text.trim();
            if !out.is_empty() {
                let two_texts = before == RegionKind::Text && region.kind == RegionKind::Text;
                out += if two_texts { " | " } else { " " };
            }
            before = region.kind;
            match region.kind {
                RegionKind::Fixed => out += &format!("[{text}]"),
                RegionKind::Text => out += text,
            }
        }
        assert_eq!(usize::from(next), line.cells.len(), "every cell is covered");
        out
    }

    fn r(text: &str) -> String {
        shown(&plain(text, 60))
    }

    #[test]
    fn borders_are_fixed() {
        assert_eq!(r("│الاسم       │State       │"), "[│] الاسم [│] State [│]");
        assert_eq!(r("abc │ مرحبا │ ready"), "abc [│] مرحبا [│] ready");
        assert_eq!(r("┌──────┐ ┌────┐"), "[┌──────┐ ┌────┐]");
        assert_eq!(r("├── ملف.txt"), "[├──] ملف.txt");
        assert_eq!(r("  ⎿  $ touch a"), "[⎿] $ touch a");
    }

    #[test]
    fn tables_of_plain_bars_keep_their_bars() {
        // As `wp post list` and `mysql` print them, and Markdown.
        assert_eq!(
            r("| 12 | مرحبا بالعالم | publish |"),
            "[|] 12 [|] مرحبا بالعالم [|] publish [|]"
        );
        assert_eq!(r("  | الاسم | الحالة |"), "[|] الاسم [|] الحالة [|]");
        assert_eq!(r(r"| أ \| ب | ج |"), r"[|] أ \| ب [|] ج [|]");
        // These bars are something else.
        assert_eq!(r("cat ملف | wc"), "cat ملف | wc");
        assert_eq!(r("| wc"), "| wc");
        assert_eq!(r("|"), "|");
    }

    #[test]
    fn knows_which_texts_have_borders_on_both_sides() {
        let bounded: Vec<bool> = regions(&plain("abc │ مرحبا │ ready", 60))
            .iter()
            .map(|region| region.bounded)
            .collect();
        assert_eq!(bounded, [false, false, true, false, false]);
    }

    #[test]
    fn line_numbers_are_fixed() {
        assert_eq!(r("  18 │ print(\"مرحبا\")"), "[18 │] print(\"مرحبا\")");
        assert_eq!(
            shown(&painted("12 مرحبا", 60, |cell| cell < 2)),
            "[12] مرحبا"
        );
        assert_eq!(r("12 مرحبا"), "12 مرحبا");
        // The sign of a change stays beside its number.
        assert_eq!(
            shown(&painted("  12 - مرحبا", 60, |cell| cell < 6)),
            "[12 -] مرحبا"
        );
        assert_eq!(
            shown(&painted("  12 +مرحبا", 60, |cell| cell < 6)),
            "[12 +] مرحبا"
        );
    }

    #[test]
    fn the_shells_prompt_is_fixed() {
        let mut line = plain("~/مشاريع $ مرحبا", 60);
        for cell in &mut line.cells[..11] {
            cell.role = Role::Prompt;
        }
        assert_eq!(shown(&line), "[~/مشاريع $] مرحبا");
    }

    #[test]
    fn wide_gaps_separate_columns() {
        assert_eq!(r("abc   مرحبا   def"), "abc | مرحبا | def");
        assert_eq!(r("total  مرحبا"), "total | مرحبا");
    }

    #[test]
    fn a_doubled_blank_does_not_tear_an_arabic_sentence() {
        assert_eq!(r("اكتب هنا  ثم أرسل"), "اكتب هنا  ثم أرسل");
        assert_eq!(r("الاسم   الحجم"), "الاسم | الحجم");
    }

    #[test]
    fn records_keep_their_delimiters() {
        assert_eq!(r("903,عنوان,مؤلف,2014"), "[903,] عنوان [,] مؤلف [,] 2014");
        // A comma and then a blank is punctuation.
        assert_eq!(r("القهوة، والشاي، والماء"), "القهوة، والشاي، والماء");
        assert_eq!(r("خبز, حليب, بيض"), "خبز, حليب, بيض");
        assert_eq!(r("بلغ 1,250,000 ليرة"), "بلغ 1,250,000 ليرة");
    }

    #[test]
    fn a_marker_moves_with_its_text() {
        assert_eq!(r("● القهوة باعتدال"), "● القهوة باعتدال");
        assert_eq!(r("1. الخطوة الأولى"), "1. الخطوة الأولى");
        assert_eq!(r("-   بند"), "-   بند");
    }

    #[test]
    fn an_empty_line_is_one_text() {
        assert_eq!(regions(&plain("", 60)).len(), 1);
        assert_eq!(regions(&plain("", 60))[0].kind, RegionKind::Text);
    }
}
