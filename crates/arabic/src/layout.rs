//! Turns a screen into stretches of text that are ready to draw.
//!
//! Direction marks are added here so that names and commands keep their order.
//! They exist only in the text to draw: copying and sending use the lines.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use grid::{Line, Role, Screen};

use crate::command::{self, CELL, is_blank, width_of};
use crate::isolate::{islands, isolates};
use crate::paragraphs::{self, join, paragraphs};
use crate::regions::{Region, RegionKind, regions};
use crate::shapes::undo_fixed_shapes;
use crate::side::{Hint, Side, side};
use crate::words::{WordKind, quotes, words};

/// How a stretch is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Every letter in its own cell, from left to right.
    Grid,
    /// A whole region that starts at the right and is set like a book.
    Flow,
    /// Right-to-left text inside its own cells of a left-side line.
    Island,
}

/// Neighbouring cells of a row that are drawn as one piece.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stretch {
    /// The columns it covers.
    pub cells: Range<u16>,
    /// How it is drawn.
    pub kind: Kind,
    /// The text to draw.
    pub text: String,
    /// For every UTF-16 unit of `text`, the cell it belongs to.
    pub cell_of: Vec<u16>,
    /// Where the text of a flow starts, after its indent and its marker, which
    /// keep whole cells so that the lines of a message start below each other.
    pub body: u16,
    /// How many cells the text of a flow is moved in from its side. Where a line
    /// goes on in the next row, that starts below the text and not the marker.
    pub inset: u16,
}

/// One row, ready to draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// They cover every cell once, in order.
    pub stretches: Vec<Stretch>,
    /// Which paragraph the row's first text belongs to.
    pub paragraph: Option<usize>,
    /// The side of that paragraph.
    pub side: Side,
    /// So many of its first cells are drawn by the row above, which finishes the
    /// word that was cut at its edge.
    pub given: u16,
    /// So many cells of the next row are drawn here. In `cell_of` they are
    /// counted on behind the last cell of this row.
    pub taken: u16,
    /// So many cells of the row above are drawn here, in front of its own. They
    /// begin the word that was cut at that edge, and are counted first: every
    /// cell of a stretch stands so many places further on.
    pub led: u16,
    /// So many of its last cells are drawn by the next row.
    pub lent: u16,
    /// The cells of a typed command, and of sentences at the left. Arabic in them is
    /// as wide as its letters, and what stands behind it follows. Behind each range,
    /// the cells are in their places again.
    pub loose: Vec<Range<u16>>,
}

/// What is known of a paragraph that began above the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    /// Its side.
    pub side: Side,
    /// Where its text starts, if the row above goes on in this one.
    pub inset: Option<u16>,
}

/// Sides the person chose, by the identity of the row where a paragraph starts.
pub type Flips = HashMap<[u64; 2], Side>;

/// What the terminal knows besides the letters.
#[derive(Clone, Copy, Debug)]
pub struct Options<'a> {
    /// Sides the person chose.
    pub flips: &'a Flips,
    /// The rows printed by a command that lists things. Missing rows are not.
    pub listing: &'a [bool],
    /// The paragraph that began above the screen and goes on in its first row.
    /// What is left of it may look like something else.
    pub cut: Option<Cut>,
    /// The row of the cursor. There every letter stays where it is typed.
    pub cursor: Option<u16>,
}

/// Stands for a hidden direction control that came with the text. Today's
/// engine drops them all; if one ever arrives, it is shown and not obeyed.
pub const BADGE: char = '\u{FFFC}';

/// Lays out every row of a screen.
#[must_use]
pub fn lay_out(screen: &Screen, options: &Options<'_>) -> Vec<Row> {
    let lines = &screen.lines;
    if screen.as_received {
        return lines.iter().map(|line| as_received(line)).collect();
    }
    let regions: Vec<Vec<Region>> = lines.iter().map(|line| regions(line)).collect();
    let paragraphs = paragraphs(lines, &regions);
    let mut texts: Vec<Vec<Text>> = lines.iter().map(|_| Vec::new()).collect();
    for (index, paragraph) in paragraphs.iter().enumerate() {
        let joined = join(paragraph, lines, &regions);
        let side = side_of(paragraph, &joined.text, screen, &regions, options);
        // A quote may begin in one row and end in the next.
        let quotes: Vec<(Range<usize>, Side)> = quotes(&joined.text)
            .into_iter()
            .map(|quote| {
                (
                    quote.clone(),
                    self::side(&joined.text[quote], Hint::default()),
                )
            })
            .collect();
        for (part, bytes) in paragraph.iter().zip(&joined.parts) {
            let Some(texts) = texts.get_mut(usize::from(part.row)) else {
                continue;
            };
            let right_quotes = quotes
                .iter()
                .filter(|(_, side)| *side == Side::Right)
                .map(|(quote, _)| quote.start.max(bytes.start)..quote.end.min(bytes.end))
                .filter(|quote| quote.start < quote.end)
                .map(|quote| quote.start - bytes.start..quote.end - bytes.start)
                .collect();
            texts.push(Text {
                listing: options.listing.get(usize::from(part.row)) == Some(&true),
                region: usize::from(part.region),
                paragraph: index,
                side,
                right_quotes,
            });
        }
    }
    let moves = moves(lines, &regions, &texts, options);
    let leads = leads(lines, &regions, &texts);
    let (all_regions, all_texts) = (regions, texts);
    let mut rows: Vec<Row> = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        let (Some(regions), Some(texts)) = (all_regions.get(index), all_texts.get(index)) else {
            continue;
        };
        let above = rows.last().and_then(|row| row.stretches.last());
        let inset = if index == 0 {
            options.cut.and_then(|cut| cut.inset)
        } else {
            above.map(|above| above.inset)
        };
        let here = moves.get(index).copied().unwrap_or_default();
        let next = lines.get(index + 1).zip(moves.get(index + 1));
        let moved = Moved {
            inset: inset.filter(|_| here.goes_on),
            given: here.given,
            taken: next
                .filter(|(_, below)| below.given > 0)
                .map(|(line, below)| (&**line, below.given)),
        };
        let lead = |row: usize| leads.get(row).copied().unwrap_or_default();
        let (led, lent) = (lead(index), lead(index + 1));
        let mut row = if led == 0 && lent == 0 {
            lay_out_row(line, regions, texts, &moved)
        } else {
            let lead = (index.checked_sub(1)).and_then(|above| {
                let (regions, texts) = (all_regions.get(above)?, all_texts.get(above)?);
                lead_of(lines.get(above)?, regions, texts, led)
            });
            let above = lead.as_ref().map(|lead| (lead.line, led));
            let new = command::moved(line, above, lent);
            let kept = line.bytes_of(line.cells.len() - lent).start;
            let texts = moved_texts(texts, regions, line, kept, lead.as_ref());
            let regions = command::moved_regions(regions, led);
            Row {
                led: column(led),
                lent: column(lent),
                ..lay_out_row(&new, &regions, &texts, &moved)
            }
        };
        if row.side == Side::Left {
            let typed = command::typed(line);
            // What the row above gave is typed as well.
            let start = if led > 0 { 0 } else { typed.start };
            if start < typed.end + led {
                row.loose.clear();
                row.loose.push(column(start)..column(typed.end + led));
            }
            if lines
                .get(index + 1)
                .is_some_and(|next| command::points(next))
            {
                row.loose.clear();
            }
        }
        rows.push(row);
    }
    rows
}

