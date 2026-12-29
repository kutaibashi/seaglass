//! Messages and commands the person saved to use again, and their blanks.
//!
//! A blank is written `{{name}}`. Bash means nothing by that, and a name has
//! only letters, numbers, spaces, `-` and `_`, so what other programs write in
//! two brackets, such as `{{.Names}}`, stays as it is.

use serde::{Deserialize, Serialize};

use crate::layout::ProjectId;

/// What a saved text is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextKind {
    /// It goes into the box for messages to Claude.
    Message,
    /// It goes to the prompt.
    Command,
}

/// A text the person saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedText {
    /// Its number.
    pub id: u32,
    /// What it is for.
    pub kind: TextKind,
    /// The text itself.
    pub text: String,
    /// The project it is offered in, or all of them.
    #[serde(default)]
    pub project: Option<ProjectId>,
}

/// The longest name of a blank.
const LONGEST_NAME: usize = 40;

enum Piece<'a> {
    Plain(&'a str),
    /// The name, and how it is written.
    Blank(&'a str, &'a str),
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    // Where the plain text began that is not in `pieces` yet.
    let mut plain = 0;
    let mut from = 0;
    while let Some(open) = text[from..].find("{{").map(|at| from + at) {
        let inner = open + 2;
        let Some(close) = text[inner..].find("}}").map(|at| inner + at) else {
            break;
        };
        let name = text[inner..close].trim();
        if is_name(name) {
            pieces.push(Piece::Plain(&text[plain..open]));
            pieces.push(Piece::Blank(name, &text[open..close + 2]));
            plain = close + 2;
            from = plain;
        } else {
            // The next one may begin inside.
            from = open + 1;
        }
    }
    pieces.push(Piece::Plain(&text[plain..]));
    pieces
}

fn is_name(name: &str) -> bool {
    let fits = |letter: char| letter.is_alphanumeric() || matches!(letter, ' ' | '-' | '_');
    !name.is_empty() && name.chars().count() <= LONGEST_NAME && name.chars().all(fits)
}

/// The names of the blanks in a text, each once, in their order.
#[must_use]
pub fn blanks(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for piece in pieces(text) {
        if let Piece::Blank(name, _) = piece
            && !names.iter().any(|known| known == name)
        {
            names.push(name.to_owned());
        }
    }
    names
}

/// The text with something in its blanks, in the order of [`blanks`]. One
/// without anything stays as it is written.
#[must_use]
pub fn filled(text: &str, values: &[String]) -> String {
    let names = blanks(text);
    let value = |name: &str| {
        let at = names.iter().position(|known| known == name)?;
        values.get(at).filter(|value| !value.is_empty())
    };
    (pieces(text).into_iter())
        .map(|piece| match piece {
            Piece::Plain(plain) => plain,
            Piece::Blank(name, written) => value(name).map_or(written, String::as_str),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blanks_have_names_in_any_language() {
        assert_eq!(
            blanks("ssh {{user}}@{{ اسم الخادم }}"),
            ["user", "اسم الخادم"]
        );
        assert_eq!(blanks("cp {{file}} {{file}}.old"), ["file"]);
        // What means something else is none.
        for text in [
            "docker ps --format '{{.Names}}'",
            "echo ${HOME} {a,b} {{}} {{",
            "awk '{print $1}'",
            "echo {{a\nb}}",
        ] {
            assert_eq!(blanks(text), [""; 0], "{text}");
        }
        assert_eq!(blanks("{{.A {{b}}"), ["b"]);
        assert_eq!(blanks("{{{x}}}"), ["x"]);
    }

    #[test]
    fn filling_changes_only_the_blanks() {
        let fill = |text: &str, values: &[&str]| {
            let values: Vec<_> = values.iter().map(|&value| value.to_owned()).collect();
            filled(text, &values)
        };
        assert_eq!(
            fill("cp {{a}} {{b}} {{a}}", &["س", "{{a}}"]),
            "cp س {{a}} س"
        );
        assert_eq!(fill("cp {{ a }} {{b}}", &["", "x"]), "cp {{ a }} x");
        assert_eq!(fill("{{.Names}} {{a}}", &["1"]), "{{.Names}} 1");
        assert_eq!(fill("plain", &["1"]), "plain");
        assert_eq!(fill("{{a}}", &[]), "{{a}}");
    }
}
