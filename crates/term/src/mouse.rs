//! What the mouse does: it belongs to the program that asks for it, and
//! selects text otherwise.

use ghostty_vt::key::Mods;
use ghostty_vt::mouse::{Action, Button, Encoder, EncoderSize, Event, Position};
use ghostty_vt::screen::{GridRef, TrackedGridRef};
use ghostty_vt::selection::{FormatOptions, SelectLineOptions, SelectWordOptions, Selection};
use ghostty_vt::terminal::{Mode, Point, PointCoordinate, PointSpace, ScrollViewport};
use ghostty_vt::{Error, Terminal};

use crate::keys::{KeyPress, encode};

/// A cell of the visible screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct At {
    /// Row, from the top.
    pub row: u16,
    /// Column, as the program counts them.
    pub cell: u16,
}

/// What happened to the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseKind {
    /// A button went down.
    #[default]
    Press,
    /// A button went up.
    Release,
    /// It moved.
    Move,
}

/// One of the three buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    /// The main one.
    Left,
    /// The wheel.
    Middle,
    /// The other one.
    Right,
}

/// Something the mouse did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseEvent {
    /// What happened.
    pub kind: MouseKind,
    /// The button that changed, or that is held while moving.
    pub button: Option<MouseButton>,
    /// The cell whose letter is drawn under the pointer.
    pub at: At,
    /// The pointer is in the half of that letter that is read last.
    pub after: bool,
    /// Rows to scroll because the pointer is dragged past the edge. Up is negative.
    pub beyond: i32,
    /// How often the button was pressed in a row at this place.
    pub clicks: u8,
    /// Shift is held.
    pub shift: bool,
    /// Ctrl is held.
    pub ctrl: bool,
    /// Alt is held.
    pub alt: bool,
}

/// What ends a word. The usual list, with the Arabic signs added.
const WORD_ENDS: &[char] = &[
    '\0', ' ', '\t', '\u{A0}', '\'', '"', '`', '|', '│', ':', ';', ',', '(', ')', '[', ']', '{',
    '}', '<', '>', '$', '،', '؛', '؟', '«', '»', '“', '”',
];

/// Lines that one notch of a wheel stands for.
const NOTCH: i32 = 3;

/// Who a held button belongs to. A drag stays with whom it began.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Program,
    Selection,
}

/// What a selection grows by.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Cell,
    Word,
    Line,
    /// A rectangle between two corners, as for a column of a table.
    Block,
}

/// Remembers what a held button is doing.
pub struct Mouse {
    encoder: Encoder,
    owner: Option<Owner>,
    /// Where the selection began. It moves with its text.
    anchor: Option<(TrackedGridRef, Unit)>,
    /// Lines the wheel turned that make no whole notch yet.
    rest: i32,
}

impl Mouse {
    /// # Errors
    ///
    /// When the engine has no memory left.
    pub fn new() -> Result<Self, Error> {
        let mut encoder = Encoder::new()?;
        encoder.set_track_last_cell(true);
        Ok(Self {
            encoder,
            owner: None,
            anchor: None,
            rest: 0,
        })
    }

    /// Whether the held button does something here and not in the program.
    pub fn is_ours(&self) -> bool {
        self.owner == Some(Owner::Selection)
    }

    /// Selects, or gives the bytes for the program.
    ///
    /// # Errors
    ///
    /// When the engine has no memory left.
    pub fn handle(
        &mut self,
        event: &MouseEvent,
        terminal: &mut Terminal,
        cell_px: (u32, u32),
    ) -> Result<Vec<u8>, Error> {
        let wanted = if terminal.is_mouse_tracking()? && !event.shift {
            Owner::Program
        } else {
            Owner::Selection
        };
        let owner = match event.kind {
            MouseKind::Press => *self.owner.insert(wanted),
            MouseKind::Move => self.owner.unwrap_or(wanted),
            MouseKind::Release => self.owner.take().unwrap_or(wanted),
        };
        if owner == Owner::Program {
            let action = match event.kind {
                MouseKind::Press => Action::Press,
                MouseKind::Release => Action::Release,
                MouseKind::Move => Action::Motion,
            };
            let button = event.button.map(|button| match button {
                MouseButton::Left => Button::Left,
                MouseButton::Middle => Button::Middle,
                MouseButton::Right => Button::Right,
            });
            return self.report(action, button, event, terminal, cell_px);
        }
        if event.button == Some(MouseButton::Left) {
            self.select(event, terminal)?;
        }
        Ok(Vec::new())
    }