/// How many cells each row draws of the one above it, because a word of a
/// command was cut there.
fn leads(lines: &[Arc<Line>], regions: &[Vec<Region>], texts: &[Vec<Text>]) -> Vec<usize> {
    let mut leads = vec![0; lines.len()];
    let command = |row: usize, last: bool| {
        let texts = texts.get(row)?;
        let text = if last { texts.last() } else { texts.first() }?;
        let regions = regions.get(row)?;
        let at_edge = text.region == if last { regions.len() - 1 } else { 0 };
        (at_edge && text.side == Side::Left && !text.listing).then_some(text.paragraph)
    };
    // What a row lends makes room for what it is lent.
    let mut lent = 0;
    for (row, pair) in lines.windows(2).enumerate().rev() {
        let ([above, line], Some(lead)) = (pair, leads.get_mut(row + 1)) else {
            continue;
        };
        let same = command(row, true).is_some() && command(row, true) == command(row + 1, false);
        *lead = same
            .then(|| command::led(above, line, lent))
            .flatten()
            .unwrap_or_default();
        lent = *lead;
    }
    leads
}

/// The beginning of a word that the next row draws.
struct Lead<'a> {
    /// The line it stands in.
    line: &'a Line,
    /// How long it is, in bytes.
    length: usize,
    /// The parts of it that belong to a quote that reads from the right.
    quotes: Vec<Range<usize>>,
}

/// The last `led` cells of a row.
fn lead_of<'a>(line: &'a Line, regions: &[Region], texts: &[Text], led: usize) -> Option<Lead<'a>> {
    let text = texts.last().filter(|_| led > 0)?;
    let start = regions.get(text.region)?.bytes(line).start;
    let cut = line.bytes_of(line.cells.len() - led).start;
    let quotes = (text.right_quotes.iter())
        .map(|quote| (start + quote.start).max(cut) - cut..(start + quote.end).max(cut) - cut)
        .filter(|quote| !quote.is_empty())
        .collect();
    Some(Lead {
        line,
        length: line.text.len() - cut,
        quotes,
    })
}

/// The texts of a line that got a lead, and whose own text ends at `kept` now.
fn moved_texts(
    texts: &[Text],
    regions: &[Region],
    line: &Line,
    kept: usize,
    lead: Option<&Lead<'_>>,
) -> Vec<Text> {
    let moved = |text: &Text| {
        let start = (regions.get(text.region)).map_or(0, |region| region.bytes(line).start);
        let lead = lead.filter(|_| text.region == 0);
        let further = lead.map_or(0, |lead| lead.length);
        let most = kept.saturating_sub(start);
        let own = text.right_quotes.iter();
        let own = own.map(|quote| quote.start.min(most) + further..quote.end.min(most) + further);
        let mut right_quotes: Vec<Range<usize>> =
            lead.map(|lead| lead.quotes.clone()).unwrap_or_default();
        for quote in own.filter(|quote| !quote.is_empty()) {
            match right_quotes.last_mut() {
                // The quote was cut together with the word.
                Some(last) if last.end == quote.start => last.end = quote.end,
                _ => right_quotes.push(quote),
            }
        }
        Text {
            right_quotes,
            ..*text
        }
    };
    texts.iter().map(moved).collect()
}

/// How a row goes on with a line that did not fit in the one above.
#[derive(Clone, Copy, Default)]
struct Move {
    /// It does, and both are set from the right.
    goes_on: bool,
    /// Its first cells, which finish a word of the row above.
    given: usize,
}

/// What a row has to do with its neighbours.
#[derive(Default)]
struct Moved<'a> {
    /// Where the text of its paragraph starts.
    inset: Option<u16>,
    /// Its first cells are drawn above.
    given: usize,
    /// The next line, and how many of its cells are drawn here.
    taken: Option<(&'a Line, usize)>,
}

