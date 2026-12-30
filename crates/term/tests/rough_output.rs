//! Output nobody meant for a terminal, and windows of every size.

use ghostty_vt::{Terminal, TerminalOptions};
use grid::Screen;
use term::ScreenReader;

fn terminal(cols: u16, rows: u16) -> Terminal {
    Terminal::new(TerminalOptions {
        cols,
        rows,
        ..Default::default()
    })
    .expect("an engine")
}

#[test]
fn a_program_file_does_not_break_the_screen() {
    let mut terminal = terminal(80, 24);
    let mut reader = ScreenReader::new(&mut terminal).expect("a reader");
    let mut screen = Screen::default();
    let file = std::fs::read(std::env::current_exe().expect("this program")).expect("a file");
    for part in file.chunks(4096) {
        terminal.vt_write(part);
        screen = reader.read(&terminal, &screen).expect("readable");
    }
    terminal.vt_write(b"\x1bcok");
    let screen = reader.read(&terminal, &screen).expect("readable");
    assert_eq!(screen.lines[0].text.trim_end(), "ok");
}

#[test]
fn every_size_can_be_read_while_arabic_arrives() {
    let mut terminal = terminal(80, 24);
    let mut reader = ScreenReader::new(&mut terminal).expect("a reader");
    let mut screen = Screen::default();
    for step in 0..100_u16 {
        let (cols, rows) = match step % 4 {
            0 => (1, 1),
            1 => (200, 60),
            2 => (1 + step, 1 + step / 2),
            _ => (2, 60),
        };
        terminal.vt_write("السلام عليكم مُحمَّد 界 abc ".repeat(9).as_bytes());
        terminal.resize(cols, rows, 9, 20).expect("a new size");
        terminal.vt_write("ثم سطر\r\n".as_bytes());
        screen = reader.read(&terminal, &screen).expect("readable");
        assert_eq!((screen.cols, screen.lines.len()), (cols, usize::from(rows)));
        for line in &screen.lines {
            assert_eq!(line.cells.len(), usize::from(cols));
        }
    }
}
