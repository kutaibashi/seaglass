//! Turns a screen into the rows the window draws, and sends each only once.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use arabic::layout::{Cut, Flips, Kind, Options, Row, Stretch, lay_out};
use arabic::side::Side;
use assistants::{Asked, Assistant};
use grid::{Cursor, Layer, Line, Look, Picture, Report, Role, Screen, State, Underline};

use talks::is_read;

use crate::desk::plain;
use crate::ffi;

// The arrow keys, and the ones on the number block, as Linux numbers them.
const LEFT: u32 = 105;
const RIGHT: u32 = 106;
const NUMBER_4: u32 = 75;
const NUMBER_6: u32 = 77;

/// What the window already has.
#[derive(Default)]
pub struct View {
    sent: HashMap<[u64; 2], Sent>,
    last_serial: u64,
    /// The images the window has.
    images: HashSet<u64>,
    /// The rows whose side the person chose.
    chosen: HashMap<[u64; 2], Chosen>,
    /// The rows that go on with the paragraph of the row above, for when that
    /// one has scrolled away: their text in short, and their side.
    continued: HashMap<[u64; 2], (u64, Cut)>,
    last: Option<Screen>,
    /// Left and Right change places where the cursor is now.
    swapping: bool,
    /// The AI that has the keyboard.
    pub assistant: Option<Assistant>,
    /// The person wants Left and Right sent as they are, whatever the text.
    pub arrows_as_pressed: bool,
}

/// More rows than this are remembered only while they are on the screen.
const REMEMBERED: usize = 20_000;

/// A side goes with a text. Programs write other texts into the same row.
struct Chosen {
    text: String,
    side: Side,
}

struct Sent {
    line: Arc<Line>,
    /// The next line, if some of its cells are drawn here.
    next: Option<Arc<Line>>,
    /// The line above, if some of its cells are.
    above: Option<Arc<Line>>,
    row: Row,
    /// The cell of a cursor the program painted, which we draw ourselves.
    painted: Option<u16>,
    /// See `ffi::RowData`.
    ground_goes_on: bool,
    serial: u64,
}

impl View {
    /// What the window needs to show a screen.
    pub fn frame(&mut self, screen: &Screen) -> ffi::Frame {
        self.guarded(screen, Self::draw)
    }

    fn draw(&mut self, screen: &Screen) -> ffi::Frame {
        let painted = painted_cursor(screen);
        let rows = self.rows(screen, painted);
        let images = self.new_images(&screen.pictures);
        let mut frame = ffi::Frame {
            fresh: true,
            rows,
            pictures: screen.pictures.iter().map(picture_data).collect(),
            images,
            cols: screen.cols,
            rows_total: screen.bar.total,
            rows_above: screen.bar.above,
            selected: selected(screen),
            found: found(screen),
            failed: screen.failed.iter().map(failed_data).collect(),
            on_top: (screen.on_top.as_ref())
                .map_or_else(String::new, |on_top| plain(&on_top.line, 500)),
            on_top_row: screen.on_top.as_ref().map_or(0, |on_top| on_top.row),
            typed: (screen.typed.as_ref()).map_or_else(String::new, |typed| typed.text.clone()),
            typing_more: screen.typed.as_ref().is_some_and(|typed| typed.more),
            typed_row: (screen.typed.as_ref())
                .and_then(|typed| i32::try_from(typed.row).ok())
                .unwrap_or(-1),
            title: screen.title.clone(),
            waiting: self.waiting(screen),
            choices: self.choices(screen),
            asked: self.asked(screen),
            ..ffi::Frame::default()
        };
        if let Some(cursor) = painted.or(screen.cursor) {
            frame.cursor_row = cursor.row;
            frame.cursor_cell = cursor.cell;
            frame.cursor_visible = cursor.visible;
            frame.cursor_block = cursor.block;
            frame.arrows_swapped = self.swaps_arrows(screen, cursor);
        }
        self.swapping = frame.arrows_swapped;
        self.last = Some(screen.clone());
        frame
    }

    /// Draws a screen. A fault in there would end the window with all its
    /// programs, so then the rows are shown as they came. If even that fails,
    /// the window keeps what it has.
    fn guarded(
        &mut self,
        screen: &Screen,
        draw: impl Fn(&mut Self, &Screen) -> ffi::Frame,
    ) -> ffi::Frame {
        if let Ok(frame) = catch_unwind(AssertUnwindSafe(|| draw(self, screen))) {
            return frame;
        }
        self.forget();
        let plain = Screen {
            as_received: true,
            ..screen.clone()
        };
        let frame = catch_unwind(AssertUnwindSafe(|| draw(self, &plain)));
        self.last = Some(screen.clone());
        frame.unwrap_or_default()
    }

    /// The screen that was shown last, drawn anew.
    pub fn again(&mut self) -> ffi::Frame {
        self.last
            .take()
            .map_or_else(ffi::Frame::default, |screen| self.frame(&screen))
    }

    /// Shows the paragraph of a row from its other side.
    pub fn flip(&mut self, row: u16) {
        let Some(screen) = &self.last else { return };
        let row_of = |id: &[u64; 2]| self.sent.get(id).map(|sent| &sent.row);
        let Some(flipped) = screen.ids.get(usize::from(row)).and_then(row_of) else {
            return;
        };
        let side = match flipped.side {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        };
        // Every row remembers, for when the first ones scroll away.
        for (id, line) in screen.ids.iter().zip(&screen.lines) {
            let belongs = row_of(id)
                .is_some_and(|row| row.paragraph.is_some() && row.paragraph == flipped.paragraph);
            if belongs {
                let text = line.text.trim().to_owned();
                self.chosen.insert(*id, Chosen { text, side });
            }
        }
    }

