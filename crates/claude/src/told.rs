//! A conversation line by line, for somebody who reads along.

use memchr::memmem;
use serde_json::Value;

use crate::conversation::{Event, Line, Piece, seconds};
use crate::recent::Step;

/// What one line of a conversation tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    /// Something was said.
    Said(Piece),
    /// Claude began a step.
    Began {
        /// What its end calls it.
        id: String,
        /// When, in seconds since 1970. 0 when that is not known.
        at: i64,
        /// Nothing for what Claude does only to keep order for itself.
        step: Option<Step>,
    },
    /// A step is over.
    Ended {
        /// As it was called when it began.
        id: String,
        /// It did not work.
        failed: bool,
    },
    /// Claude has nothing more to say to the last message.
    Over,
}

/// Reads one line of a conversation's file.
#[must_use]
pub fn told(line: &[u8]) -> Vec<Told> {
    let Some(known) = Line::read(line).filter(|known| !known.is_aside()) else {
        return Vec::new();
    };
    let mut told: Vec<Told> = known
        .events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Said(piece) => Some(Told::Said(piece)),
            Event::Step | Event::Title(_) => None,
        })
        .collect();
    let has = |word: &str| memmem::find(line, word.as_bytes()).is_some();
    if !has(r#""tool_use"#) && !has(r#""end_turn""#) {
        return told;
    }
    let line: Value = serde_json::from_slice(line).unwrap_or_default();
    let message = &line["message"];
    for block in message["content"].as_array().into_iter().flatten() {
        if let Some(id) = block["tool_use_id"].as_str() {
            told.push(Told::Ended {
                id: id.to_owned(),
                failed: block["is_error"] == true,
            });
        } else if block["type"] == "tool_use" {
            told.push(Told::Began {
                id: block["id"].as_str().unwrap_or_default().to_owned(),
                at: line["timestamp"].as_str().and_then(seconds).unwrap_or(0),
                step: Step::read(block),
            });
        }
    }
    if line["type"] == "assistant" && message["stop_reason"] == "end_turn" {
        told.push(Told::Over);
    }
    told
}

/// A message as it was handed over, also one that looks like something Claude Code
/// put there. A command with a stroke is given as it is typed.
#[must_use]
pub fn handed(line: &[u8]) -> Option<Piece> {
    let known = Line::read(line).filter(|known| !known.is_aside())?;
    let (at, text) = known.handed()?;
    let between = |tag: &str| {
        let (begin, end) = (format!("<{tag}>"), format!("</{tag}>"));
        let begin = text.find(&begin)? + begin.len();
        let end = text[begin..].find(&end)?;
        Some(text[begin..begin + end].trim())
    };
    let command = between("command-name").map(|name| {
        let about = between("command-args").unwrap_or_default();
        format!("{name} {about}").trim_end().to_owned()
    });
    Some(Piece {
        by: crate::Speaker::Person,
        at,
        text: command.unwrap_or(text),
    })
}

/// The folder a conversation is in, if this line tells.
#[must_use]
pub fn folder_of(line: &[u8]) -> Option<std::path::PathBuf> {
    memmem::find(line, br#""cwd""#)?;
    Line::read(line)?.folder()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::Speaker;
    use crate::recent::Deed;

    #[test]
    fn a_line_tells_what_was_said_and_done() {
        let line = |kind: &str, message: &str| {
            format!(
                r#"{{"type":"{kind}","timestamp":"2026-12-29T00:59:30.250Z","message":{message}}}"#
            )
        };
        let asked = line("user", r#"{"content":"Look at it"}"#);
        assert!(matches!(
            &told(asked.as_bytes())[..],
            [Told::Said(Piece { by: Speaker::Person, text, at: 1_798_505_970 })] if text == "Look at it"
        ));
        let step = line(
            "assistant",
            r#"{"stop_reason":"tool_use","content":[{"type":"text","text":"I look."},{"type":"tool_use","id":"a","name":"Read","input":{"file_path":"/x/a.rs"}}]}"#,
        );
        let [Told::Said(_), Told::Began { id, at, step }] = &told(step.as_bytes())[..] else {
            panic!("something else");
        };
        assert_eq!((&**id, *at), ("a", 1_798_505_970));
        let step = step.as_ref().expect("a step");
        assert_eq!((step.deed, &*step.about), (Deed::Read, "a.rs"));
        let ended = line(
            "user",
            r#"{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true,"content":"no"}]}"#,
        );
        let ended = told(ended.as_bytes());
        assert_eq!(
            ended,
            [Told::Ended {
                id: "a".into(),
                failed: true
            }]
        );
        let over = line(
            "assistant",
            r#"{"stop_reason":"end_turn","content":[{"type":"text","text":"Done."}]}"#,
        );
        assert!(matches!(
            &told(over.as_bytes())[..],
            [Told::Said(_), Told::Over]
        ));
    }

    #[test]
    fn what_helpers_say_and_what_is_broken_tells_nothing() {
        let aside = r#"{"type":"assistant","isSidechain":true,"message":{"stop_reason":"end_turn","content":[{"type":"text","text":"x"}]}}"#;
        for line in [
            aside,
            "",
            "{",
            r#"{"type":"assistant"}"#,
            r#"{"type":"user","message":7}"#,
        ] {
            assert_eq!(told(line.as_bytes()), [], "{line}");
        }
    }
}
