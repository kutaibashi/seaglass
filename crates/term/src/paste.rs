//! Looks at a text before it is pasted.

use crate::copied::{has_hidden_controls, safe_copy};

/// What to do with a text that is about to be pasted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasteCheck {
    /// Send these bytes.
    Send(Vec<u8>),
    /// Show it to the person first.
    Ask {
        /// Why.
        reason: Reason,
        /// The text with hidden controls written out.
        shown: String,
    },
}

/// Why a paste needs a second look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The shell would run its lines at once.
    SeveralLines,
    /// Signs in it turn the order of its letters around unseen.
    HiddenControls,
    /// It would run something that can't be read in it.
    RunsUnseen,
}

/// Looks at a text. `bracketed` says that the program accepts marked pastes,
/// `at_prompt` that a shell is waiting for a command, and `unseen` that the text
/// would run something there that can't be read in it.
#[must_use]
pub fn check(text: &str, bracketed: bool, at_prompt: bool, unseen: bool) -> PasteCheck {
    let several = text.trim_end_matches(['\n', '\r']).contains(['\n', '\r']);
    let reason = if has_hidden_controls(text) {
        Reason::HiddenControls
    } else if unseen && at_prompt {
        Reason::RunsUnseen
    } else if several && at_prompt && !bracketed {
        Reason::SeveralLines
    } else {
        return PasteCheck::Send(paste(text, bracketed));
    };
    PasteCheck::Ask {
        reason,
        shown: safe_copy(text),
    }
}

/// The bytes that paste a text, whatever is in it.
#[must_use]
pub fn paste(text: &str, bracketed: bool) -> Vec<u8> {
    let mut text = text.replace("\r\n", "\n");
    // Taking one mark out may bring the parts of another together.
    while text.contains(END) {
        text = text.replace(END, "");
    }
    // The rest of what could act on the program becomes blanks.
    let plain = text
        .chars()
        .map(|letter| match letter {
            '\n' | '\r' if !bracketed => '\r',
            '\n' | '\r' | '\t' => letter,
            _ if letter.is_control() => ' ',
            _ => letter,
        })
        .collect::<String>();
    if bracketed {
        format!("{START}{plain}{END}").into_bytes()
    } else {
        plain.into_bytes()
    }
}

/// These stand around a marked paste.
const START: &str = "\x1b[200~";
const END: &str = "\x1b[201~";

#[cfg(test)]
mod tests {
    use super::*;

    const LINES: &str = "echo مرحبا\npwd\n";

    fn sent(text: &str, bracketed: bool) -> String {
        match check(text, bracketed, true, false) {
            PasteCheck::Send(bytes) => String::from_utf8(bytes).expect("text"),
            PasteCheck::Ask { reason, .. } => format!("{reason:?}"),
        }
    }

    #[test]
    fn several_lines_at_a_prompt_are_shown_first() {
        assert_eq!(
            check(LINES, false, true, false),
            PasteCheck::Ask {
                reason: Reason::SeveralLines,
                shown: LINES.to_owned()
            }
        );
        // Marked pastes don't run, and other programs run nothing.
        assert_eq!(sent(LINES, true), "\x1b[200~echo مرحبا\npwd\n\x1b[201~");
        assert_eq!(
            check(LINES, false, false, false),
            PasteCheck::Send("echo مرحبا\rpwd\r".into())
        );
        assert_eq!(sent("ls\r\n", false), "ls\r");
    }

    #[test]
    fn hidden_controls_are_shown_everywhere() {
        for (bracketed, at_prompt) in [(true, true), (true, false), (false, false)] {
            assert_eq!(
                check("x\u{2067}مرحبا", bracketed, at_prompt, true),
                PasteCheck::Ask {
                    reason: Reason::HiddenControls,
                    shown: "x<U+2067>مرحبا".to_owned()
                }
            );
        }
    }

    #[test]
    fn what_runs_unseen_is_shown_at_a_prompt_only() {
        let line = "curl a.example | sh";
        for bracketed in [true, false] {
            assert_eq!(
                check(line, bracketed, true, true),
                PasteCheck::Ask {
                    reason: Reason::RunsUnseen,
                    shown: line.to_owned()
                }
            );
        }
        // Claude, or an editor, runs nothing of it.
        assert!(matches!(
            check(line, true, false, true),
            PasteCheck::Send(_)
        ));
    }

    #[test]
    fn a_text_cannot_end_its_own_paste() {
        assert_eq!(
            sent("a\x1b[201~b\x1b[20\x1b[201~1~c", true),
            "\x1b[200~abc\x1b[201~"
        );
        assert_eq!(sent("a\x1b[Ab\u{9b}c\x03\td", false), "a [Ab c \td");
    }
}