fn moves(
    lines: &[Arc<Line>],
    regions: &[Vec<Region>],
    texts: &[Vec<Text>],
    options: &Options<'_>,
) -> Vec<Move> {
    // The paragraph of a row that is nothing but text from the right.
    let flow = |row: usize| {
        let ([region], [text]) = (&regions.get(row)?[..], &texts.get(row)?[..]) else {
            return None;
        };
        let flows = region.kind == RegionKind::Text && text.side == Side::Right && !text.listing;
        flows.then_some(text.paragraph)
    };
    let has_cursor = |row: usize| options.cursor.map(usize::from) == Some(row);
    let mut moves = vec![Move::default(); lines.len()];
    for (row, line) in lines.iter().enumerate() {
        let Some(above) = row.checked_sub(1) else {
            let goes_on = options.cut.is_some_and(|cut| cut.inset.is_some());
            if let Some(first) = moves.first_mut() {
                first.goes_on = goes_on && flow(row).is_some();
            }
            continue;
        };
        let Some(upper) = lines.get(above).filter(|upper| upper.wraps) else {
            continue;
        };
        if flow(row).is_none() || flow(row) != flow(above) {
            continue;
        }
        let started = moves.get(above).map_or(0, |above| above.given);
        let given = rest_of_word(upper, line)
            .filter(|_| !has_cursor(row) && !has_cursor(above))
            .filter(|rest| {
                let width = width_of(upper, started..upper.cells.len()) + width_of(line, 0..*rest);
                width <= upper.cells.len() * CELL
            });
        if let Some(here) = moves.get_mut(row) {
            *here = Move {
                goes_on: true,
                given: given.unwrap_or_default(),
            };
        }
    }
    moves
}

/// How many cells of a line finish the last word of the line above.
fn rest_of_word(above: &Line, line: &Line) -> Option<usize> {
    if is_blank(above, above.cells.len().checked_sub(1)?) {
        return None;
    }
    (0..line.cells.len())
        .find(|cell| is_blank(line, *cell))
        .filter(|rest| *rest > 0)
}

/// What its paragraph says about one text region.
struct Text {
    region: usize,
    paragraph: usize,
    side: Side,
    /// It lists names in columns.
    listing: bool,
    /// Quoted parts that read from the right, in bytes of the region's text.
    right_quotes: Vec<Range<usize>>,
}

/// A program that orders its text itself gets every letter where it put it.
fn as_received(line: &Line) -> Row {
    let mut stretches = Stretches::new(line);
    stretches.add(0..line.text.len(), Kind::Grid, &[]);
    Row {
        stretches: stretches.done,
        paragraph: None,
        side: Side::Left,
        given: 0,
        taken: 0,
        led: 0,
        lent: 0,
        loose: Vec::new(),
    }
}

fn side_of(
    paragraph: &[paragraphs::Part],
    text: &str,
    screen: &Screen,
    regions: &[Vec<Region>],
    options: &Options<'_>,
) -> Side {
    let Some(first) = paragraph.first() else {
        return Side::Left;
    };
    let row = usize::from(first.row);
    if let Some(side) = screen.ids.get(row).and_then(|id| options.flips.get(id)) {
        return *side;
    }
    let is_text = |region: &Region| region.kind == RegionKind::Text;
    if row == 0
        && let (Some(cut), Some(regions)) = (options.cut, regions.first())
        && regions.iter().position(is_text) == Some(usize::from(first.region))
    {
        return cut.side;
    }
    let is_typed = || {
        let line = screen.lines.get(row)?;
        let region = regions.get(row)?.get(usize::from(first.region))?;
        let mut cells = usize::from(region.cells.start)..usize::from(region.cells.end);
        let start = cells.find(|cell| !line.text_of(*cell).trim().is_empty())?;
        Some(line.cells.get(start)?.role == Role::Input)
    };
    let hint = Hint {
        input: is_typed().unwrap_or_default(),
        listing: options.listing.get(row).copied().unwrap_or_default(),
        prose: false,
    };
    side(text, hint)
}

fn lay_out_row(line: &Line, regions: &[Region], texts: &[Text], moved: &Moved<'_>) -> Row {
    let is_text = |region: &&Region| region.kind == RegionKind::Text;
    let alone = regions.iter().filter(is_text).count() == 1;
    // Columns without borders would tear if one of them moved.
    let side_in = |region: &Region, text: &Text| {
        if alone || region.bounded {
            text.side
        } else {
            Side::Left
        }
    };
    let typed = (line.cells.first()).is_some_and(|cell| cell.role == Role::Input);
    let mut stretches = Stretches::new(line);
    let mut row = Row {
        stretches: Vec::new(),
        paragraph: None,
        side: Side::Left,
        given: column(moved.given),
        taken: column(moved.taken.map_or(0, |(_, cells)| cells)),
        led: 0,
        lent: 0,
        loose: Vec::new(),
    };
    for (index, region) in regions.iter().enumerate() {
        let bytes = region.bytes(line);
        let text = texts.iter().find(|text| text.region == index);
        let side = text.map_or(Side::Left, |text| side_in(region, text));
        if row.paragraph.is_none()
            && let Some(text) = text
        {
            row.paragraph = Some(text.paragraph);
            row.side = side;
        }
        if side == Side::Right {
            stretches.add_flow(bytes, moved);
            continue;
        }
        let quotes = text.map_or(&[][..], |text| &text.right_quotes);
        let mut next = bytes.start;
        let mut parts = apart_from_buttons(line, region);
        if text.is_some_and(|text| text.listing) {
            parts = parts
                .into_iter()
                .flat_map(|part| columns(line, part))
                .collect();
        }
        for part in &parts {
            let cell = |byte: usize| line.cells.partition_point(|cell| (cell.at as usize) < byte);
            let loose = command::printed(line, cell(part.start)..cell(part.end));
            let columns = |part: Range<usize>| column(part.start)..column(part.end);
            row.loose.extend(loose.into_iter().map(columns));
        }
        for part in parts {
            let quotes: Vec<Range<usize>> = quotes
                .iter()
                .map(|quote| bytes.start + quote.start..bytes.start + quote.end)
                .map(|quote| quote.start.max(part.start)..quote.end.min(part.end))
                .filter(|quote| quote.start < quote.end)
                .map(|quote| quote.start - part.start..quote.end - part.start)
                .collect();
            // A quote that was broken at a blank would seem to be moved in.
            let goes_on = typed && part.start == 0 && quotes.first().is_some_and(|q| q.start == 0);
            for island in islands(&line.text[part.clone()], &quotes) {
                let mut island = part.start + island.start..part.start + island.end;
                if goes_on && line.text[..island.start].trim_start().is_empty() {
                    island.start = 0;
                }
                stretches.add(next..island.start, Kind::Grid, &[]);
                next = island.end;
                let marks = isolates(&line.text[island.clone()]);
                stretches.add(island, Kind::Island, &marks);
            }
        }
        stretches.add(next..bytes.end, Kind::Grid, &[]);
    }
    row.stretches = stretches.done;
    row
}