    fn select(&mut self, event: &MouseEvent, terminal: &mut Terminal) -> Result<(), Error> {
        match event.kind {
            MouseKind::Press => {
                let unit = match event.clicks {
                    0 | 1 if event.alt => Unit::Block,
                    0 | 1 => Unit::Cell,
                    2 => Unit::Word,
                    _ => Unit::Line,
                };
                let anchor = terminal.track_grid_ref(point(event.at, terminal)?)?;
                terminal.set_selection(None)?;
                if !matches!(unit, Unit::Cell | Unit::Block) {
                    select_between(&anchor, unit, event.at, terminal)?;
                }
                self.anchor = Some((anchor, unit));
            }
            MouseKind::Move => {
                if event.beyond != 0 {
                    terminal.scroll_viewport(ScrollViewport::Delta(event.beyond as isize));
                }
                if let Some((anchor, unit)) = &self.anchor {
                    select_between(anchor, *unit, event.at, terminal)?;
                }
            }
            MouseKind::Release => self.anchor = None,
        }
        Ok(())
    }

    /// Scrolls by some lines (up is negative), or gives the bytes for the program.
    ///
    /// # Errors
    ///
    /// When the engine has no memory left.
    pub fn wheel(
        &mut self,
        lines: i32,
        event: &MouseEvent,
        terminal: &mut Terminal,
        cell_px: (u32, u32),
    ) -> Result<Vec<u8>, Error> {
        if event.shift {
            terminal.scroll_viewport(ScrollViewport::Delta(lines as isize));
            return Ok(Vec::new());
        }
        let mut bytes = Vec::new();
        if terminal.is_mouse_tracking()? {
            if self.rest.signum() != lines.signum() {
                self.rest = 0;
            }
            self.rest += lines;
            let button = if lines < 0 {
                Button::Four
            } else {
                Button::Five
            };
            while self.rest.abs() >= NOTCH {
                self.rest -= NOTCH * self.rest.signum();
                bytes.extend(self.report(Action::Press, Some(button), event, terminal, cell_px)?);
            }
        } else if is_full_screen(terminal)? && terminal.mode(Mode::ALT_SCROLL)? {
            // Such a program has nothing to scroll back to, but understands arrows.
            let arrow = KeyPress {
                position: if lines < 0 { 103 } else { 108 },
                ..KeyPress::default()
            };
            bytes = encode(&arrow, terminal)?.repeat(lines.unsigned_abs() as usize);
        } else {
            terminal.scroll_viewport(ScrollViewport::Delta(lines as isize));
        }
        Ok(bytes)
    }

    fn report(
        &mut self,
        action: Action,
        button: Option<Button>,
        event: &MouseEvent,
        terminal: &Terminal,
        cell_px: (u32, u32),
    ) -> Result<Vec<u8>, Error> {
        let (width, height) = (cell_px.0.max(1), cell_px.1.max(1));
        let mut mods = Mods::empty();
        mods.set(Mods::SHIFT, event.shift);
        mods.set(Mods::CTRL, event.ctrl);
        mods.set(Mods::ALT, event.alt);
        let middle = |index: u16, size: u32| (f32::from(index) + 0.5) * size as f32;
        let mut report = Event::new()?;
        report
            .set_action(action)
            .set_button(button)
            .set_mods(mods)
            .set_position(Position {
                x: middle(event.at.cell, width),
                y: middle(event.at.row, height),
            });
        self.encoder
            .set_options_from_terminal(terminal)
            .set_size(EncoderSize {
                screen_width: width * u32::from(terminal.cols()?),
                screen_height: height * u32::from(terminal.rows()?),
                cell_width: width,
                cell_height: height,
                padding_top: 0,
                padding_bottom: 0,
                padding_right: 0,
                padding_left: 0,
            })
            .set_any_button_pressed(event.button.is_some());
        let mut bytes = Vec::with_capacity(16);
        self.encoder.encode_to_vec(&report, &mut bytes)?;
        Ok(bytes)
    }
}

