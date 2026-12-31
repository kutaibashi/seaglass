//! The command that is being typed.

use crate::{Line, Role, Screen};

/// What stands at the prompt.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    /// The text, with new lines where the person pressed Enter.
    pub text: String,
    /// The shell asks for more, because the command isn't whole yet.
    pub more: bool,
    /// The row where its prompt begins.
    pub row: usize,
}

impl Screen {
    /// What was typed at the prompt that begins in row `first`. None while the
    /// cursor is out of sight.
    #[must_use]
    pub fn typed_from(&self, first: usize) -> Option<Typed> {
        let here = usize::from(self.cursor?.row);
        let mut typed = Typed {
            row: first,
            ..Typed::default()
        };
        // A line that is full goes on in the next row.
        let mut wrapped = true;
        for (row, line) in self.lines.iter().enumerate().skip(first) {
            let text = typed_in(line);
            let asks = has(line, Role::Prompt);
            if row > here && (text.is_empty() || asks) {
                break;
            }
            if !typed.text.is_empty() {
                if !wrapped {
                    typed.text.push('\n');
                }
                // A prompt behind something typed asks for the rest of it.
                typed.more |= asks;
            }
            typed.text += &text;
            wrapped = line.wraps;
        }
        (first <= here).then(|| {
            typed.text.truncate(typed.text.trim_end_matches('\n').len());
            typed
        })
    }
}

fn has(line: &Line, role: Role) -> bool {
    line.cells.iter().any(|cell| cell.role == role)
}

fn typed_in(line: &Line) -> String {
    let cells = || line.cells.iter().enumerate();
    let is_typed = |(_, cell): &(usize, &crate::Cell)| cell.role == Role::Input;
    let Some((first, last)) =
        (cells().find(is_typed).map(|(at, _)| at)).zip(cells().rfind(is_typed).map(|(at, _)| at))
    else {
        return String::new();
    };
    // Bash clears the rest of the row with cells of the same kind.
    let text = (first..=last)
        .map(|cell| line.text_of(cell))
        .collect::<String>();
    if line.wraps {
        text
    } else {
        text.trim_end().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{Cell, Cursor};

    /// Rows whose prompt ends behind `|`. What isn't marked was printed.
    fn screen(rows: &[&str], cursor: u16) -> Screen {
        let line = |text: &&str| {
            let (prompt, typed) = text.split_once('|').unwrap_or(("", ""));
            let text = if typed.is_empty() && prompt.is_empty() {
                *text
            } else {
                ""
            };
            let mut line = Line::default();
            let letters = (prompt.chars().map(|c| (c, Role::Prompt)))
                .chain(typed.chars().map(|c| (c, Role::Input)))
                .chain(text.chars().map(|c| (c, Role::Output)));
            for (letter, role) in letters {
                let at = u32::try_from(line.text.len()).expect("short");
                line.text.push(letter);
                line.cells.push(Cell {
                    at,
                    width: 1,
                    role,
                    ..Cell::default()
                });
            }
            Arc::new(line)
        };
        Screen {
            lines: rows.iter().map(line).collect(),
            cursor: Some(Cursor {
                row: cursor,
                cell: 0,
                visible: true,
                block: false,
            }),
            ..Screen::default()
        }
    }

    fn typed(rows: &[&str], first: usize, cursor: u16) -> (String, bool) {
        let typed = screen(rows, cursor)
            .typed_from(first)
            .expect("it is in sight");
        (typed.text, typed.more)
    }

    #[test]
    fn the_command_is_read_without_its_prompt() {
        assert_eq!(typed(&["me> |ls -la   "], 0, 0), ("ls -la".into(), false));
        assert_eq!(typed(&["me> | "], 0, 0), (String::new(), false));
        // The one before it left no output.
        assert_eq!(typed(&["me> |true", "me> |ls"], 1, 1), ("ls".into(), false));
    }

    #[test]
    fn a_command_that_is_not_whole_goes_on() {
        assert_eq!(
            typed(&["me> |echo 'a", "> |b"], 0, 1),
            ("echo 'a\nb".into(), true)
        );
        // A prompt of two rows asks for nothing more.
        assert_eq!(typed(&["~/x| ", "me> |ls"], 0, 1), ("ls".into(), false));
    }

    #[test]
    fn out_of_sight_nothing_is_said() {
        let mut above = screen(&["me> |ls"], 0);
        above.cursor = None;
        assert_eq!(above.typed_from(0), None);
        assert_eq!(screen(&["a", "me> |ls"], 0).typed_from(1), None);
    }
}