    /// Lets the chosen sides go where their texts went.
    fn follow(&mut self, screen: &Screen) {
        let rows = || screen.ids.iter().zip(&screen.lines);
        // All at once, so that rows moving down don't write over each other.
        let held: Vec<_> = rows()
            .filter_map(|(id, line)| Some((*id, line.text.trim(), self.chosen.remove(id)?)))
            .collect();
        for (id, text, chosen) in held {
            if chosen.text == text {
                self.chosen.insert(id, chosen);
                continue;
            }
            let was_there = |id: &[u64; 2]| {
                self.last.as_ref().is_some_and(|last| {
                    let mut before = last.ids.iter().zip(&last.lines);
                    before.any(|(known, line)| known == id && line.text.trim() == chosen.text)
                })
            };
            let place = rows()
                .find(|(id, line)| line.text.trim() == chosen.text && !was_there(id))
                .map(|(id, _)| *id);
            if let Some(place) = place {
                self.chosen.insert(place, chosen);
            } else if is_edited(&chosen.text, text) {
                let text = text.to_owned();
                let edited = Chosen { text, ..chosen };
                self.chosen.entry(id).or_insert(edited);
            }
        }
    }

    /// Notes the rows that go on with the paragraph of the row above.
    fn remember(&mut self, screen: &Screen, rows: &[Row], cut: Option<Cut>) {
        let mut above: Option<(&Line, &Row)> = None;
        for ((id, line), row) in screen.ids.iter().zip(&screen.lines).zip(rows) {
            let known = match above {
                None => cut.map(|cut| Cut {
                    side: row.side,
                    ..cut
                }),
                Some((upper, above)) => {
                    let goes_on = row.paragraph.is_some() && row.paragraph == above.paragraph;
                    let first = row.stretches.first().filter(|_| upper.wraps);
                    goes_on.then(|| Cut {
                        side: row.side,
                        inset: first.map(|first| first.inset),
                    })
                }
            };
            if let Some(known) = known {
                self.continued.insert(*id, (in_short(line), known));
            } else {
                self.continued.remove(id);
            }
            above = Some((line, row));
        }
        if self.continued.len() > REMEMBERED {
            self.continued.retain(|id, _| screen.ids.contains(id));
        }
    }

    /// Has every row and image sent again.
    pub fn forget(&mut self) {
        self.sent.clear();
        self.images.clear();
    }

    /// The images the window does not have. It keeps only those it shows.
    fn new_images(&mut self, pictures: &[Picture]) -> Vec<ffi::ImageData> {
        let mut shown = HashSet::new();
        let mut new = Vec::new();
        for picture in pictures {
            let image = &picture.image;
            if shown.insert(image.serial) && !self.images.contains(&image.serial) {
                new.push(ffi::ImageData {
                    serial: image.serial,
                    width: image.width,
                    height: image.height,
                    pixels: image.pixels.clone(),
                });
            }
        }
        self.images = shown;
        new
    }

    /// The place of the key to send for a pressed one.
    pub fn aim(&self, press: &ffi::KeyPress) -> u32 {
        match press.position {
            LEFT if self.swapping => RIGHT,
            RIGHT if self.swapping => LEFT,
            NUMBER_4 if self.swapping && press.text.is_empty() => NUMBER_6,
            NUMBER_6 if self.swapping && press.text.is_empty() => NUMBER_4,
            position => position,
        }
    }

    /// The name of a program that waits for the person.
    fn waiting(&self, screen: &Screen) -> String {
        let blocked = |status: &&Report| status.state == State::Blocked;
        let Some(status) = screen.status.as_ref().filter(blocked) else {
            return String::new();
        };
        if self.assistant == Some(Assistant::Claude) || status.app == "claude-code" {
            "Claude".to_owned()
        } else if status.app.is_empty() {
            screen.title.clone()
        } else {
            status.app.clone()
        }
    }

