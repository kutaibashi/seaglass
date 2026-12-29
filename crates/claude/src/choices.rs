//! The answers Claude Code offers below a question, each with its number.

/// One of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The key that takes it, from 1 to 9.
    pub number: u8,
    /// Its first line and its last one.
    pub first: usize,
    pub last: usize,
    /// Where its number is in the first line, in bytes.
    pub at: usize,
    /// The arrow stands before it.
    pub chosen: bool,
}

/// The answers on a screen, from the first to the last. Empty unless they are
/// the last thing there, with the arrow before one of them.
#[must_use]
pub fn choices(lines: &[&str]) -> Vec<Choice> {
    let last_chosen = (lines.iter().enumerate().rev())
        .find_map(|(line, text)| Some((line, answer(text).filter(|answer| answer.chosen)?)));
    let Some((start, chosen)) = last_chosen else {
        return Vec::new();
    };
    let mut found = vec![chosen.on(start)];
    let mut wanted = chosen.number - 1;
    for (line, text) in lines.iter().enumerate().take(start).rev() {
        if wanted == 0 {
            break;
        }
        match answer(text) {
            Some(answer) if answer.column == chosen.column && answer.number == wanted => {
                found.insert(0, answer.on(line));
                wanted -= 1;
            }
            _ if explains(text, chosen.column) || separates(text) => {}
            _ => break,
        }
    }
    if wanted > 0 {
        return Vec::new();
    }
    wanted = chosen.number + 1;
    let mut end = lines.len();
    for (line, text) in lines.iter().enumerate().skip(start + 1) {
        match answer(text) {
            Some(answer) if answer.column == chosen.column && answer.number == wanted => {
                found.push(answer.on(line));
                wanted += 1;
            }
            _ if explains(text, chosen.column) || separates(text) => {}
            _ => {
                end = line;
                break;
            }
        }
    }
    let below = lines.iter().skip(end).filter(|text| !separates(text));
    if found.len() < 2 || below.count() > BELOW {
        return Vec::new();
    }
    let next: Vec<usize> = found.iter().skip(1).map(|choice| choice.first).collect();
    for (choice, next) in found.iter_mut().zip(next.into_iter().chain([end])) {
        let explained = (lines.iter().take(next).skip(choice.first + 1))
            .take_while(|text| explains(text, chosen.column));
        choice.last = choice.first + explained.count();
    }
    found
}

/// The lines that can stand below the answers: what other keys do.
const BELOW: usize = 3;

/// A line that begins with a number.
struct Answer {
    number: u8,
    at: usize,
    /// How many letters are before the number.
    column: usize,
    chosen: bool,
}

impl Answer {
    fn on(&self, line: usize) -> Choice {
        Choice {
            number: self.number,
            first: line,
            last: line,
            at: self.at,
            chosen: self.chosen,
        }
    }
}

fn answer(line: &str) -> Option<Answer> {
    let begun = line.trim_start();
    let pointed = begun.strip_prefix('❯').map(str::trim_start);
    let rest = pointed.unwrap_or(begun);
    let number = match rest.bytes().next()? {
        digit @ b'1'..=b'9' => digit - b'0',
        _ => return None,
    };
    let words = rest.get(1..)?.strip_prefix('.')?;
    if !words.starts_with(char::is_whitespace) || words.trim().is_empty() {
        return None;
    }
    let at = line.len() - rest.len();
    Some(Answer {
        number,
        at,
        column: line.get(..at)?.chars().count(),
        chosen: pointed.is_some(),
    })
}

/// It goes on with the answer above: it begins further in than the numbers.
fn explains(line: &str, column: usize) -> bool {
    !line.trim().is_empty() && line.chars().take_while(|c| c.is_whitespace()).count() > column
}

/// Nothing, or a rule.
fn separates(line: &str) -> bool {
    line.trim().chars().all(|c| matches!(c, '─' | '╌' | '━'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(screen: &str) -> Vec<(u8, usize, usize, bool)> {
        let lines: Vec<&str> = screen.lines().collect();
        choices(&lines)
            .into_iter()
            .map(|choice| {
                assert!(lines[choice.first][choice.at..].starts_with(&choice.number.to_string()));
                (choice.number, choice.first, choice.last, choice.chosen)
            })
            .collect()
    }

    #[test]
    fn a_permission_is_asked_for() {
        let screen = "\
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and always allow access to /tmp/work from this
      project
   3. Yes, and switch to auto mode · auto mode handles these prompts for you
   4. No

 tab to amend · ctrl+x r to report unwanted prompt · esc to cancel
";
        assert_eq!(
            found(screen),
            [
                (1, 1, 1, true),
                (2, 2, 3, false),
                (3, 4, 4, false),
                (4, 5, 5, false)
            ]
        );
    }

    #[test]
    fn a_question_with_explanations_and_a_rule() {
        let screen = "\
أي مكتبة نستعمل؟

  1. الأولى
     أسرع قليلًا.
❯ 2. الثانية
     1. ليست جوابًا، بل شرح
  3. Type something.
────────────────────
  4. Chat about this

Enter to select · ↑/↓ to navigate · Esc to cancel";
        assert_eq!(
            found(screen),
            [
                (1, 2, 3, false),
                (2, 4, 5, true),
                (3, 6, 6, false),
                (4, 8, 8, false)
            ]
        );
    }

    #[test]
    fn a_list_is_not_a_question() {
        // Nothing is chosen in it.
        assert_eq!(found("1. one\n2. two\n3. three"), []);
        // One line, or a number that is missing.
        assert_eq!(found("❯ 1. one"), []);
        assert_eq!(found("❯ 2. two\n  3. three"), []);
        assert_eq!(found("❯ 1. one\n  3. three"), []);
        // Not below each other.
        assert_eq!(found("❯ 1. one\n    2. two\n"), []);
        // What the person said, with the answer of Claude below it.
        let said = "❯ 1. fix it\n  2. test it\n\n● Done.\n\n  One\n  Two\n  Three\n  Four\n  Five";
        assert_eq!(found(said), []);
        assert_eq!(found(""), []);
        assert_eq!(found("❯ \n  ? for shortcuts"), []);
    }

    #[test]
    fn only_the_last_question_counts() {
        let screen = "❯ 1. old\n  2. older\n\n❯ 1. new\n  2. newer";
        assert_eq!(found(screen), [(1, 3, 3, true), (2, 4, 4, false)]);
    }

    #[test]
    fn a_key_takes_no_more_than_nine() {
        let mut screen = String::from("❯ 1. first\n");
        for number in 2..=11 {
            screen.push_str(&format!("  {number}. more\n"));
        }
        assert_eq!(found(&screen).len(), 9);
    }
}