/// Whether a program fills the screen, as editors and pagers do.
///
/// # Errors
///
/// When the engine can't be read.
pub fn is_full_screen(terminal: &Terminal) -> Result<bool, Error> {
    Ok(terminal.mode(Mode::ALT_SCREEN_SAVE)? || terminal.mode(Mode::ALT_SCREEN)?)
}

pub(crate) fn point(at: At, terminal: &Terminal) -> Result<Point, Error> {
    Ok(Point::Viewport(PointCoordinate {
        x: at.cell.min(terminal.cols()?.saturating_sub(1)),
        y: u32::from(at.row.min(terminal.rows()?.saturating_sub(1))),
    }))
}

fn select_between(
    anchor: &TrackedGridRef,
    unit: Unit,
    at: At,
    terminal: &Terminal,
) -> Result<(), Error> {
    let Some(anchor) = anchor.snapshot(terminal)? else {
        return Ok(());
    };
    let here = terminal.grid_ref(point(at, terminal)?)?;
    let place = |cell: &GridRef<'_>| {
        let place = terminal.point_from_grid_ref(cell, PointSpace::Screen)?;
        Ok::<_, Error>(place.map(|place| (place.y, place.x)))
    };
    let (from, to) = (place(&anchor)?, place(&here)?);
    // A click that has not moved selects nothing yet.
    let by_cells = matches!(unit, Unit::Cell | Unit::Block);
    if by_cells && from == to && terminal.selection()?.is_none() {
        return Ok(());
    }
    let (first, last) = if from <= to {
        (anchor, here)
    } else {
        (here, anchor)
    };
    let start = whole(first.clone(), unit, terminal)?.map_or(first, |part| part.start());
    let end = whole(last.clone(), unit, terminal)?.map_or(last, |part| part.end());
    terminal.set_selection(Some(&Selection::new(start, end, unit == Unit::Block)))?;
    Ok(())
}

/// The word or line a cell is in.
fn whole<'t>(
    cell: GridRef<'t>,
    unit: Unit,
    terminal: &'t Terminal,
) -> Result<Option<Selection<'t>>, Error> {
    match unit {
        Unit::Cell | Unit::Block => Ok(None),
        Unit::Word => {
            terminal.select_word(SelectWordOptions::new(cell).with_boundary_codepoints(WORD_ENDS))
        }
        Unit::Line => terminal.select_line(SelectLineOptions::new(cell)),
    }
}

/// The selected text, with wrapped lines joined and without the blanks that
/// only fill a line. `None` when nothing is selected.
///
/// # Errors
///
/// When the engine has no memory left.
pub fn selected_text(terminal: &Terminal) -> Result<Option<String>, Error> {
    let options = FormatOptions::new().with_unwrap(true).with_trim(true);
    let text = terminal.format_selection_alloc(options)?;
    Ok(text.map(|text| String::from_utf8_lossy(&text).into_owned()))
}

#[cfg(test)]
mod tests {
    use ghostty_vt::TerminalOptions;

    use super::*;

    const CELL: (u32, u32) = (9, 20);

    struct Desk {
        mouse: Mouse,
        terminal: Terminal,
    }

    impl Desk {
        fn new(cols: u16, output: &str) -> Self {
            let mut terminal = Terminal::new(TerminalOptions {
                cols,
                rows: 4,
                ..Default::default()
            })
            .expect("an engine");
            terminal.vt_write(output.as_bytes());
            Self {
                mouse: Mouse::new().expect("a mouse"),
                terminal,
            }
        }