    /// The AI that asks something with answers to choose from, and its lines.
    fn asker<'a>(&self, screen: &'a Screen) -> Option<(Assistant, Vec<&'a str>)> {
        let assistant = self.assistant?;
        // The others show the cursor where something is to be written, and a number
        // would only be written there.
        let writes = screen.cursor.is_some_and(|cursor| cursor.visible);
        if assistant != Assistant::Claude && writes {
            return None;
        }
        Some((assistant, lines_of(assistant, screen)))
    }

    /// What an AI asks permission for.
    fn asked(&self, screen: &Screen) -> ffi::WishData {
        let asked = self.asker(screen).and_then(|(assistant, lines)| {
            let choices = assistants::choices(assistant, &lines);
            let begin = ground_begins(screen, choices.first()?.first);
            assistants::asked(assistant, &lines, usize::from(screen.cols), begin, &choices)
        });
        let (kind, text) = match asked {
            None => return ffi::WishData::default(),
            Some(Asked::Command(line)) => (ffi::WishKind::Command, line),
            Some(Asked::Create(file)) => (ffi::WishKind::Create, file),
            Some(Asked::Edit(file)) => (ffi::WishKind::Edit, file),
            Some(Asked::Read(file)) => (ffi::WishKind::Read, file),
            Some(Asked::Fetch(from)) => (ffi::WishKind::Fetch, from),
        };
        ffi::WishData { kind, text }
    }

    /// The answers below a question of an AI, while the end is in sight.
    fn choices(&self, screen: &Screen) -> Vec<ffi::ChoiceData> {
        let below = screen.bar.total.saturating_sub(screen.bar.above);
        if usize::try_from(below).is_ok_and(|below| below > screen.lines.len()) {
            return Vec::new();
        }
        let Some((assistant, lines)) = self.asker(screen) else {
            return Vec::new();
        };
        let row = |row: usize| u16::try_from(row).unwrap_or(u16::MAX);
        (assistants::choices(assistant, &lines).into_iter())
            .filter_map(|choice| {
                let cells = &screen.lines.get(choice.first)?.cells;
                let cell = cells
                    .iter()
                    .position(|cell| cell.at as usize == choice.at)?;
                Some(ffi::ChoiceData {
                    number: choice.number,
                    first: row(choice.first),
                    last: row(choice.last),
                    cell: row(cell),
                    chosen: choice.chosen,
                })
            })
            .collect()
    }

    fn swaps_arrows(&self, screen: &Screen, cursor: Cursor) -> bool {
        let row = usize::from(cursor.row);
        let Some(sent) = screen.ids.get(row).and_then(|id| self.sent.get(id)) else {
            return false;
        };
        // The cursor mostly stands on a blank after what was typed.
        let cell = usize::from(cursor.cell);
        let typed = [Some(cell), cell.checked_sub(1)]
            .into_iter()
            .flatten()
            .filter_map(|cell| sent.line.cells.get(cell))
            .any(|cell| cell.role == Role::Input);
        let role = if typed { Role::Input } else { Role::Output };
        // One of them may run on another computer.
        let report = screen.status.as_ref();
        let speaker = report.and_then(|report| Assistant::of_report(&report.app));
        let writes = [self.assistant, speaker].into_iter().flatten().any(is_read);
        arrows_swapped(&sent.row, role, writes, !self.arrows_as_pressed)
    }

    /// The rows of a screen, empty where the window has them already.
    fn rows(&mut self, screen: &Screen, painted: Option<Cursor>) -> Vec<ffi::RowData> {
        self.follow(screen);
        let flips: Flips = (screen.ids.iter())
            .filter_map(|id| Some((*id, self.chosen.get(id)?.side)))
            .collect();
        let first = screen.ids.first().zip(screen.lines.first());
        let cut = first.and_then(|(id, line)| {
            let (text, cut) = self.continued.get(id)?;
            (*text == in_short(line)).then_some(*cut)
        });
        let cursor = painted.or(screen.cursor.filter(|cursor| cursor.visible));
        let options = Options {
            flips: &flips,
            listing: &screen.listing,
            cut,
            cursor: cursor.map(|cursor| cursor.row),
        };
        let laid_out = lay_out(screen, &options);
        self.remember(screen, &laid_out, cut);
        let mut sent = HashMap::with_capacity(laid_out.len());
        let mut rows = Vec::with_capacity(laid_out.len());
        let sources = screen.lines.iter().zip(&screen.ids);
        let mut above: Option<&Arc<Line>> = None;
        for (index, (row, (line, id))) in laid_out.into_iter().zip(sources).enumerate() {
            let ground_goes_on = above.is_some_and(|above| ground_goes_on(above, line));
            let upper = above.filter(|_| row.led > 0);
            above = Some(line);
            let next = screen.lines.get(index + 1).filter(|_| row.taken > 0);
            let painted = painted
                .filter(|cursor| usize::from(cursor.row) == index)
                .map(|cursor| cursor.cell);
            let known = self.sent.remove(id).filter(|known| {
                known.row == row
                    && known.line == *line
                    && known.next.as_ref() == next
                    && known.above.as_ref() == upper
                    && known.painted == painted
                    && known.ground_goes_on == ground_goes_on
            });
            let now = if let Some(known) = known {
                rows.push(ffi::RowData {
                    serial: known.serial,
                    ..ffi::RowData::default()
                });
                known
            } else {
                self.last_serial += 1;
                let mut data = row_data(&row, line, self.last_serial);
                if let Some(next) = next {
                    take_looks(&mut data, next);
                }
                if let Some(upper) = upper {
                    lead_looks(&mut data, upper);
                }
                data.ground_goes_on = ground_goes_on;
                if let Some(cell) = painted {
                    clear_cell(&mut data, cell);
                }
                rows.push(data);
                Sent {
                    line: Arc::clone(line),
                    next: next.map(Arc::clone),
                    above: upper.map(Arc::clone),
                    row,
                    painted,
                    ground_goes_on,
                    serial: self.last_serial,
                }
            };
            sent.insert(*id, now);
        }
        self.sent = sent;
        rows
    }
}

/// Whether a text is the other one after some typing: one begins with the
/// other, or at least half of the longer one stayed, counted from both ends.
fn is_edited(before: &str, now: &str) -> bool {
    if before.is_empty() || now.is_empty() {
        return false;
    }
    if before.starts_with(now) || now.starts_with(before) {
        return true;
    }
    let (one, other) = (before.chars().count(), now.chars().count());
    let same = |(one, other): &(char, char)| one == other;
    let start = before.chars().zip(now.chars()).take_while(same).count();
    let ends = before.chars().rev().zip(now.chars().rev());
    let end = ends.take_while(same).count().min(one.min(other) - start);
    (start + end) * 2 >= one.max(other)
}

/// A text as a number, to know it again.
fn in_short(line: &Line) -> u64 {
    let mut hasher = DefaultHasher::new();
    line.text.hash(&mut hasher);
    hasher.finish()
}

fn selected(screen: &Screen) -> Vec<ffi::Selected> {
    let rows = (0..).zip(&screen.selected);
    rows.filter_map(|(row, cells)| {
        let cells = cells.as_ref()?;
        Some(ffi::Selected {
            row,
            from: cells.start,
            to: cells.end,
        })
    })
    .collect()
}

fn failed_data(failed: &grid::Failed) -> ffi::FailedData {
    let since = failed.at.duration_since(UNIX_EPOCH).unwrap_or_default();
    ffi::FailedData {
        row: failed.row,
        code: failed.code,
        at: i64::try_from(since.as_secs()).unwrap_or_default(),
        took: u64::try_from(failed.took.as_millis()).unwrap_or(u64::MAX),
    }
}

fn found(screen: &Screen) -> Vec<ffi::FoundCells> {
    let found = screen.found.iter();
    found
        .map(|found| ffi::FoundCells {
            row: found.row,
            from: found.cells.start,
            to: found.cells.end,
            current: found.current,
        })
        .collect()
}

/// Whether Left and Right change places before they are sent. That depends on
/// the paragraph and not on the letter, so the cursor never gets stuck between
/// two languages. Programs that edit in their own way get the keys unchanged.
fn arrows_swapped(row: &Row, role: Role, writes: bool, setting: bool) -> bool {
    setting && row.side == Side::Right && (role == Role::Input || writes)
}