/// The bytes of a region, cut around every button: text on a ground of its
/// own that has blanks on both sides, as menus show their choices.
fn apart_from_buttons(line: &Line, region: &Region) -> Vec<Range<usize>> {
    let ground = |cell: usize| {
        let look = line.look_of(cell);
        (look.bg, look.inverse)
    };
    let is_blank = |cell: usize| line.text_of(cell).starts_with(char::is_whitespace);
    let cells = usize::from(region.cells.start)..usize::from(region.cells.end);
    let mut cuts = vec![cells.start];
    let mut start = cells.start;
    while start < cells.end {
        let end = (start..cells.end)
            .find(|cell| ground(*cell) != ground(start))
            .unwrap_or(cells.end);
        let coloured = ground(start) != (None, false);
        if coloured && is_blank(start) && is_blank(end - 1) {
            cuts.extend([start, end]);
        }
        start = end;
    }
    cuts.push(cells.end);
    cuts.windows(2)
        .map(|pair| line.bytes_of(pair[0]).start..line.bytes_of(pair[1]).start)
        .filter(|bytes| !bytes.is_empty())
        .collect()
}

/// The bytes of a list of names, cut where two blanks or more part them.
fn columns(line: &Line, part: Range<usize>) -> Vec<Range<usize>> {
    let mut columns = Vec::new();
    let mut start = part.start;
    while let Some(gap) = line.text[start..part.end].find("  ") {
        let gap = start + gap;
        let blanks = line.text[gap..part.end].bytes();
        let end = gap + blanks.take_while(|byte| *byte == b' ').count();
        columns.push(start..end);
        start = end;
    }
    columns.push(start..part.end);
    columns.retain(|column| !column.is_empty());
    columns
}

/// Collects the stretches of one line.
struct Stretches<'a> {
    line: &'a Line,
    done: Vec<Stretch>,
    /// The next cell to cover.
    next: usize,
}

impl<'a> Stretches<'a> {
    fn new(line: &'a Line) -> Self {
        Self {
            line,
            done: Vec::new(),
            next: 0,
        }
    }

    /// Adds the cells whose text starts in `bytes`. `marks` are the direction
    /// marks to put before the given bytes of that text.
    fn add(&mut self, bytes: Range<usize>, kind: Kind, marks: &[(usize, char)]) {
        if bytes.is_empty() {
            return;
        }
        let cells = self.cover(&bytes, kind);
        let Some(stretch) = self.done.last_mut() else {
            return;
        };
        let mut marks = marks.iter().copied().peekable();
        let part = Part {
            line: self.line,
            cells,
            bytes,
            before: 0,
            behind: 0,
        };
        stretch.write(&part, &mut marks);
        stretch.close(marks);
    }

    /// Adds a region that is set from the right.
    fn add_flow(&mut self, bytes: Range<usize>, moved: &Moved<'_>) {
        if bytes.is_empty() {
            return;
        }
        let line = self.line;
        let cells = self.cover(&bytes, Kind::Flow);
        let Some(stretch) = self.done.last_mut() else {
            return;
        };
        let own = cells.start + moved.given..cells.end;
        let start = line.bytes_of(own.start).start;
        // The blanks after a flowing text would push it away from its side.
        let end = start + line.text[start..bytes.end].trim_end().len();
        let mut text = line.text[start..end].to_owned();
        let indent = text.len() - text.trim_start().len();
        let skipped = match moved.inset {
            Some(_) => indent,
            None => body_of(&text),
        };
        stretch.body = own
            .clone()
            .find(|cell| line.bytes_of(*cell).start >= start + skipped)
            .map_or(column(own.end), column);
        stretch.inset = (moved.inset).unwrap_or(stretch.body.saturating_sub(stretch.cells.start));
        let length = text.len();
        let rest = moved.taken.map(|(next, many)| Part {
            line: next,
            cells: 0..many,
            bytes: 0..next.bytes_of(many).start,
            before: length,
            behind: cells.end,
        });
        if let Some(rest) = &rest {
            text += &rest.line.text[rest.bytes.clone()];
        }
        let marks = isolates(&text);
        let mut marks = marks.into_iter().peekable();
        let part = Part {
            line,
            cells: own,
            bytes: start..end,
            before: 0,
            behind: 0,
        };
        stretch.write(&part, &mut marks);
        if let Some(rest) = &rest {
            stretch.write(rest, &mut marks);
        }
        stretch.close(marks);
    }

    /// Has the last stretch cover the cells whose text starts in `bytes`, or
    /// begins a new one, and tells the cells.
    fn cover(&mut self, bytes: &Range<usize>, kind: Kind) -> Range<usize> {
        let line = self.line;
        let start = self.next;
        let length = line.cells[start..]
            .iter()
            .take_while(|cell| (cell.at as usize) < bytes.end || cell.width == 0)
            .count();
        let end = start + length;
        self.next = end;
        let grows = kind == Kind::Grid && self.done.last().is_some_and(|last| last.kind == kind);
        if !grows {
            self.done.push(Stretch {
                cells: column(start)..column(start),
                kind,
                text: String::new(),
                cell_of: Vec::new(),
                body: column(start),
                inset: 0,
            });
        }
        if let Some(stretch) = self.done.last_mut() {
            stretch.cells.end = column(end);
        }
        start..end
    }
}

