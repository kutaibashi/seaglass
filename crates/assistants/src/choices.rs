//! The answers that an AI offers below a question, each with its number.

use crate::Assistant;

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

/// The answers on a screen of one of them, from the first to the last. Empty unless
/// they are the last thing there, with the arrow before one of them.
#[must_use]
pub fn choices(assistant: Assistant, lines: &[&str]) -> Vec<Choice> {
    let arrow = match assistant {
        Assistant::Claude => '❯',
        Assistant::Codex => '›',
        Assistant::Antigravity => '>',
        _ => return Vec::new(),
    };
    let answer = |line: &str| answer(line, arrow);
    let last_chosen = (lines.iter().enumerate().rev())
        .find_map(|(line, text)| Some((line, answer(text).filter(|answer| answer.chosen)?)));
    let Some((start, chosen)) = last_chosen else {
        return Vec::new();
    };
    // Antigravity breaks a long answer so that it goes on at the left edge.
    let goes_on = |line: usize| {
        let (Some(text), Some(above)) = (lines.get(line), line.checked_sub(1)) else {
            return false;
        };
        explains(text, chosen.column)
            || assistant == Assistant::Antigravity
                && !text.starts_with(char::is_whitespace)
                && !separates(text)
                && lines.get(above).is_some_and(|above| !separates(above))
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
            _ if goes_on(line) || separates(text) => {}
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
            _ if goes_on(line) || separates(text) => {}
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
        let explained = (choice.first + 1..next).take_while(|line| goes_on(*line));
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

fn answer(line: &str, arrow: char) -> Option<Answer> {
    let begun = line.trim_start();
    let pointed = begun.strip_prefix(arrow).map(str::trim_start);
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
        found_in(Assistant::Claude, screen)
    }

    fn found_in(assistant: Assistant, screen: &str) -> Vec<(u8, usize, usize, bool)> {
        let lines: Vec<&str> = screen.lines().collect();
        choices(assistant, &lines)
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

    // As Codex 0.180.0 and Antigravity 1.6.7 show them.

    #[test]
    fn codex_asks() {
        let screen = "\
  Would you like to run the following command?

  $ make all

› 1. Yes, proceed (y)
  2. Yes, and don't ask again for commands that start
     with `make all` (p)
  3. No, and tell Codex what to do differently (esc)

  Press enter to confirm or esc to cancel";
        let answers = [(1, 4, 4, true), (2, 5, 6, false), (3, 7, 7, false)];
        assert_eq!(found_in(Assistant::Codex, screen), answers);
        // Each has its own arrow.
        assert_eq!(found(screen), []);
        assert_eq!(found_in(Assistant::Gemini, screen), []);
        let screen = "\
  Question 1/2 (2 unanswered)
  Which colour?

    1. Blue   As the sea.
  › 2. Green  As the
              grass.

  tab to add notes | enter to submit answer | esc to interrupt";
        let answers = [(1, 3, 3, false), (2, 4, 5, true)];
        assert_eq!(found_in(Assistant::Codex, screen), answers);
    }

    #[test]
    fn antigravity_asks() {
        let screen = "\
Requesting permission for:
   touch /home/me/notes/one-long-name

Run this command?
> 1. Yes, run command
  2. Yes, and always allow in this conversation for commands that start with 'touch /home/me/
notes/one-long-name'
  3. Yes, and always allow for commands that start with 'touch' (Persist to settings.json)
  4. No, cancel

  ↑/↓ navigate · tab amend · ctrl+g edit/expand command
esc to cancel                      auto · ⚑ 1 needs you";
        let answers = [
            (1, 4, 4, true),
            (2, 5, 6, false),
            (3, 7, 7, false),
            (4, 8, 8, false),
        ];
        assert_eq!(found_in(Assistant::Antigravity, screen), answers);
        // The arrow is below such an answer.
        let lower = screen.replace("> 1.", "  1.").replace("  4.", "> 4.");
        let numbers = found_in(Assistant::Antigravity, &lower);
        assert_eq!(numbers.len(), 4);
        assert!(numbers[3].3);
        let several = "\
Question 2/2: Which fruits?

  1. [x] Apple
> 2. [ ] Pear
  3. Write-in...

  ↑/↓ navigate · space toggle · enter submit all
esc to cancel";
        let answers = [(1, 2, 2, false), (2, 3, 3, true), (3, 4, 4, false)];
        assert_eq!(found_in(Assistant::Antigravity, several), answers);
        // Whether a folder is trusted has no numbers.
        let trust = "Do you trust this?\n\n> Yes, I trust this folder\n  No, exit";
        assert_eq!(found_in(Assistant::Antigravity, trust), []);
    }

    #[test]
    fn what_was_said_to_them_is_no_question() {
        for (assistant, arrow) in [(Assistant::Codex, '›'), (Assistant::Antigravity, '>')] {
            let said = format!(
                "{arrow} 1. fix it\n  2. test it\n\n• Done.\n\n  One\n  Two\n  Three\n  Four"
            );
            assert_eq!(found_in(assistant, &said), []);
        }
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
