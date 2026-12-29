//! Reads the engine's screen into plain lines.

use std::sync::Arc;

use ghostty_vt::render::{CellIterator, CursorVisualStyle, RowIterator, Snapshot};
use ghostty_vt::screen::{CellSemanticContent, CellWide};
use ghostty_vt::style::{Palette, RgbColor, StyleColor, Underline};
use ghostty_vt::terminal::CursorStyle;
use ghostty_vt::{Error, RenderState, Terminal};
use grid::{Bar, Cell, Cursor, Line, Look, Role, Screen};

use crate::mouse::is_full_screen;
use crate::pictures::{PLACEHOLDER, PictureReader};

/// Reads screens from one engine, keeping what did not change.
pub struct ScreenReader {
    state: RenderState,
    rows: RowIterator,
    cells: CellIterator,
    pictures: PictureReader,
}

impl ScreenReader {
    /// Prepares an engine that has shown nothing yet, and reads it from now on.
    ///
    /// # Errors
    ///
    /// When the engine has no memory left.
    pub fn new(terminal: &mut Terminal) -> Result<Self, Error> {
        // A block is then one that a program asked for.
        terminal.set_default_cursor_style(Some(CursorStyle::Bar))?;
        terminal.vt_write(b"\x1b[0 q");
        Ok(Self {
            state: RenderState::new()?,
            rows: RowIterator::new()?,
            cells: CellIterator::new()?,
            pictures: PictureReader::new(terminal)?,
        })
    }

    /// The visible part of the screen. `last` is the screen this reader gave
    /// before; its unchanged lines are used again.
    ///
    /// # Errors
    ///
    /// When the engine can't be read.
    pub fn read(&mut self, terminal: &Terminal, last: &Screen) -> Result<Screen, Error> {
        let full_screen = is_full_screen(terminal)?;
        let palette = terminal.color_palette()?;
        let snapshot = self.state.update(terminal)?;
        let cols = snapshot.cols()?;
        let height = usize::from(snapshot.rows()?);
        let bar = terminal.scrollbar()?;
        let rows = |rows: u64| u32::try_from(rows).unwrap_or(u32::MAX);
        let mut screen = Screen {
            bar: Bar {
                total: rows(bar.total),
                above: rows(bar.offset),
            },
            lines: Vec::with_capacity(height),
            ids: Vec::with_capacity(height),
            selected: Vec::with_capacity(height),
            cursor: cursor(&snapshot, full_screen)?,
            pictures: self.pictures.read(terminal, &snapshot, &last.pictures),
            cols,
            ..Screen::default()
        };
        let mut rows = self.rows.update(&snapshot)?;
        while let Some(row) = rows.next() {
            let id = row.id()?.0;
            let index = screen.lines.len();
            // Most rows stay in place; after scrolling they are found by name.
            let before = if last.ids.get(index) == Some(&id) {
                Some(index)
            } else {
                last.ids.iter().position(|known| *known == id)
            }
            .and_then(|index| last.lines.get(index))
            .filter(|line| line.cells.len() == usize::from(cols));
            let line = match before {
                Some(line) if !row.dirty()? => Arc::clone(line),
                _ => {
                    let mut cells = self.cells.update(row)?;
                    let mut line = Line {
                        wraps: row.raw_row()?.is_wrapped()?,
                        cells: Vec::with_capacity(usize::from(cols)),
                        ..Line::default()
                    };
                    while let Some(cell) = cells.next() {
                        read_cell(cell, &mut line, &palette)?;
                    }
                    match before {
                        Some(same) if **same == line => Arc::clone(same),
                        _ => Arc::new(line),
                    }
                }
            };
            let selected = row.selection()?;
            screen
                .selected
                .push(selected.map(|cells| cells.start_x..cells.end_x.saturating_add(1)));
            screen.ids.push(id);
            screen.lines.push(line);
        }
        snapshot.clean()?;
        Ok(screen)
    }
}

