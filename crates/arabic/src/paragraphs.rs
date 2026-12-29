//! Finds which lines belong together, so that they share a side.

use std::ops::Range;
use std::sync::Arc;

use grid::{Line, Role};

use crate::regions::{Region, RegionKind};
use crate::words::{WordKind, words};

/// One text region of one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Part {
    /// The row, from the top of the screen.
    pub row: u16,
    /// Its place among the row's regions.
    pub region: u16,
}

/// The paragraphs of a screen, each from its first part to its last.
/// `regions` holds the regions of every line.
#[must_use]
pub fn paragraphs(lines: &[Arc<Line>], regions: &[Vec<Region>]) -> Vec<Vec<Part>> {
    let rows: Vec<Row<'_>> = lines
        .iter()
        .zip(regions)
        .map(|(line, regions)| Row { line, regions })
        .collect();
    let mut paragraphs: Vec<Vec<Part>> = Vec::new();
    // Where each part of the row above went.
    let mut above: Vec<(usize, usize)> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let mut here = Vec::new();
        for (region, _) in row.texts() {
            let part = Part {
                row: number(index),
                region: number(region),
            };
            let upper = index
                .checked_sub(1)
                .and_then(|index| rows.get(index))
                .copied();
            let joined = upper.and_then(|upper| {
                above
                    .iter()
                    .find(|(other, _)| row.continues(region, upper, *other))
                    .map(|(_, paragraph)| *paragraph)
            });
            let paragraph = joined.unwrap_or(paragraphs.len());
            match paragraphs.get_mut(paragraph) {
                Some(parts) => parts.push(part),
                None => paragraphs.push(vec![part]),
            }
            here.push((region, paragraph));
        }
        above = here;
    }
    paragraphs
}

/// The text of a paragraph in one piece.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Joined {
    /// All of it, with a blank where the program broke a line.
    pub text: String,
    /// Which bytes of it each part gave, without the blanks after them.
    pub parts: Vec<Range<usize>>,
}

/// Joins the parts of a paragraph.
#[must_use]
pub fn join(paragraph: &[Part], lines: &[Arc<Line>], regions: &[Vec<Region>]) -> Joined {
    let mut joined = Joined::default();
    let text = &mut joined.text;
    for part in paragraph {
        let (row, region) = (usize::from(part.row), usize::from(part.region));
        let (Some(line), Some(regions)) = (lines.get(row), regions.get(row)) else {
            continue;
        };
        let start = text.len();
        *text += Row { line, regions }.text(region);
        if !line.wraps {
            text.truncate(start + text[start..].trim_end().len());
        }
        joined.parts.push(start..text.len());
        if !line.wraps {
            text.push(' ');
        }
    }
    joined
}

fn number(index: usize) -> u16 {
    // A terminal is at most 65,535 cells wide and high.
    u16::try_from(index).unwrap_or(u16::MAX)
}

/// Fewer free cells than this at the end of a line count as none, because
/// programs leave a small margin.
const MARGIN: usize = 4;

#[derive(Clone, Copy)]
struct Row<'a> {
    line: &'a Line,
    regions: &'a [Region],
}

impl<'a> Row<'a> {
    fn texts(self) -> impl DoubleEndedIterator<Item = (usize, &'a Region)> {
        self.regions
            .iter()
            .enumerate()
            .filter(|(_, region)| region.kind == RegionKind::Text)
    }

    fn text(self, region: usize) -> &'a str {
        let Some(region) = self.regions.get(region) else {
            return "";
        };
        &self.line.text[region.bytes(self.line)]
    }

    /// The first and last cells of a region that are not blank.
    fn used(self, region: usize) -> Option<(usize, usize)> {
        let cells = self.regions.get(region)?.cells.clone();
        let mut used = (usize::from(cells.start)..usize::from(cells.end))
            .filter(|cell| self.line.text_of(*cell).chars().any(|c| !c.is_whitespace()));
        let first = used.next()?;
        Some((first, used.next_back().unwrap_or(first)))
    }

    /// Whether region `here` of this row goes on with region `there` of the
    /// row above it.
    fn continues(self, here: usize, above: Row<'_>, there: usize) -> bool {
        let first_here = self.texts().next().map(|(index, _)| index);
        let last_there = above.texts().next_back().map(|(index, _)| index);
        if above.line.wraps && above.used(there).is_some() {
            return Some(here) == first_here && Some(there) == last_there;
        }
        let (Some(region), Some(upper)) = (self.regions.get(here), above.regions.get(there)) else {
            return false;
        };
        let (Some((first, _)), Some((_, last))) = (self.used(here), above.used(there)) else {
            return false;
        };
        let same_place = if region.bounded {
            region.cells == upper.cells
        } else {
            // A line with a number or a tree sign of its own is a new one.
            self.regions.len() == 1 && region.cells.end == upper.cells.end
        };
        same_place
            && self.may_join(here)
            && above.may_join(there)
            && self.role(first) == above.role(last)
            && !starts_anew(self.text(here))
            && above.text_column(there) == Some(first)
            && {
                let end = usize::from(region.cells.end);
                let word = (first..end)
                    .take_while(|cell| !self.is_blank(*cell))
                    .count();
                last + 1 + 1 + word + MARGIN > end
            }
    }

    /// Whether this region is the only text of its row, or a box beside others.
    /// Cells of a table, which share a border, never go on in the next row.
    fn may_join(self, region: usize) -> bool {
        let is_box = self
            .regions
            .get(region)
            .is_some_and(|region| region.bounded);
        if !is_box {
            return self.texts().count() == 1;
        }
        let shares = |border: Option<usize>, beyond: Option<usize>| {
            let text_beyond = beyond
                .and_then(|index| self.regions.get(index))
                .is_some_and(|region| region.kind == RegionKind::Text);
            let single = border.is_some_and(|index| self.text(index).trim().chars().count() == 1);
            text_beyond && single
        };
        !shares(region.checked_sub(1), region.checked_sub(2))
            && !shares(Some(region + 1), Some(region + 2))
    }

    fn is_blank(self, cell: usize) -> bool {
        self.line.text_of(cell).starts_with(char::is_whitespace)
    }

    fn role(self, cell: usize) -> Role {
        self.line
            .cells
            .get(cell)
            .map(|cell| cell.role)
            .unwrap_or_default()
    }

    /// The column where the text starts, after its marker.
    fn text_column(self, region: usize) -> Option<usize> {
        let (first, last) = self.used(region)?;
        let mut words = words(self.text(region)).into_iter();
        if words.next()?.kind != WordKind::Marker {
            return Some(first);
        }
        let after = (first..=last).find(|cell| self.is_blank(*cell))?;
        (after..=last).find(|cell| !self.is_blank(*cell))
    }
}