/// Some cells of a line whose letters go into a stretch.
struct Part<'a> {
    line: &'a Line,
    cells: Range<usize>,
    bytes: Range<usize>,
    /// How many bytes of the stretch's text stand before it.
    before: usize,
    /// How many cells stand before it, if they are of another row.
    behind: usize,
}

type Marks<I> = std::iter::Peekable<I>;

/// Where the text starts after its indent and its marker.
fn body_of(text: &str) -> usize {
    let marker = words(text)
        .first()
        .filter(|word| word.kind == WordKind::Marker)
        .map_or(0, |word| word.range.end);
    text.len() - text[marker..].trim_start().len()
}

impl Stretch {
    /// Adds the letters of a part, with the direction marks that stand in it.
    fn write(&mut self, part: &Part<'_>, marks: &mut Marks<impl Iterator<Item = (usize, char)>>) {
        for cell in part.cells.clone() {
            let at = part.line.bytes_of(cell).start;
            if at >= part.bytes.end {
                break;
            }
            let place = part.behind + cell;
            let passed = part.before + at - part.bytes.start;
            while let Some((_, mark)) = marks.next_if(|(byte, _)| *byte <= passed) {
                // An isolate ends with the letter before it.
                let ends = mark == '\u{2069}';
                self.push(mark, if ends { place.saturating_sub(1) } else { place });
            }
            for letter in undo_fixed_shapes(part.line.text_of(cell)).chars() {
                self.push(if is_control(letter) { BADGE } else { letter }, place);
            }
        }
    }

    /// Adds the direction marks that stand behind the last letter.
    fn close(&mut self, marks: impl Iterator<Item = (usize, char)>) {
        let last = self.cell_of.last().copied().unwrap_or_default();
        for (_, mark) in marks {
            self.push(mark, usize::from(last));
        }
    }

    fn push(&mut self, letter: char, cell: usize) {
        self.text.push(letter);
        let units = std::iter::repeat_n(column(cell), letter.len_utf16());
        self.cell_of.extend(units);
    }
}

fn column(cell: usize) -> u16 {
    // A terminal is at most 65,535 columns wide.
    u16::try_from(cell).unwrap_or(u16::MAX)
}