fn cursor(snapshot: &Snapshot<'_>, full_screen: bool) -> Result<Option<Cursor>, Error> {
    let cursor = snapshot.cursor()?;
    Ok(cursor.viewport.map(|at| Cursor {
        row: at.y,
        cell: at.x,
        visible: cursor.visible,
        block: full_screen && cursor.visual_style == CursorVisualStyle::Block,
    }))
}

fn read_cell(
    cell: &ghostty_vt::render::CellIteration<'_>,
    line: &mut Line,
    palette: &Palette,
) -> Result<(), Error> {
    let raw = cell.raw_cell()?;
    let at = u32::try_from(line.text.len()).map_err(|_| Error::InvalidValue)?;
    let width = match raw.wide()? {
        CellWide::Wide => 2,
        CellWide::SpacerTail => 0,
        CellWide::Narrow | CellWide::SpacerHead => 1,
    };
    if width > 0 {
        cell.graphemes_utf8(&mut line.text)?;
        if line.text[at as usize..].starts_with(PLACEHOLDER) {
            line.text.truncate(at as usize);
        }
        if line.text.len() == at as usize {
            line.text.push(' ');
        }
    }
    let look = read_look(cell, raw.has_hyperlink()?, palette)?;
    let look = match line.looks.iter().rposition(|known| *known == look) {
        Some(index) => index,
        None => {
            line.looks.push(look);
            line.looks.len() - 1
        }
    };
    line.cells.push(Cell {
        at,
        width,
        look: u16::try_from(look).map_err(|_| Error::InvalidValue)?,
        role: match raw.semantic_content()? {
            CellSemanticContent::Output => Role::Output,
            CellSemanticContent::Input => Role::Input,
            CellSemanticContent::Prompt => Role::Prompt,
        },
    });
    Ok(())
}

fn read_look(
    cell: &ghostty_vt::render::CellIteration<'_>,
    link: bool,
    palette: &Palette,
) -> Result<Look, Error> {
    let rgb = |RgbColor { r, g, b }| [r, g, b];
    let bg = cell.bg_color()?.map(rgb);
    if !cell.has_styling()? {
        return Ok(Look {
            bg,
            link,
            ..Look::default()
        });
    }
    let style = cell.style()?;
    Ok(Look {
        fg: cell.fg_color()?.map(rgb),
        bg,
        bold: style.bold,
        dim: style.faint,
        italic: style.italic,
        inverse: style.inverse,
        hidden: style.invisible,
        strike: style.strikethrough,
        underline: match style.underline {
            Underline::None => grid::Underline::None,
            Underline::Double => grid::Underline::Double,
            Underline::Curly => grid::Underline::Curly,
            Underline::Dotted => grid::Underline::Dotted,
            Underline::Dashed => grid::Underline::Dashed,
            _ => grid::Underline::Single,
        },
        line: match style.underline_color {
            StyleColor::None => None,
            StyleColor::Palette(index) => palette.0.get(usize::from(index.0)).copied().map(rgb),
            StyleColor::Rgb(colour) => Some(rgb(colour)),
        },
        link,
    })
}

#[cfg(test)]
mod tests {
    use ghostty_vt::TerminalOptions;
    use grid::Layer;

    use super::*;

    struct Fixture {
        terminal: Terminal,
        reader: ScreenReader,
        screen: Screen,
    }

    impl Fixture {
        fn new(cols: u16, output: &str) -> Self {
            let mut terminal = Terminal::new(TerminalOptions {
                cols,
                rows: 5,
                ..Default::default()
            })
            .expect("an engine");
            let mut fixture = Self {
                reader: ScreenReader::new(&mut terminal).expect("a reader"),
                terminal,
                screen: Screen::default(),
            };
            fixture.feed(output);
            fixture
        }

