//! Screens made by the real engine.

use ghostty_vt::{Terminal, TerminalOptions};
use grid::Screen;
use term::ScreenReader;

pub fn screen(output: &[u8], cols: u16, rows: u16) -> Screen {
    let mut terminal = Terminal::new(TerminalOptions {
        cols,
        rows,
        ..Default::default()
    })
    .expect("an engine");
    terminal.vt_write(output);
    ScreenReader::new(&mut terminal)
        .expect("a reader")
        .read(&terminal, &Screen::default())
        .expect("the screen can be read")
}