        fn act(&mut self, event: MouseEvent) -> String {
            let bytes = self
                .mouse
                .handle(&event, &mut self.terminal, CELL)
                .expect("handled");
            String::from_utf8(bytes).expect("text")
        }

        fn drag(&mut self, clicks: u8, from: (u16, u16), to: (u16, u16)) -> Option<String> {
            let left = MouseEvent {
                button: Some(MouseButton::Left),
                clicks,
                at: at(from),
                ..MouseEvent::default()
            };
            self.act(left);
            self.act(MouseEvent {
                kind: MouseKind::Move,
                at: at(to),
                ..left
            });
            self.act(MouseEvent {
                kind: MouseKind::Release,
                at: at(to),
                ..left
            });
            selected_text(&self.terminal).expect("readable")
        }

        fn roll(&mut self, lines: i32, shift: bool) -> String {
            let event = MouseEvent {
                shift,
                ..MouseEvent::default()
            };
            let bytes = self
                .mouse
                .wheel(lines, &event, &mut self.terminal, CELL)
                .expect("rolled");
            String::from_utf8(bytes).expect("text")
        }

        /// Lines between what is shown and the end.
        fn above_the_end(&self) -> u64 {
            let bar = self.terminal.scrollbar().expect("a position");
            bar.total - bar.offset - bar.len
        }
    }

    fn at((row, cell): (u16, u16)) -> At {
        At { row, cell }
    }

    #[test]
    fn a_drag_selects_in_either_direction() {
        let mut desk = Desk::new(20, "one two three");
        assert_eq!(desk.drag(1, (0, 0), (0, 6)).as_deref(), Some("one two"));
        assert_eq!(desk.drag(1, (0, 6), (0, 0)).as_deref(), Some("one two"));
        // A click alone takes the selection away.
        assert_eq!(desk.drag(1, (0, 3), (0, 3)), None);
    }

    #[test]
    fn only_wrapped_lines_are_joined() {
        let mut desk = Desk::new(10, "abcdefghijklmno\r\nnext");
        assert_eq!(
            desk.drag(1, (0, 0), (2, 9)).as_deref(),
            Some("abcdefghijklmno\nnext")
        );
    }

    #[test]
    fn two_clicks_take_a_word_and_three_a_line() {
        let mut desk = Desk::new(30, "قال: «مرحبا، نعم» one/two.rs");
        assert_eq!(desk.drag(2, (0, 7), (0, 7)).as_deref(), Some("مرحبا"));
        assert_eq!(desk.drag(2, (0, 7), (0, 14)).as_deref(), Some("مرحبا، نعم"));
        assert_eq!(desk.drag(2, (0, 14), (0, 7)).as_deref(), Some("مرحبا، نعم"));
        assert_eq!(
            desk.drag(2, (0, 20), (0, 20)).as_deref(),
            Some("one/two.rs")
        );
        assert_eq!(
            desk.drag(3, (0, 7), (0, 7)).as_deref(),
            Some("قال: «مرحبا، نعم» one/two.rs")
        );
    }

    #[test]
    fn with_alt_a_drag_selects_a_rectangle() {
        let table = "ab  one  x\r\ncd  two  y\r\nef  six  z";
        for (from, to) in [((0, 4), (2, 6)), ((2, 6), (0, 4)), ((0, 6), (2, 4))] {
            let mut desk = Desk::new(20, table);
            let left = MouseEvent {
                button: Some(MouseButton::Left),
                clicks: 1,
                at: at(from),
                alt: true,
                ..MouseEvent::default()
            };
            desk.act(left);
            // It stays a rectangle when the key is let go first.
            for kind in [MouseKind::Move, MouseKind::Release] {
                desk.act(MouseEvent {
                    kind,
                    at: at(to),
                    alt: false,
                    ..left
                });
            }
            let text = selected_text(&desk.terminal).expect("readable");
            assert_eq!(text.as_deref(), Some("one\ntwo\nsix"), "{from:?}");
        }
    }