        fn feed(&mut self, output: &str) -> Screen {
            self.terminal.vt_write(output.as_bytes());
            let next = self
                .reader
                .read(&self.terminal, &self.screen)
                .expect("the screen can be read");
            std::mem::replace(&mut self.screen, next)
        }
    }

    #[test]
    fn vowel_marks_stay_in_their_letters_cell() {
        let screen = Fixture::new(10, "مُحمَّد").screen;
        let line = &screen.lines[0];
        assert_eq!(line.text, "مُحمَّد      ");
        let cells: Vec<&str> = (0..5).map(|cell| line.text_of(cell)).collect();
        assert_eq!(cells, ["مُ", "ح", "مَّ", "د", " "]);
        assert_eq!(line.cells.len(), 10);
    }

    #[test]
    fn a_wide_letter_has_a_second_empty_cell() {
        let screen = Fixture::new(4, "界a").screen;
        let line = &screen.lines[0];
        let widths: Vec<u8> = line.cells.iter().map(|cell| cell.width).collect();
        assert_eq!(widths, [2, 0, 1, 1]);
        assert_eq!(
            (line.text_of(0), line.text_of(1), line.text_of(2)),
            ("界", "", "a")
        );
        assert_eq!(line.text, "界a ");
    }

    #[test]
    fn a_wrapped_line_says_so() {
        let screen = Fixture::new(10, "abcdefghijklmnopqrst\r\nnext").screen;
        assert!(screen.lines[0].wraps);
        assert!(!screen.lines[1].wraps);
        assert_eq!(screen.lines[1].text, "klmnopqrst");
    }

    #[test]
    fn unchanged_lines_are_the_same_object() {
        let mut fixture = Fixture::new(10, "one\r\ntwo\r\nthree");
        let before = fixture.feed("!");
        let now = &fixture.screen;
        assert_eq!(now.lines[2].text.trim_end(), "three!");
        assert!(Arc::ptr_eq(&before.lines[0], &now.lines[0]));
        assert!(!Arc::ptr_eq(&before.lines[2], &now.lines[2]));
    }

    #[test]
    fn lines_that_scroll_stay_the_same_object() {
        let mut fixture = Fixture::new(10, "1\r\n2\r\n3\r\n4\r\n5");
        let before = fixture.feed("\r\n6");
        let now = &fixture.screen;
        assert_eq!(now.lines[0].text.trim_end(), "2");
        assert!(Arc::ptr_eq(&before.lines[1], &now.lines[0]));
        assert_eq!(before.ids[1], now.ids[0]);
    }

    #[test]
    fn reads_colours_and_styles() {
        let output = "a\x1b[1;4;38;2;1;2;3mb\x1b[0;7;48;2;9;8;7mc\x1b[0;8md\x1b[0m";
        let line = Arc::clone(&Fixture::new(10, output).screen.lines[0]);
        assert_eq!(line.look_of(0), Look::default());
        let b = line.look_of(1);
        assert_eq!((b.fg, b.bold), (Some([1, 2, 3]), true));
        assert_eq!((b.underline, b.line), (grid::Underline::Single, None));
        let c = line.look_of(2);
        assert_eq!((c.bg, c.inverse), (Some([9, 8, 7]), true));
        assert!(line.look_of(3).hidden);
    }

    #[test]
    fn an_underline_keeps_its_kind_and_its_colour() {
        use grid::Underline::{Curly, Dashed, Dotted, Double, None as Without};
        let output = "\x1b[4:2ma\x1b[4:3;58:2::9:8:7mb\x1b[4:4;58;5;1mc\x1b[4:5;59md\x1b[24me";
        let mut fixture = Fixture::new(10, "");
        let mut palette = fixture.terminal.default_color_palette().expect("readable");
        palette.0[1] = RgbColor { r: 4, g: 5, b: 6 };
        fixture
            .terminal
            .set_default_color_palette(Some(palette))
            .expect("set");
        fixture.feed(output);
        let line = &fixture.screen.lines[0];
        let lines: Vec<_> = (0..5)
            .map(|cell| (line.look_of(cell).underline, line.look_of(cell).line))
            .collect();
        assert_eq!(
            lines,
            [
                (Double, None),
                (Curly, Some([9, 8, 7])),
                (Dotted, Some([4, 5, 6])),
                (Dashed, None),
                (Without, None),
            ]
        );
    }