/// The controls that can turn whole parts of a text around.
fn is_control(letter: char) -> bool {
    matches!(letter, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use grid::{Line, Role};

    use super::*;
    use crate::testing::plain;

    fn screen(lines: Vec<Line>) -> Screen {
        Screen {
            ids: (0..lines.len() as u64).map(|id| [id, 0]).collect(),
            cols: 80,
            lines: lines.into_iter().map(Arc::new).collect(),
            ..Screen::default()
        }
    }

    fn rows(screen: &Screen) -> Vec<Row> {
        let flips = Flips::new();
        let options = Options {
            flips: &flips,
            listing: &[],
            cut: None,
            cursor: None,
        };
        lay_out(screen, &options)
    }

    fn row(text: &str) -> Row {
        rows(&screen(vec![plain(text, 80)])).remove(0)
    }

    /// Kinds and texts, without the blanks around them.
    fn shown(row: &Row) -> Vec<(Kind, &str)> {
        row.stretches
            .iter()
            .map(|stretch| (stretch.kind, stretch.text.trim()))
            .collect()
    }

    #[test]
    fn a_right_line_is_one_flow() {
        let row = row("● مرحبا بالعالم");
        assert_eq!(shown(&row), [(Kind::Flow, "● مرحبا بالعالم")]);
        assert_eq!(
            (row.stretches[0].cells.clone(), row.side),
            (0..80, Side::Right)
        );
        // Blanks after the text are not drawn.
        assert_eq!(row.stretches[0].text, "● مرحبا بالعالم");
    }

    #[test]
    fn indents_and_markers_keep_their_cells() {
        let body = |text| row(text).stretches[0].body;
        assert_eq!(body("مرحبا بالعالم"), 0);
        assert_eq!(body("  مرحبا بالعالم"), 2);
        assert_eq!(body("● مرحبا بالعالم"), 2);
        assert_eq!(body("  - (مرحبا) بالعالم"), 4);
        assert_eq!(row("│ - مرحبا │").stretches[1].body, 4);
    }

    /// Lines that go on in the next one, as wide as the first.
    fn wrapped(texts: &[&str]) -> Screen {
        let cols = texts.first().map_or(0, |text| text.chars().count());
        let mut lines: Vec<Line> = texts.iter().map(|text| plain(text, cols)).collect();
        for line in lines.iter_mut().rev().skip(1) {
            line.wraps = true;
        }
        screen(lines)
    }

    #[test]
    fn a_word_cut_at_the_edge_is_finished_there() {
        let rows = rows(&wrapped(&["مرحبا يا عالم مرحبا يا مو", "ضعهما. هنا"]));
        let (first, second) = (&rows[0].stretches[0], &rows[1].stretches[0]);
        assert_eq!(first.text, "مرحبا يا عالم مرحبا يا موضعهما.");
        assert_eq!(first.cells, 0..25);
        // The letters keep their cells, counted on behind the edge.
        assert_eq!(first.cell_of[24..], [24, 25, 26, 27, 28, 29, 30]);
        assert_eq!((rows[0].taken, rows[0].given), (6, 0));
        assert_eq!(second.text.trim(), "هنا");
        assert_eq!((second.cells.clone(), second.body), (0..25, 7));
        assert_eq!((rows[1].taken, rows[1].given), (0, 6));
        assert_eq!(second.inset, 0);
    }

    #[test]
    fn only_a_word_that_fits_is_finished() {
        for lines in [
            // Latin letters fill their cells.
            ["مو npm run build --all مو", "ضعهما هنا"],
            // Nothing is cut here.
            ["مرحبا يا عالم مرحبا يا من", " هنا"],
            ["مرحبا يا عالم مرحبا يا م ", "هنا"],
        ] {
            let rows = rows(&wrapped(&lines));
            let mut shown = rows[0].stretches[0].text.clone();
            shown.retain(|letter| !is_control(letter));
            assert_eq!(shown, lines[0].trim_end());
            assert_eq!((rows[0].taken, rows[1].given), (0, 0));
        }
    }

    #[test]
    fn no_word_moves_where_the_cursor_stands() {
        let screen = wrapped(&["مرحبا يا عالم مرحبا يا مو", "ضعهما هنا"]);
        let flips = Flips::new();
        for (cursor, taken) in [(0, 0), (1, 0), (2, 5)] {
            let options = Options {
                flips: &flips,
                listing: &[],
                cut: None,
                cursor: Some(cursor),
            };
            assert_eq!(lay_out(&screen, &options)[0].taken, taken);
        }
    }

    #[test]
    fn what_goes_on_starts_below_the_text() {
        let screen = wrapped(&[
            "● مرحبا يا عالم مرحبا يا ",
            "عالم مرحبا يا عالم مرحبا ",
            " - يا عالم",
        ]);
        let inset =
            |rows: &[Row]| -> Vec<u16> { rows.iter().map(|row| row.stretches[0].inset).collect() };
        assert_eq!(inset(&rows(&screen)), [2, 2, 2]);
        // The same when the first row is above the screen.
        let flips = Flips::new();
        let mut rest = screen.clone();
        rest.lines.remove(0);
        rest.ids.remove(0);
        let options = Options {
            flips: &flips,
            listing: &[],
            cut: Some(Cut {
                side: Side::Right,
                inset: Some(2),
            }),
            cursor: None,
        };
        assert_eq!(inset(&lay_out(&rest, &options)), [2, 2]);
        // A line the program broke itself has its own indent.
        let own = rows(&super::tests::screen(vec![
            plain("● مرحبا", 80),
            plain("   مرحبا", 80),
        ]));
        assert_eq!(inset(&own), [2, 3]);
    }

    #[test]
    fn arabic_in_a_left_line_is_an_island() {
        assert_eq!(
            shown(&row("Hello my dear مرحبا بكم world")),
            [
                (Kind::Grid, "Hello my dear"),
                (Kind::Island, "مرحبا بكم"),
                (Kind::Grid, "world")
            ]
        );
        assert_eq!(
            row("Hello my dear مرحبا بكم world").stretches[1].cells,
            14..23
        );
    }

    #[test]
    fn a_button_is_no_part_of_the_phrase_beside_it() {
        let highlighted = |cells: Range<usize>| {
            let mut line = plain("$ pick نعم لا", 80);
            line.looks.push(grid::Look {
                inverse: true,
                ..grid::Look::default()
            });
            for cell in &mut line.cells[cells] {
                cell.look = 2;
            }
            rows(&screen(vec![line])).remove(0)
        };
        // One word of a sentence, as a changed word in a diff.
        assert_eq!(shown(&highlighted(7..10))[1], (Kind::Island, "نعم لا"));
        // A button has blanks of its own colour around its word.
        assert_eq!(
            shown(&highlighted(6..11)),
            [
                (Kind::Grid, "$ pick"),
                (Kind::Island, "نعم"),
                (Kind::Grid, ""),
                (Kind::Island, "لا"),
                (Kind::Grid, "")
            ]
        );
    }

    #[test]
    fn quoted_arabic_with_english_is_one_island() {
        assert_eq!(
            shown(&row("echo 'المشروع مبني على Qt بلا مشكلة' | wc")),
            [
                (Kind::Grid, "echo '"),
                (Kind::Island, "المشروع مبني على Qt بلا مشكلة"),
                (Kind::Grid, "' | wc"),
            ]
        );
    }

    #[test]
    fn a_quote_that_goes_on_in_the_next_row_stays_one_quote() {
        let mut first = plain("echo 'المشروع مبني على", 22);
        first.wraps = true;
        let rows = rows(&screen(vec![first, plain("Qt بلا مشكلة' | wc", 22)]));
        assert_eq!(
            shown(&rows[1]),
            [(Kind::Island, "Qt بلا مشكلة"), (Kind::Grid, "' | wc")]
        );
    }

    /// Where each part begins and ends whose letters need not keep to their boxes.
    fn loose(row: &Row) -> Vec<(u16, u16)> {
        let ends = row.loose.iter().map(|cells| (cells.start, cells.end));
        ends.collect()
    }

    /// Rows of a typed command, as wide as the first one.
    fn command(texts: &[&str]) -> Vec<Row> {
        let mut screen = wrapped(texts);
        for line in &mut screen.lines {
            for cell in &mut Arc::make_mut(line).cells {
                cell.role = Role::Input;
            }
        }
        for cell in &mut Arc::make_mut(&mut screen.lines[0]).cells[..2] {
            cell.role = Role::Prompt;
        }
        rows(&screen)
    }

    #[test]
    fn a_word_of_a_command_is_drawn_whole_in_the_next_row() {
        let rows = command(&["$ echo 'مرحبا هذه Qt على W", "indows مرحبا' | wc"]);
        assert_eq!((rows[0].led, rows[0].lent), (0, 1));
        assert_eq!((rows[1].led, rows[1].lent), (1, 0));
        assert_eq!(
            shown(&rows[0]),
            [
                (Kind::Grid, "$ echo '"),
                (Kind::Island, "مرحبا هذه Qt على"),
                (Kind::Grid, "")
            ]
        );
        // It is one quote, wherever it was cut.
        assert_eq!(
            shown(&rows[1]),
            [(Kind::Island, "Windows مرحبا"), (Kind::Grid, "' | wc")]
        );
        assert_eq!(rows[1].stretches[0].cells, 0..13);
        assert_eq!(rows[1].stretches[0].cell_of[..3], [0, 1, 2]);
        assert_eq!(
            (loose(&rows[0]), loose(&rows[1])),
            (vec![(2, 26)], vec![(0, 27)])
        );
    }

    #[test]
    fn a_word_of_a_command_finds_room_in_every_row() {
        let rows = command(&[
            "$ echo مرحبا يا عالم مر",
            "حبا يا عالم مرحبا يا عا",
            "لم | wc",
        ]);
        let leads: Vec<_> = rows.iter().map(|row| (row.led, row.lent)).collect();
        assert_eq!(leads, [(0, 2), (2, 2), (2, 0)]);
        assert_eq!(shown(&rows[1])[0], (Kind::Island, "مرحبا يا عالم مرحبا يا"));
        assert_eq!(shown(&rows[2])[0], (Kind::Island, "عالم"));
    }

    #[test]
    fn a_quote_broken_at_a_blank_is_not_moved_in() {
        let rows = command(&["$ echo 'مرحبا يا عالم", " هذه تجربة' | wc"]);
        let first = &rows[1].stretches[0];
        assert_eq!((first.kind, first.cells.clone()), (Kind::Island, 0..10));
        assert_eq!(first.text, " هذه تجربة");
    }

    #[test]
    fn arabic_in_a_printed_sentence_is_as_wide_as_its_letters() {
        let row = row("Hello my dear مرحبا بكم world");
        assert_eq!((row.led, row.lent, loose(&row)), (0, 0, vec![(0, 80)]));
    }

    #[test]
    fn what_may_be_a_column_keeps_its_place() {
        // Each part goes back to its place at the next column.
        let parts = |text: &str| loose(&row(text));
        assert_eq!(parts("  name مرحبا بكم  42 ok"), [(2, 18)]);
        assert_eq!(
            parts(" id | name one two | مرحبا بكم | yes here"),
            [(20, 31)]
        );
        assert_eq!(parts("│ one two كلمة three │ x │"), [(1, 21)]);
        assert_eq!(parts("nothing here"), []);
        let mut screen = screen(vec![
            plain("let a = \"مرحبا بكم\" + 1;", 80),
            plain("                      ^ no", 80),
        ]);
        assert_eq!(loose(&rows(&screen)[0]), []);
        screen.lines.truncate(1);
        assert_eq!(loose(&rows(&screen)[0]), [(0, 80)]);
    }

    #[test]
    fn numbers_and_arabic_marks_stay_with_their_arabic() {
        assert_eq!(
            shown(&row("log of this job: فشل 12 مرة 30%، ok")),
            [
                (Kind::Grid, "log of this job:"),
                (Kind::Island, "فشل 12 مرة \u{2066}30%\u{2069}،"),
                (Kind::Grid, "ok")
            ]
        );
    }

    #[test]
    fn signs_of_the_shell_separate_islands() {
        assert_eq!(
            shown(&row("$ echo نعم > ملف | cat")),
            [
                (Kind::Grid, "$ echo"),
                (Kind::Island, "نعم"),
                (Kind::Grid, ">"),
                (Kind::Island, "ملف"),
                (Kind::Grid, "| cat"),
            ]
        );
    }

    #[test]
    fn parts_of_a_path_keep_their_order() {
        assert_eq!(
            shown(&row("https://a.com/مقالات/الخادم?page=2")),
            [
                (Kind::Grid, "https://a.com/"),
                (Kind::Island, "مقالات"),
                (Kind::Grid, "/"),
                (Kind::Island, "الخادم"),
                (Kind::Grid, "?page=2"),
            ]
        );
        assert_eq!(
            shown(&row("افتح ~/مقالات/الخادم الآن")),
            [(
                Kind::Flow,
                "افتح \u{2066}~/\u{200E}مقالات/\u{200E}الخادم\u{2069} الآن"
            )]
        );
    }

    #[test]
    fn code_in_a_right_line_is_isolated() {
        assert_eq!(
            shown(&row("شغّل ./src/a-b.ts ثم --force الآن")),
            [(
                Kind::Flow,
                "شغّل \u{2066}./src/a-b.ts\u{2069} ثم \u{2066}--force\u{2069} الآن"
            )]
        );
        // A command stays whole, a single plain word needs nothing.
        assert_eq!(
            shown(&row("شغّل git commit -m ثم Docker الآن")),
            [(
                Kind::Flow,
                "شغّل \u{2066}git commit -m\u{2069} ثم Docker الآن"
            )]
        );
        assert_eq!(
            shown(&row("الملفات a.ts، b.ts جاهزة 30%")),
            [(
                Kind::Flow,
                "الملفات \u{2066}a.ts\u{2069}، \u{2066}b.ts\u{2069} جاهزة \u{2066}30%\u{2069}"
            )]
        );
    }

    #[test]
    fn every_unit_knows_its_cell() {
        let row = row("شغّل a.ts 📦");
        let stretch = &row.stretches[0];
        assert_eq!(stretch.text, "شغّل \u{2066}a.ts\u{2069} 📦");
        assert_eq!(stretch.cell_of, [0, 1, 1, 2, 3, 4, 4, 5, 6, 7, 7, 8, 9, 9]);
        assert_eq!(stretch.cell_of.len(), stretch.text.encode_utf16().count());
    }

    #[test]
    fn an_incoming_override_is_shown_not_obeyed() {
        let row = row("report\u{202E}fdp.exe");
        assert_eq!(shown(&row), [(Kind::Grid, "report\u{FFFC}fdp.exe")]);
        let row = self::row("تم \u{2066}npm test\u{2069} بنجاح");
        assert_eq!(row.side, Side::Right);
        assert!(row.stretches[0].text.contains("\u{FFFC}"));
    }

    #[test]
    fn as_received_gives_one_grid_per_row() {
        let mut screen = screen(vec![plain("مرحبا بالعالم", 80), plain("ab", 80)]);
        screen.as_received = true;
        for row in rows(&screen) {
            assert_eq!(row.stretches.len(), 1);
            assert_eq!((row.stretches[0].kind, row.side), (Kind::Grid, Side::Left));
        }
    }

    #[test]
    fn a_flip_changes_the_whole_paragraph() {
        let mut first = plain(&"word ".repeat(16), 80);
        first.wraps = true;
        let screen = screen(vec![plain("x", 80), first, plain("مرحبا word", 80)]);
        let flips = Flips::from([([1, 0], Side::Right)]);
        let options = Options {
            flips: &flips,
            listing: &[],
            cut: None,
            cursor: None,
        };
        let sides = |rows: Vec<Row>| rows.iter().map(|row| row.side).collect::<Vec<_>>();
        assert_eq!(sides(rows(&screen)), [Side::Left; 3]);
        assert_eq!(
            sides(lay_out(&screen, &options)),
            [Side::Left, Side::Right, Side::Right]
        );
    }

    #[test]
    fn listings_and_commands_stay_at_the_left() {
        let mut typed = plain("$ git commit إصلاح اتجاه النص", 80);
        for cell in &mut typed.cells[..2] {
            cell.role = Role::Prompt;
        }
        for cell in &mut typed.cells[2..29] {
            cell.role = Role::Input;
        }
        let screen = screen(vec![plain("المقالات", 80), typed]);
        let flips = Flips::new();
        let options = Options {
            flips: &flips,
            listing: &[true],
            cut: None,
            cursor: None,
        };
        for row in lay_out(&screen, &options) {
            assert_eq!(row.side, Side::Left);
        }
    }

    #[test]
    fn names_in_a_listing_keep_their_columns() {
        let screen = screen(vec![plain("تقرير السنة  صور  قديم  notes", 80)]);
        let flips = Flips::new();
        let options = Options {
            flips: &flips,
            listing: &[true],
            cut: None,
            cursor: None,
        };
        let rows = lay_out(&screen, &options);
        let names: Vec<String> = shown(&rows[0])
            .into_iter()
            .filter(|(kind, _)| *kind == Kind::Island)
            .map(|(_, text)| text.to_owned())
            .collect();
        assert_eq!(names, ["تقرير السنة", "صور", "قديم"]);
    }

    #[test]
    fn unclear_columns_stay_where_they_are() {
        assert_eq!(
            shown(&row("[1] Allow تنفيذ الأمر   [2] Deny")),
            [
                (Kind::Grid, "[1] Allow"),
                (Kind::Island, "تنفيذ الأمر"),
                (Kind::Grid, "[2] Deny")
            ]
        );
        let row = row("│ 42 │ رسالة خطأ │ 7% │");
        assert_eq!(row.stretches[1].kind, Kind::Flow);
        assert_eq!(row.stretches[1].cells, 6..17);
        assert_eq!(row.stretches[1].text, " رسالة خطأ");
    }

    #[test]
    fn vim_shapes_are_undone_in_text() {
        let row = row("\u{FE91}\u{FEFC}\u{FEA9}");
        assert_eq!(shown(&row), [(Kind::Flow, "بلاد")]);
        assert_eq!(row.stretches[0].cell_of, [0, 1, 1, 2]);
    }

    #[test]
    fn a_new_word_changes_the_side_at_most_once() {
        for text in [
            "Docker لا يعمل اليوم",
            "❯ README.md هو الملف الأول في المشروع",
        ] {
            let mut sides: Vec<Side> = text
                .char_indices()
                .map(|(at, _)| row(&text[..at]).side)
                .collect();
            sides.push(row(text).side);
            let changes = sides.windows(2).filter(|pair| pair[0] != pair[1]).count();
            assert_eq!((changes, sides.last()), (1, Some(&Side::Right)), "{text}");
        }
    }

    #[test]
    fn stretches_cover_every_cell_once() {
        for text in [
            "",
            "abc",
            "a مرحبا",
            "│ x │ مرحبا │",
            "مرحبا   abc",
            "界مرحبا",
        ] {
            let row = row(text);
            let mut next = 0;
            for stretch in &row.stretches {
                assert_eq!(stretch.cells.start, next, "{text}");
                next = stretch.cells.end;
            }
            assert_eq!(next, 80, "{text}");
        }
    }

    #[test]
    fn odd_lines_never_stop_the_program() {
        const PIECES: [&str; 40] = [
            " ",
            " ",
            " ",
            "  ",
            "مرحبا",
            "نَصٌّ",
            "ملف",
            "٣",
            "abc",
            "x",
            "12",
            "-",
            "--all",
            "\"",
            "'",
            "«",
            "»",
            "`",
            "(",
            ")",
            "[",
            "|",
            "│",
            "─",
            "✓",
            "●",
            "❯",
            "📦",
            "界",
            "/",
            "\\",
            "//",
            "# ",
            ",",
            ";",
            ":",
            ".md",
            "https://",
            "$",
            "\u{202E}",
        ];
        // The same lines every time, so that a failure can be repeated.
        let mut seed: u64 = 7;
        let mut next = |below: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            usize::try_from(seed >> 33).expect("31 bits") % below
        };
        for _ in 0..4000 {
            let lines = (0..3)
                .map(|_| {
                    let text: String = (0..next(12)).map(|_| PIECES[next(40)]).collect();
                    plain(&text, 80)
                })
                .collect();
            let screen = screen(lines);
            for row in rows(&screen) {
                let cells: usize = row.stretches.iter().map(|s| s.cells.len()).sum();
                assert!(cells >= 80, "{:?}", screen.lines);
            }
        }
    }
}