/// The cursor of a program that hides the real one and paints a blank instead:
/// the only cell of the screen that is blank and has a ground of its own.
fn painted_cursor(screen: &Screen) -> Option<Cursor> {
    if screen.cursor.is_none_or(|cursor| cursor.visible) {
        return None;
    }
    let mut found = None;
    for (row, line) in screen.lines.iter().enumerate() {
        let ground = |cell: usize| {
            let look = line.look_of(cell);
            (look.bg, look.inverse)
        };
        if line
            .looks
            .iter()
            .all(|look| look.bg.is_none() && !look.inverse)
        {
            continue;
        }
        for cell in 0..line.cells.len() {
            let own = ground(cell);
            let alone = own != (None, false)
                && line.text_of(cell) == " "
                && (cell == 0 || ground(cell - 1) != own)
                && ground(cell + 1) != own;
            if !alone {
                continue;
            }
            if found.is_some() {
                return None;
            }
            found = Some(Cursor {
                row: u16::try_from(row).ok()?,
                cell: u16::try_from(cell).ok()?,
                visible: true,
                block: false,
            });
        }
    }
    found
}

/// Adds the looks of the cells a row takes from the next one.
fn take_looks(data: &mut ffi::RowData, next: &Line) {
    let before = u16::try_from(data.looks.len()).unwrap_or(u16::MAX);
    data.looks.extend(next.looks.iter().map(look_data));
    let cells = next.cells.iter().take(usize::from(data.taken));
    data.look_of
        .extend(cells.map(|cell| before.saturating_add(cell.look)));
}

/// Adds the looks of the cells a row draws of the one above, in front.
fn lead_looks(data: &mut ffi::RowData, above: &Line) {
    let before = u16::try_from(data.looks.len()).unwrap_or(u16::MAX);
    data.looks.extend(above.looks.iter().map(look_data));
    let first = above.cells.len().saturating_sub(usize::from(data.led));
    let looks = above.cells.iter().skip(first);
    let looks = looks.map(|cell| before.saturating_add(cell.look));
    data.look_of.splice(0..0, looks);
}

/// Whether a line is full of one ground, and the next goes on with it.
fn ground_goes_on(above: &Line, line: &Line) -> bool {
    let ground = above.look_of(0).bg;
    let last = above.cells.len().saturating_sub(1);
    above.wraps
        && ground.is_some()
        && above.look_of(last).bg == ground
        && line.look_of(0).bg == ground
}

/// Takes the ground away from a cell.
fn clear_cell(row: &mut ffi::RowData, cell: u16) {
    let Ok(plain) = u16::try_from(row.looks.len()) else {
        return;
    };
    if let Some(look) = row.look_of.get_mut(usize::from(cell)) {
        *look = plain;
        row.looks.push(look_data(&Look::default()));
    }
}

fn row_data(row: &Row, line: &Line, serial: u64) -> ffi::RowData {
    ffi::RowData {
        serial,
        fresh: true,
        right: row.side == Side::Right,
        ground_goes_on: false,
        given: row.given,
        taken: row.taken,
        led: row.led,
        lent: row.lent,
        loose: (row.loose.iter())
            .flat_map(|cells| [cells.start, cells.end])
            .collect(),
        stretches: row.stretches.iter().map(stretch_data).collect(),
        looks: line.looks.iter().map(look_data).collect(),
        look_of: line.cells.iter().map(|cell| cell.look).collect(),
    }
}

fn stretch_data(stretch: &Stretch) -> ffi::StretchData {
    ffi::StretchData {
        start: stretch.cells.start,
        end: stretch.cells.end,
        body: stretch.body,
        inset: stretch.inset,
        kind: match stretch.kind {
            Kind::Grid => ffi::Kind::Grid,
            Kind::Flow => ffi::Kind::Flow,
            Kind::Island => ffi::Kind::Island,
        },
        text: stretch.text.clone(),
        cell_of: stretch.cell_of.clone(),
    }
}

fn picture_data(picture: &Picture) -> ffi::PictureData {
    let (wide, high) = (
        f64::from(picture.cell_px.0.max(1)),
        f64::from(picture.cell_px.1.max(1)),
    );
    let [part_left, part_top, part_width, part_height] = picture.part;
    ffi::PictureData {
        left: f64::from(picture.cell) + f64::from(picture.offset.0) / wide,
        top: f64::from(picture.row) + f64::from(picture.offset.1) / high,
        width: f64::from(picture.size.0) / wide,
        height: f64::from(picture.size.1) / high,
        image: picture.image.serial,
        layer: match picture.layer {
            Layer::UnderGrounds => ffi::Layer::UnderGrounds,
            Layer::UnderText => ffi::Layer::UnderText,
            Layer::OverText => ffi::Layer::OverText,
        },
        part_left,
        part_top,
        part_width,
        part_height,
    }
}

fn look_data(look: &Look) -> ffi::LookData {
    let colour = |colour: Option<[u8; 3]>| {
        colour.map_or(0, |[red, green, blue]| {
            u32::from_be_bytes([0xFF, red, green, blue])
        })
    };
    ffi::LookData {
        text: colour(look.fg),
        ground: colour(look.bg),
        bold: look.bold,
        dim: look.dim,
        italic: look.italic,
        inverse: look.inverse,
        hidden: look.hidden,
        strike: look.strike,
        underline: match look.underline {
            Underline::None => ffi::Underline::None,
            Underline::Single => ffi::Underline::Single,
            Underline::Double => ffi::Underline::Double,
            Underline::Curly => ffi::Underline::Curly,
            Underline::Dotted => ffi::Underline::Dotted,
            Underline::Dashed => ffi::Underline::Dashed,
        },
        line: colour(look.line),
        link: look.link,
    }
}

/// What Claude says. On a ground of its own is what the person said.
/// The first of the rows right above this one that share a ground of their own.
fn ground_begins(screen: &Screen, row: usize) -> Option<usize> {
    let ground = |row: usize| screen.lines.get(row)?.look_of(0).bg;
    let last = row.checked_sub(1)?;
    let own = ground(last)?;
    let above = (0..last).rev().take_while(|row| ground(*row) == Some(own));
    Some(above.last().unwrap_or(last))
}