    #[test]
    fn a_selection_stays_on_its_text_when_lines_scroll() {
        let mut desk = Desk::new(20, "one\r\ntwo\r\nthree");
        assert_eq!(desk.drag(1, (1, 0), (1, 2)).as_deref(), Some("two"));
        desk.terminal.vt_write(b"\r\n4\r\n5\r\n6\r\n7");
        let text = selected_text(&desk.terminal).expect("readable");
        assert_eq!(text.as_deref(), Some("two"));
    }

    #[test]
    fn a_drag_past_the_edge_scrolls() {
        let mut desk = Desk::new(20, "1\r\n2\r\n3\r\n4\r\n5\r\n6");
        let left = MouseEvent {
            button: Some(MouseButton::Left),
            clicks: 1,
            at: at((3, 0)),
            ..MouseEvent::default()
        };
        desk.act(left);
        for _ in 0..2 {
            desk.act(MouseEvent {
                kind: MouseKind::Move,
                at: at((0, 0)),
                beyond: -1,
                ..left
            });
        }
        let text = selected_text(&desk.terminal).expect("readable");
        assert_eq!(text.as_deref(), Some("1\n2\n3\n4\n5\n6"));
    }

    #[test]
    fn a_program_that_asks_gets_the_mouse() {
        let mut desk = Desk::new(20, "\x1b[?1002h\x1b[?1006hone two");
        let press = MouseEvent {
            button: Some(MouseButton::Left),
            clicks: 1,
            at: at((1, 4)),
            ..MouseEvent::default()
        };
        assert_eq!(desk.act(press), "\x1b[<0;5;2M");
        // A drag stays with whom it began, even when Shift comes in later.
        let on = MouseEvent {
            kind: MouseKind::Move,
            at: at((1, 6)),
            shift: true,
            ..press
        };
        assert_eq!(desk.act(on), "\x1b[<36;7;2M");
        let up = MouseEvent {
            kind: MouseKind::Release,
            at: at((1, 6)),
            ..press
        };
        assert_eq!(desk.act(up), "\x1b[<0;7;2m");
        assert_eq!(selected_text(&desk.terminal).expect("readable"), None);
    }

    #[test]
    fn shift_selects_beside_a_program_with_the_mouse() {
        let mut desk = Desk::new(20, "\x1b[?1002h\x1b[?1006hone two");
        let press = MouseEvent {
            button: Some(MouseButton::Left),
            clicks: 1,
            shift: true,
            ..MouseEvent::default()
        };
        assert_eq!(desk.act(press), "");
        let on = MouseEvent {
            kind: MouseKind::Move,
            at: at((0, 2)),
            ..press
        };
        assert_eq!(desk.act(on), "");
        let text = selected_text(&desk.terminal).expect("readable");
        assert_eq!(text.as_deref(), Some("one"));
    }

    #[test]
    fn the_wheel_scrolls_or_goes_to_the_program() {
        let mut desk = Desk::new(20, "1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n8");
        assert_eq!(desk.roll(-3, false), "");
        assert_eq!(desk.above_the_end(), 3);
        desk.roll(1, false);
        assert_eq!(desk.above_the_end(), 2);

        desk.terminal.vt_write(b"\x1b[?1000h\x1b[?1006h");
        assert_eq!(desk.roll(-3, false), "\x1b[<64;1;1M");
        // A touchpad brings single lines, a program counts in notches.
        assert_eq!(desk.roll(1, false), "");
        assert_eq!(desk.roll(2, false), "\x1b[<65;1;1M");
        assert_eq!(desk.roll(-1, true), "");
        assert_eq!(desk.above_the_end(), 3);
    }

    #[test]
    fn the_wheel_moves_inside_a_pager() {
        // Such as `less`, which fills the screen but never asks for the mouse.
        let mut desk = Desk::new(20, "\x1b[?1049h");
        assert_eq!(desk.roll(-2, false), "\x1b[A\x1b[A");
        desk.terminal.vt_write(b"\x1b[?1h");
        assert_eq!(desk.roll(1, false), "\x1bOB");
    }
}