/// Whether a line begins something new: a list item, a message or a command.
fn starts_anew(text: &str) -> bool {
    let first = text.split_whitespace().next();
    matches!(first, Some("$" | "%"))
        || words(text)
            .first()
            .is_some_and(|word| word.kind == WordKind::Marker)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::regions;
    use crate::testing::plain;

    /// The rows of each paragraph that has text.
    fn rows(lines: Vec<Line>) -> Vec<Vec<u16>> {
        let lines: Vec<Arc<Line>> = lines.into_iter().map(Arc::new).collect();
        let regions: Vec<Vec<Region>> = lines.iter().map(|line| regions(line)).collect();
        paragraphs(&lines, &regions)
            .into_iter()
            .map(|parts| parts.into_iter().map(|part| part.row).collect())
            .collect()
    }

    fn at_105(lines: &[&str]) -> Vec<Vec<u16>> {
        rows(lines.iter().map(|text| plain(text, 105)).collect())
    }

    const PATH: &str = "/tmp/claude-1000/a-folder-with-a-long-name/scratchpad/glass/coffee.txt";

    #[test]
    fn a_message_wrapped_by_the_program_is_one_paragraph() {
        let first = "❯ اكتب جملتين عن فائدة القهوة وفيهما كلمة Claude، ثم أنشئ الملف";
        let second = format!("  {PATH} بالأمر touch");
        assert_eq!(at_105(&[first, &second]), [[0, 1]]);
        // Claude Code sends a blank that never breaks after its sign.
        let first = first.replacen(' ', "\u{A0}", 1);
        assert_eq!(at_105(&[&first, &second]), [[0, 1]]);
    }

    #[test]
    fn a_short_line_ends_its_paragraph() {
        assert_eq!(at_105(&["تم فتح الملف", "README.md"]), [[0], [1]]);
    }

    #[test]
    fn an_empty_line_a_marker_or_a_prompt_starts_a_new_one() {
        let long = "كلمة ".repeat(20);
        assert_eq!(at_105(&[&long, "تتمة"]), [[0, 1]]);
        assert_eq!(at_105(&[&long, "", "تتمة"]), [vec![0], vec![1], vec![2]]);
        assert_eq!(at_105(&[&long, "- بند"]), [[0], [1]]);
        assert_eq!(at_105(&[&long, "$ ls"]), [[0], [1]]);
        let mut prompt = plain("أنا هنا", 105);
        for cell in &mut prompt.cells[..3] {
            cell.role = Role::Prompt;
        }
        assert_eq!(rows(vec![plain(&long, 105), prompt]), [[0], [1]]);
    }

    #[test]
    fn different_indent_never_joins() {
        let long = "كلمة ".repeat(20);
        let item = format!("- {long}");
        assert_eq!(at_105(&[&item, "  تتمة"]), [[0, 1]]);
        assert_eq!(at_105(&[&item, "تتمة"]), [[0], [1]]);
        assert_eq!(at_105(&[&long, "  تتمة"]), [[0], [1]]);
    }

    #[test]
    fn text_in_a_box_joins_but_cells_of_a_table_never() {
        let boxes = [
            "│افتح المجلد ثم اقرأ   │ │Server ready    │",
            "│README.md قبل أن      │ │Port 8080       │",
            "│تبدأ العمل هنا.       │ │No failures     │",
        ];
        let found = rows(boxes.iter().map(|text| plain(text, 44)).collect());
        assert_eq!(found[0], [0, 1, 2]);
        let table = ["│الخادم الأول│Ready│", "│الخادم الثاني│Ready│"];
        let found = rows(table.iter().map(|text| plain(text, 30)).collect());
        assert_eq!(found, [[0], [0], [1], [1]]);
    }

    #[test]
    fn a_result_of_claude_goes_on_under_its_sign() {
        let long = format!("  ⎿  {}", "كلمة ".repeat(19));
        assert_eq!(at_105(&[&long, "     تتمة"]), [[0, 1]]);
        // Numbered lines of a file are separate, however long they are.
        let long = format!("12 │ {}", "كلمة ".repeat(20));
        assert_eq!(at_105(&[&long, "13 │ كلمة"]), [[0], [1]]);
    }

    #[test]
    fn lines_the_engine_wrapped_always_join() {
        let mut first = plain("abc   مرحبا", 11);
        first.wraps = true;
        // The new line would look like a list item.
        let found = rows(vec![first, plain("- x", 11)]);
        assert_eq!(found, [vec![0], vec![0, 1]]);
    }
}