fn lines_of(assistant: Assistant, screen: &Screen) -> Vec<&str> {
    (screen.lines.iter())
        .map(|line| match line.look_of(0).bg {
            Some(_) if assistant == Assistant::Claude => "",
            _ => line.text.as_str(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use grid::Cell;

    use super::*;

    fn line(text: &str) -> Arc<Line> {
        let cells = text
            .char_indices()
            .map(|(at, _)| Cell {
                at: u32::try_from(at).expect("a short text"),
                width: 1,
                ..Cell::default()
            })
            .collect();
        Arc::new(Line {
            text: text.to_owned(),
            cells,
            looks: vec![Look {
                fg: Some([1, 2, 3]),
                bold: true,
                ..Look::default()
            }],
            wraps: false,
        })
    }

    fn screen(rows: &[(u64, &str)]) -> Screen {
        Screen {
            lines: rows.iter().map(|(_, text)| line(text)).collect(),
            ids: rows.iter().map(|(id, _)| [*id, 0]).collect(),
            cols: 9,
            ..Screen::default()
        }
    }

    #[test]
    fn a_row_crosses_with_its_order_and_looks() {
        let rows = View::default().frame(&screen(&[(1, "ab مرحبا ")])).rows;
        let [row] = &rows[..] else { panic!("one row") };
        assert!(row.fresh && !row.right);
        let shown: Vec<_> = row
            .stretches
            .iter()
            .map(|part| (part.kind, part.text.as_str(), part.start, part.end))
            .collect();
        assert_eq!(
            shown,
            [
                (ffi::Kind::Grid, "ab ", 0, 3),
                (ffi::Kind::Island, "مرحبا", 3, 8),
                (ffi::Kind::Grid, " ", 8, 9)
            ]
        );
        assert_eq!((row.looks[0].text, row.looks[0].ground), (0xFF01_0203, 0));
        assert!(row.looks[0].bold);
        assert_eq!(row.look_of, [0; 9]);
    }

    #[test]
    fn the_answers_of_claude_are_told_while_the_end_is_in_sight() {
        let mut asked = screen(&[(1, "Now?"), (2, " ❯ 1. Yes"), (3, "   2. No ")]);
        asked.bar.total = 3;
        let mut view = View {
            assistant: Some(Assistant::Claude),
            ..View::default()
        };
        let told: Vec<_> = (view.frame(&asked).choices.iter())
            .map(|choice| {
                (
                    choice.number,
                    choice.first,
                    choice.last,
                    choice.cell,
                    choice.chosen,
                )
            })
            .collect();
        assert_eq!(told, [(1, 1, 1, 3, true), (2, 2, 2, 3, false)]);
        // Further up in the output, the keys would go to something unseen.
        asked.bar.total = 9;
        assert_eq!(view.frame(&asked).choices, []);
        asked.bar.above = 6;
        assert_eq!(view.frame(&asked).choices.len(), 2);
        // The person said it.
        let mut said = asked.clone();
        for line in &mut said.lines {
            let line = Arc::make_mut(line);
            line.looks = vec![Look {
                bg: Some([50, 50, 50]),
                ..Look::default()
            }];
        }
        assert_eq!(view.frame(&said).choices, []);
        // Any other program.
        for other in [None, Some(Assistant::Codex), Some(Assistant::Gemini)] {
            view.assistant = other;
            assert_eq!(view.frame(&asked).choices, []);
        }
    }

    #[test]
    fn the_answers_of_codex_and_antigravity_are_told_while_nothing_is_written() {
        for (assistant, arrow) in [(Assistant::Codex, '›'), (Assistant::Antigravity, '>')] {
            let first = format!("{arrow} 1. Yes");
            let mut asked = screen(&[(1, "Now?"), (2, &first), (3, "  2. No")]);
            asked.bar.total = 3;
            let mut view = View {
                assistant: Some(assistant),
                ..View::default()
            };
            asked.cursor = cursor_at(0, 0, false);
            let numbers = |frame: &ffi::Frame| -> Vec<_> {
                frame.choices.iter().map(|choice| choice.number).collect()
            };
            assert_eq!(numbers(&view.frame(&asked)), [1, 2]);
            // Codex draws its questions on a ground of their own.
            for line in &mut asked.lines {
                Arc::make_mut(line).looks = vec![Look {
                    bg: Some([50, 50, 50]),
                    ..Look::default()
                }];
            }
            assert_eq!(numbers(&view.frame(&asked)), [1, 2]);
            // The number would stand in a field for text.
            asked.cursor = cursor_at(2, 4, true);
            assert_eq!(numbers(&view.frame(&asked)), [0u8; 0]);
        }
    }

    #[test]
    fn what_the_others_ask_for_is_told() {
        let rows = [
            "  Would you like to run the following command?",
            "  ",
            "  $ rm a",
            "  ",
            "› 1. Yes, proceed (y)",
            "  2. No (esc)",
        ];
        let rows = [0, 1, 2, 3, 4, 5].map(|at| (at as u64 + 1, rows[at]));
        let mut asked = screen(&rows);
        asked.cols = 80;
        let mut view = View {
            assistant: Some(Assistant::Codex),
            ..View::default()
        };
        let told = view.frame(&asked).asked;
        assert_eq!((told.kind, &*told.text), (ffi::WishKind::Command, "rm a"));
        view.assistant = None;
        assert_eq!(view.frame(&asked).asked.kind, ffi::WishKind::Nothing);
        // What it said before looks the same, and has no ground.
        view.assistant = Some(Assistant::Codex);
        let said = [rows[0].1, "  ", "  $ ls"];
        let all: Vec<_> = (1..)
            .zip(said.into_iter().chain(rows.map(|row| row.1)))
            .collect();
        let mut asked = screen(&all);
        asked.cols = 80;
        assert_eq!(view.frame(&asked).asked.kind, ffi::WishKind::Nothing);
        for line in &mut asked.lines[3..] {
            Arc::make_mut(line).looks = vec![Look {
                bg: Some([50, 50, 50]),
                ..Look::default()
            }];
        }
        let told = view.frame(&asked).asked;
        assert_eq!((told.kind, &*told.text), (ffi::WishKind::Command, "rm a"));
    }

    #[test]
    fn the_line_under_a_letter_crosses_with_its_colour() {
        let look = |underline, line| {
            let look = look_data(&Look {
                underline,
                line,
                ..Look::default()
            });
            (look.underline, look.line)
        };
        assert_eq!(look(Underline::None, None), (ffi::Underline::None, 0));
        assert_eq!(
            look(Underline::Curly, Some([1, 2, 3])),
            (ffi::Underline::Curly, 0xFF01_0203)
        );
        let kinds = [
            (Underline::Single, ffi::Underline::Single),
            (Underline::Double, ffi::Underline::Double),
            (Underline::Dotted, ffi::Underline::Dotted),
            (Underline::Dashed, ffi::Underline::Dashed),
        ];
        for (kind, crossed) in kinds {
            assert_eq!(look(kind, None), (crossed, 0));
        }
    }

    #[test]
    fn a_picture_crosses_with_its_pixels_only_once() {
        let picture = |serial: u64, row: i32| Picture {
            image: Arc::new(grid::Image {
                serial,
                width: 2,
                height: 1,
                pixels: vec![7; 8],
            }),
            layer: Layer::UnderText,
            cell: 3,
            row,
            offset: (5, 10),
            size: (40, 30),
            cell_px: (10, 20),
            part: [0, 0, 2, 1],
        };
        let with = |pictures: Vec<Picture>| Screen {
            pictures,
            ..screen(&[(1, "a")])
        };
        let new = |frame: &ffi::Frame| -> Vec<u64> {
            frame.images.iter().map(|image| image.serial).collect()
        };
        let mut view = View::default();
        let frame = view.frame(&with(vec![picture(8, -1), picture(8, 2), picture(9, 0)]));
        assert_eq!(
            frame.pictures[0],
            ffi::PictureData {
                left: 3.5,
                top: -0.5,
                width: 4.0,
                height: 1.5,
                image: 8,
                layer: ffi::Layer::UnderText,
                part_left: 0,
                part_top: 0,
                part_width: 2,
                part_height: 1,
            }
        );
        assert_eq!((frame.pictures.len(), new(&frame)), (3, vec![8, 9]));
        assert_eq!(frame.images[0].pixels, [7; 8]);
        // It moved, and another one came.
        let frame = view.frame(&with(vec![picture(8, -2), picture(10, 0)]));
        assert_eq!((frame.pictures[0].top, new(&frame)), (-1.5, vec![10]));
        // The window has let go of what it did not show.
        let frame = view.frame(&with(vec![picture(9, 0), picture(10, 0)]));
        assert_eq!(new(&frame), [9]);
        view.forget();
        assert_eq!(new(&view.again()), [9, 10]);
    }

    #[test]
    fn a_row_is_sent_once_even_when_it_moves() {
        let mut view = View::default();
        let first = view.frame(&screen(&[(1, "one"), (2, "two")])).rows;
        let second = view.frame(&screen(&[(2, "two"), (3, "three")])).rows;
        assert!(first.iter().all(|row| row.fresh));
        assert_eq!(second[0].serial, first[1].serial);
        assert!(!second[0].fresh && second[0].stretches.is_empty());
        assert!(second[1].fresh);
        // A row that left the screen is drawn again when it comes back.
        assert!(view.frame(&screen(&[(1, "one")])).rows[0].fresh);
    }

    fn cursor_at(row: u16, cell: u16, visible: bool) -> Option<Cursor> {
        Some(Cursor {
            row,
            cell,
            visible,
            block: false,
        })
    }

    #[test]
    fn a_painted_cursor_becomes_a_real_one() {
        let paint = |screen: &mut Screen, row: usize, cell: usize| {
            let line = Arc::make_mut(&mut screen.lines[row]);
            line.looks.push(Look {
                inverse: true,
                ..Look::default()
            });
            line.cells[cell].look = 1;
        };
        let mut now = screen(&[(1, "مرحبا    "), (2, "         ")]);
        now.cursor = cursor_at(1, 0, false);
        paint(&mut now, 0, 5);
        let frame = View::default().frame(&now);
        assert_eq!(
            (frame.cursor_row, frame.cursor_cell, frame.cursor_visible),
            (0, 5, true)
        );
        let look = usize::from(frame.rows[0].look_of[5]);
        assert!(!frame.rows[0].looks[look].inverse);

        // Two of them are no cursor, and neither is a painted area.
        paint(&mut now, 1, 3);
        assert!(!View::default().frame(&now).cursor_visible);
        let mut area = screen(&[(1, "مرحبا    ")]);
        area.cursor = cursor_at(0, 0, false);
        paint(&mut area, 0, 5);
        paint(&mut area, 0, 6);
        assert!(!View::default().frame(&area).cursor_visible);
        // A program that shows its cursor needs no help.
        let mut shown = screen(&[(1, "مرحبا    ")]);
        shown.cursor = cursor_at(0, 1, true);
        paint(&mut shown, 0, 5);
        assert_eq!(View::default().frame(&shown).cursor_cell, 1);
    }

    #[test]
    fn a_painted_cursor_that_stays_behind_is_drawn_again() {
        let mut view = View::default();
        let mut now = screen(&[(1, "مرحبا    ")]);
        now.cursor = cursor_at(0, 0, false);
        let line = Arc::make_mut(&mut now.lines[0]);
        line.looks.push(Look {
            inverse: true,
            ..Look::default()
        });
        line.cells[5].look = 1;
        assert!(view.frame(&now).rows[0].fresh);
        assert!(!view.frame(&now).rows[0].fresh);
        now.cursor = cursor_at(0, 0, true);
        assert!(view.frame(&now).rows[0].fresh);
    }

    #[test]
    fn arrows_are_swapped_where_the_text_runs_from_the_right() {
        let row = |text| {
            let options = Options {
                flips: &Flips::new(),
                listing: &[],
                cut: None,
                cursor: None,
            };
            lay_out(&screen(&[(1, text)]), &options).remove(0)
        };
        let right = row("مرحبا يا صديقي");
        let left = row("echo مرحبا");
        assert_eq!((right.side, left.side), (Side::Right, Side::Left));
        assert!(arrows_swapped(&right, Role::Input, false, true));
        assert!(arrows_swapped(&right, Role::Output, true, true));
        // An Arabic word in a command, another program, and the setting.
        assert!(!arrows_swapped(&left, Role::Input, false, true));
        assert!(!arrows_swapped(&right, Role::Output, false, true));
        assert!(!arrows_swapped(&right, Role::Input, true, false));
    }

    #[test]
    fn a_frame_says_whether_arrows_are_swapped() {
        let mut now = screen(&[(1, "مرحبا    ")]);
        now.cursor = cursor_at(0, 5, true);
        assert!(!View::default().frame(&now).arrows_swapped);
        now.status = Some(Report {
            id: String::new(),
            state: State::Idle,
            kind: None,
            app: "claude-code".to_owned(),
            title: String::new(),
            message: String::new(),
        });
        assert!(View::default().frame(&now).arrows_swapped);
        now.status = None;
        let swaps = |assistant| {
            let mut view = View {
                assistant: Some(assistant),
                ..View::default()
            };
            view.frame(&now).arrows_swapped
        };
        assert!(swaps(Assistant::Codex) && swaps(Assistant::Antigravity));
        assert!(!swaps(Assistant::Gemini));
        // Typed at a shell. The cursor stands on a blank nobody wrote yet.
        for cell in &mut Arc::make_mut(&mut now.lines[0]).cells[..5] {
            cell.role = Role::Input;
        }
        assert!(View::default().frame(&now).arrows_swapped);
    }

    #[test]
    fn left_and_right_change_places_in_an_arabic_paragraph() {
        let press = |position, text: &str| ffi::KeyPress {
            position,
            text: text.to_owned(),
            ..ffi::KeyPress::default()
        };
        let mut view = View::default();
        assert_eq!(view.aim(&press(105, "")), 105);
        let mut now = screen(&[(1, "مرحبا    ")]);
        now.cursor = cursor_at(0, 5, true);
        for cell in &mut Arc::make_mut(&mut now.lines[0]).cells[..5] {
            cell.role = Role::Input;
        }
        let _shown = view.frame(&now);
        let aimed = [105, 106, 103, 75, 77].map(|position| view.aim(&press(position, "")));
        assert_eq!(aimed, [106, 105, 103, 77, 75]);
        // On the number block they may be digits.
        assert_eq!(view.aim(&press(75, "4")), 75);
    }

    #[test]
    fn a_paragraph_flips_and_flips_back() {
        let mut view = View::default();
        assert!(view.again().rows.is_empty());
        let mut now = screen(&[(1, "ls     "), (2, "word word"), (3, "word     ")]);
        Arc::make_mut(&mut now.lines[1]).wraps = true;
        let sides = |frame: &ffi::Frame| frame.rows.iter().map(|row| row.right).collect::<Vec<_>>();
        assert_eq!(sides(&view.frame(&now)), [false; 3]);
        // Its second row is as good as its first.
        view.flip(2);
        let flipped = view.again();
        assert!(flipped.fresh);
        assert_eq!(sides(&flipped), [false, true, true]);
        assert_eq!(
            flipped.rows.iter().map(|row| row.fresh).collect::<Vec<_>>(),
            [false, true, true]
        );
        // The flip stays when the first row has scrolled away.
        let rest = Screen {
            lines: now.lines[2..].to_vec(),
            ids: now.ids[2..].to_vec(),
            ..now.clone()
        };
        view.forget();
        assert_eq!(sides(&view.frame(&rest)), [true]);
        view.flip(0);
        assert_eq!(sides(&view.again()), [false]);
        view.flip(9);
    }

    /// Rows are sent only once, so the sides are read from what the view knows.
    fn sides_of_screen(view: &mut View, screen: &Screen) -> Vec<bool> {
        view.frame(screen);
        let sent = screen.ids.iter().filter_map(|id| view.sent.get(id));
        sent.map(|sent| sent.row.side == Side::Right).collect()
    }

    #[test]
    fn a_flip_goes_with_the_text() {
        let sides = |view: &mut View, first: &str, last: &str| {
            sides_of_screen(view, &screen(&[(1, first), (2, "         "), (3, last)]))
        };
        let mut view = View::default();
        sides(&mut view, "one two  ", "         ");
        view.flip(0);
        // A program writes its rows anew, two rows further down.
        assert_eq!(
            sides(&mut view, "ab       ", "one two  "),
            [false, false, true]
        );
        // More of the text arrives, and some of it goes.
        assert_eq!(
            sides(&mut view, "ab       ", "one two t"),
            [false, false, true]
        );
        assert_eq!(
            sides(&mut view, "ab       ", "one      "),
            [false, false, true]
        );
        // It is gone, and so is its flip.
        assert_eq!(sides(&mut view, "ab       ", "         "), [false; 3]);
        assert_eq!(sides(&mut view, "ab       ", "seven    "), [false; 3]);
    }

    #[test]
    fn a_flipped_paragraph_moves_with_all_its_rows() {
        let paragraph_from = |id: u64, above: &str| {
            let mut now = screen(&[(id - 1, above), (id, "one two  "), (id + 1, "three    ")]);
            Arc::make_mut(&mut now.lines[1]).wraps = true;
            now
        };
        let mut view = View::default();
        sides_of_screen(&mut view, &paragraph_from(2, "         "));
        view.flip(1);
        // The program writes it one row further down.
        let mut moved = paragraph_from(3, "         ");
        assert_eq!(sides_of_screen(&mut view, &moved), [false, true, true]);
        // Its second row still knows when the first one is wiped.
        moved.lines[1] = line("         ");
        assert_eq!(sides_of_screen(&mut view, &moved), [false, false, true]);
    }

    #[test]
    fn a_paragraph_keeps_its_side_when_its_beginning_scrolls_away() {
        let mut all = screen(&[
            (1, "السلام عليكم ورحمة الله وبركاته يا أصدقاء "),
            (2, "in the README file and run npm install ثم "),
            (3, "one two                                  "),
        ]);
        Arc::make_mut(&mut all.lines[0]).wraps = true;
        let from = |row: usize| Screen {
            lines: all.lines[row..].to_vec(),
            ids: all.ids[row..].to_vec(),
            ..all.clone()
        };
        let mut view = View::default();
        assert_eq!(sides_of_screen(&mut view, &all), [true, true, false]);
        assert_eq!(sides_of_screen(&mut view, &from(1)), [true, false]);
        assert_eq!(sides_of_screen(&mut view, &from(1)), [true, false]);
        // Gone, and back again from below.
        assert_eq!(sides_of_screen(&mut view, &from(2)), [false]);
        assert_eq!(sides_of_screen(&mut view, &from(1)), [true, false]);
        // Another text in its place is judged by itself.
        let mut other = from(1);
        other.lines[0] = line("five six seven");
        assert_eq!(sides_of_screen(&mut view, &other), [false, false]);
    }

    /// A line that goes on in the next row and is cut inside a word there.
    fn cut_word() -> Screen {
        let mut now = screen(&[
            (1, "● مرحبا يا عالم مرحبا يا عالم مو"),
            (2, "ضعهما هنا"),
            (3, "one two"),
        ]);
        Arc::make_mut(&mut now.lines[0]).wraps = true;
        now
    }

    #[test]
    fn a_word_taken_from_the_next_row_brings_its_looks() {
        let mut view = View::default();
        let mut now = cut_word();
        let cells = now.lines[0].cells.len();
        let rows = view.frame(&now).rows;
        assert_eq!((rows[0].taken, rows[1].given), (5, 5));
        assert_eq!(rows[0].look_of.len(), cells + 5);
        assert_eq!(rows[0].look_of[cells..], [1; 5]);
        assert_eq!(rows[0].looks.len(), 2);
        assert!(!view.frame(&now).rows[0].fresh);
        // Another colour there is one more reason to send this row again.
        Arc::make_mut(&mut now.lines[1]).looks[0].bold = false;
        let rows = view.frame(&now).rows;
        assert!(rows[0].fresh && !rows[0].looks[1].bold);
        assert!(!rows[2].fresh);
        // Where the cursor stands every letter stays in its row.
        now.cursor = cursor_at(1, 3, true);
        let rows = view.frame(&now).rows;
        assert_eq!((rows[0].taken, rows[1].given), (0, 0));
        now.cursor = cursor_at(1, 3, false);
        assert_eq!(view.frame(&now).rows[0].taken, 5);
    }

    #[test]
    fn a_word_that_goes_to_the_next_row_brings_its_looks() {
        let mut now = screen(&[(1, "$ echo مرحبا يا مو"), (2, "ضعهما هنا"), (3, "one two")]);
        Arc::make_mut(&mut now.lines[0]).wraps = true;
        for line in &mut now.lines[..2] {
            for cell in &mut Arc::make_mut(line).cells {
                cell.role = Role::Input;
            }
        }
        let mut view = View::default();
        let rows = view.frame(&now).rows;
        assert_eq!((rows[0].lent, rows[1].led), (2, 2));
        assert_eq!(rows[1].look_of.len(), now.lines[1].cells.len() + 2);
        assert_eq!(rows[1].look_of[..3], [1, 1, 0]);
        assert!(!view.frame(&now).rows[1].fresh);
        // Another colour there is one more reason to send this row again.
        Arc::make_mut(&mut now.lines[0]).looks[0].bold = false;
        let rows = view.frame(&now).rows;
        assert!(rows[1].fresh && !rows[1].looks[1].bold);
        assert!(!rows[2].fresh);
        // It stays while more is typed, as in any text.
        now.cursor = cursor_at(1, 9, true);
        assert!(!view.frame(&now).rows[1].fresh);
    }

    #[test]
    fn a_line_that_goes_on_keeps_its_place_when_its_beginning_scrolls_away() {
        let all = cut_word();
        let rest = Screen {
            lines: all.lines[1..].to_vec(),
            ids: all.ids[1..].to_vec(),
            ..all.clone()
        };
        let mut view = View::default();
        assert_eq!(view.frame(&all).rows[1].stretches[0].inset, 2);
        for _ in 0..2 {
            view.sent.clear();
            let rows = view.frame(&rest).rows;
            assert_eq!((rows[0].stretches[0].inset, rows[0].given), (2, 0));
            assert_eq!(rows[0].stretches[0].text, "ضعهما هنا");
        }
    }

    #[test]
    fn a_fault_while_laying_out_shows_the_rows_as_they_came() {
        let mut view = View::default();
        let now = screen(&[(1, "مرحبا يا ")]);
        let frame = view.guarded(&now, |view, screen| {
            assert!(screen.as_received, "a fault for this test");
            view.draw(screen)
        });
        assert!(frame.fresh);
        assert_eq!(frame.rows[0].stretches[0].kind, ffi::Kind::Grid);
        // When even that fails, the window keeps what it has.
        let frame = view.guarded(&now, |_, _| panic!("a fault for this test"));
        assert!(!frame.fresh);
        assert!(view.frame(&now).rows[0].right);
    }

    #[test]
    fn everything_is_sent_again_on_request() {
        let mut view = View::default();
        let now = screen(&[(1, "one"), (2, "two")]);
        assert!(view.frame(&now).rows.iter().all(|row| row.fresh));
        assert!(view.frame(&now).rows.iter().all(|row| !row.fresh));
        view.forget();
        assert!(view.again().rows.iter().all(|row| row.fresh));
    }

    #[test]
    fn a_changed_row_is_sent_again() {
        let mut view = View::default();
        let first = view.frame(&screen(&[(1, "one")])).rows;
        let second = view.frame(&screen(&[(1, "One")])).rows;
        assert!(second[0].fresh);
        assert_ne!(second[0].serial, first[0].serial);
    }

    #[test]
    fn the_window_learns_who_waits() {
        let waiting = |app: &str, state, claude: bool| {
            let status = Report {
                id: String::new(),
                state,
                kind: None,
                app: app.to_owned(),
                title: String::new(),
                message: String::new(),
            };
            let screen = Screen {
                title: "title".to_owned(),
                status: Some(status),
                ..Screen::default()
            };
            let mut view = View {
                assistant: claude.then_some(Assistant::Claude),
                ..View::default()
            };
            let frame = view.frame(&screen);
            assert_eq!(frame.title, "title");
            frame.waiting
        };
        assert_eq!(waiting("claude-code", State::Blocked, false), "Claude");
        assert_eq!(waiting("", State::Blocked, true), "Claude");
        assert_eq!(waiting("deploy", State::Blocked, false), "deploy");
        assert_eq!(waiting("", State::Blocked, false), "title");
        assert_eq!(waiting("claude-code", State::Working, true), "");
    }
}
