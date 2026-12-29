//! Whole screens, as real programs drew them.

mod common;

use arabic::layout::{Flips, Kind, Options, Row, lay_out};
use arabic::side::Side;
use grid::Screen;

fn laid_out(output: &[u8], cols: u16, rows: u16) -> (Screen, Vec<Row>) {
    let screen = common::screen(output, cols, rows);
    let options = Options {
        flips: &Flips::new(),
        listing: &[],
        cut: None,
        cursor: None,
    };
    let rows = lay_out(&screen, &options);
    (screen, rows)
}

fn check_all(output: &[u8], cols: u16, rows: u16) -> (Screen, Vec<Row>) {
    let (screen, laid) = laid_out(output, cols, rows);
    assert_eq!(laid.len(), usize::from(rows));
    for (line, row) in screen.lines.iter().zip(&laid) {
        let mut next = 0;
        let mut letters = String::new();
        for stretch in &row.stretches {
            assert_eq!(stretch.cells.start, next, "no gap in {:?}", line.text);
            next = stretch.cells.end;
            assert_eq!(stretch.cell_of.len(), stretch.text.encode_utf16().count());
            assert!(
                stretch
                    .cell_of
                    .iter()
                    .all(|cell| stretch.cells.contains(cell))
            );
            let added = |c: &char| matches!(c, '\u{200E}' | '\u{2066}' | '\u{2069}');
            letters.extend(stretch.text.chars().filter(|c| !added(c)));
            if stretch.kind == Kind::Flow {
                // Its trailing blanks are not drawn.
                let drawn = letters.len();
                letters.extend(line.text[drawn..].chars().take_while(|c| c.is_whitespace()));
            }
        }
        assert_eq!(next, cols);
        assert_eq!(letters.trim_end(), line.text.trim_end(), "nothing is lost");
    }
    (screen, laid)
}

fn side_of(screen: &Screen, rows: &[Row], part: &str) -> Vec<Side> {
    let found: Vec<Side> = screen
        .lines
        .iter()
        .zip(rows)
        .filter(|(line, _)| line.text.contains(part))
        .map(|(_, row)| row.side)
        .collect();
    assert!(!found.is_empty(), "{part} is on the screen");
    found
}

#[test]
fn an_answer_of_claude() {
    let output = include_bytes!("../../../tests/screens/claude-reply.bin");
    let (screen, rows) = check_all(output, 100, 50);
    assert_eq!(side_of(&screen, &rows, "print("), [Side::Left; 2]);
}

#[test]
fn claude_asks_for_permission() {
    let output = include_bytes!("../../../tests/screens/claude-permission.bin");
    let (screen, rows) = check_all(output, 110, 45);
    assert_eq!(side_of(&screen, &rows, "auto mode handles"), [Side::Left]);
}

#[test]
fn a_long_message_in_claudes_box_is_all_on_the_right() {
    let output = include_bytes!("../../../tests/screens/claude-typing.bin");
    let (screen, rows) = check_all(output, 110, 45);
    let sides = side_of(&screen, &rows, "server.ts");
    assert!(sides.len() > 5, "the message fills many rows");
    assert!(sides.iter().all(|side| *side == Side::Right), "{sides:?}");
}