    /// Two pixels, red and half blue, as a program sends them.
    const RED_AND_BLUE: &str = "/wAA/wAA/4A=";

    fn picture(cols: u16, output: &str) -> Fixture {
        let mut fixture = Fixture::new(cols, "");
        fixture.terminal.resize(cols, 5, 10, 20).expect("resized");
        fixture.feed(output);
        fixture
    }

    #[test]
    fn a_picture_is_read_with_its_place() {
        let fixture = picture(
            10,
            &format!("one\r\n  \x1b_Ga=T,f=32,s=2,v=1,c=4,r=2,X=3,Y=5;{RED_AND_BLUE}\x1b\\"),
        );
        let [picture] = &fixture.screen.pictures[..] else {
            panic!("{:?}", fixture.screen.pictures)
        };
        assert_eq!((picture.cell, picture.row, picture.offset), (2, 1, (3, 5)));
        // Four cells and two rows, less what it begins inside the first one.
        assert_eq!((picture.size, picture.cell_px), ((37, 35), (10, 20)));
        assert_eq!(
            (picture.part, picture.layer),
            ([0, 0, 2, 1], Layer::OverText)
        );
        let image = &picture.image;
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.pixels, [255, 0, 0, 255, 0, 0, 255, 128]);
    }

    #[test]
    fn pictures_without_colour_or_strength_are_read_too() {
        // Three bytes for each pixel, which is what most programs send.
        let fixture = picture(10, "\x1b_Ga=T,f=24,s=2,v=1;/wAAAAD/\x1b\\");
        let image = &fixture.screen.pictures[0].image;
        assert_eq!(image.pixels, [255, 0, 0, 255, 0, 0, 255, 255]);
        // Less than it promised is no picture, and no fault.
        let fixture = picture(10, "\x1b_Ga=T,f=32,s=2,v=9;/wAA/wAA/4A=\x1b\\ok");
        assert!(fixture.screen.pictures.is_empty());
        assert_eq!(fixture.screen.lines[0].text.trim_end(), "ok");
    }

    #[test]
    fn a_png_is_a_picture() {
        // One red pixel.
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
        let fixture = picture(10, &format!("\x1b_Ga=T,f=100;{png}\x1b\\"));
        assert_eq!(fixture.screen.pictures[0].image.pixels, [255, 0, 0, 255]);
    }

    #[test]
    fn a_picture_moves_with_the_text_and_keeps_its_pixels() {
        let mut fixture = picture(
            10,
            &format!("\x1b_Ga=T,q=2,i=7,f=32,s=2,v=1,c=2,r=3;{RED_AND_BLUE}\x1b\\"),
        );
        let before = fixture.feed("\r\n1\r\n2\r\n3");
        let (old, new) = (&before.pictures[0], &fixture.screen.pictures[0]);
        assert_eq!((old.row, new.row), (0, -1));
        assert!(Arc::ptr_eq(&old.image, &new.image));
        // Out of sight, and then deleted.
        fixture.feed("\r\n4\r\n5\r\n6\r\n7");
        assert!(fixture.screen.pictures.is_empty());
        fixture
            .terminal
            .scroll_viewport(ghostty_vt::terminal::ScrollViewport::Top);
        fixture.feed("");
        assert_eq!(fixture.screen.pictures[0].row, 0);
        fixture.feed("\x1b_Ga=d,d=I,i=7\x1b\\");
        assert!(fixture.screen.pictures.is_empty());
    }

    #[test]
    fn pictures_come_from_the_lowest_to_the_highest() {
        let place = |id: u32, z: i32| {
            format!("\x1b[H\x1b_Ga=T,f=32,s=2,v=1,i={id},z={z};{RED_AND_BLUE}\x1b\\")
        };
        let output = [
            place(1, 5),
            place(2, -2_000_000_000),
            place(3, 2),
            place(4, -1),
        ]
        .concat();
        let fixture = picture(10, &output);
        let layers: Vec<_> = fixture
            .screen
            .pictures
            .iter()
            .map(|picture| picture.layer)
            .collect();
        assert_eq!(
            layers,
            [
                Layer::UnderGrounds,
                Layer::UnderText,
                Layer::OverText,
                Layer::OverText
            ]
        );
        let serials = |index: usize| fixture.screen.pictures[index].image.serial;
        // The third one sent lies under the first one.
        assert!(serials(2) > serials(3));
    }

    #[test]
    fn letters_that_stand_for_a_picture_are_not_shown() {
        // As programs inside tmux and yazi place pictures.
        let output = format!(
            "\x1b_Ga=T,U=1,q=2,f=32,s=2,v=1,i=42,c=2,r=1;{RED_AND_BLUE}\x1b\\\x1b[38;5;42m\u{10EEEE}\u{305}\u{305}\u{10EEEE}\u{305}\u{30D}\x1b[39mok"
        );
        let fixture = picture(10, &output);
        assert_eq!(fixture.screen.lines[0].text, "  ok      ");
        let [picture] = &fixture.screen.pictures[..] else {
            panic!("{:?}", fixture.screen.pictures)
        };
        assert_eq!((picture.cell, picture.row), (0, 0));
    }

    #[test]
    fn a_coloured_blank_keeps_its_colour() {
        // Programs paint empty areas by erasing with a colour set.
        let line = Arc::clone(&Fixture::new(4, "\x1b[48;2;9;8;7m\x1b[K").screen.lines[0]);
        assert_eq!(line.text, "    ");
        assert_eq!(line.look_of(3).bg, Some([9, 8, 7]));
    }

    #[test]
    fn knows_the_cursor_and_who_wrote_what() {
        let output = "\x1b]133;A\x07$ \x1b]133;B\x07ls\x1b]133;C\x07\r\nout\x1b[?25l";
        let screen = Fixture::new(10, output).screen;
        let roles: Vec<Role> = (0..4).map(|i| screen.lines[0].cells[i].role).collect();
        assert_eq!(
            roles,
            [Role::Prompt, Role::Prompt, Role::Input, Role::Input]
        );
        assert_eq!(screen.lines[1].cells[0].role, Role::Output);
        let cursor = Cursor {
            row: 1,
            cell: 3,
            visible: false,
            block: false,
        };
        assert_eq!(screen.cursor, Some(cursor));
    }

    #[test]
    fn knows_what_is_selected() {
        let mut fixture = Fixture::new(10, "one\r\ntwo three\r\nfour");
        assert_eq!(fixture.screen.selected, [None, None, None, None, None]);
        let all = fixture.terminal.select_all().expect("readable");
        fixture
            .terminal
            .set_selection(all.as_ref())
            .expect("selected");
        fixture.feed("");
        assert_eq!(fixture.screen.selected[1], Some(0..10));
        assert_eq!(fixture.screen.selected[3], None);
        fixture.terminal.set_selection(None).expect("cleared");
        fixture.feed("");
        assert_eq!(fixture.screen.selected, [None, None, None, None, None]);
    }

    #[test]
    fn only_a_full_screen_program_gets_a_block() {
        let block = |output| {
            let screen = Fixture::new(10, output).screen;
            screen.cursor.expect("a cursor").block
        };
        // As nvim asks for it in normal and in insert mode.
        assert!(block("\x1b[?1049h\x1b[2 q"));
        assert!(!block("\x1b[?1049h\x1b[6 q"));
        assert!(!block("\x1b[?1049h"));
        assert!(!block("\x1b[2 q"));
    }
}
