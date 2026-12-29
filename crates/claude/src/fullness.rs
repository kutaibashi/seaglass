//! How full a conversation is.

use std::io;
use std::path::Path;

use memchr::memmem;
use serde::Deserialize;

use crate::conversation::lines;

/// How much of the end of a file is looked at first, and at most.
const FIRST_LOOK: u64 = 256 * 1024;
const LAST_LOOK: u64 = 64 * 1024 * 1024;

/// What a conversation holds now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// The model that read it last.
    pub model: String,
    /// How much it read.
    pub tokens: u64,
}

/// How much a model can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// All of it.
    pub tokens: u64,
    /// What Claude Code keeps free. Before it touches this, it shortens the
    /// conversation by itself.
    pub spare: u64,
}

impl Room {
    /// The room in the answer to `/context`.
    #[must_use]
    pub fn read(answer: &str) -> Option<Self> {
        let all = answer.lines().find_map(|line| {
            let (_, rest) = line.split_once("**Tokens:**")?;
            number(rest.split_once('/')?.1)
        })?;
        let spare = answer.lines().find_map(|line| {
            let (_, rest) = line.split_once("Autocompact buffer")?;
            number(rest.trim_start_matches([' ', '|']))
        });
        let spare = spare.unwrap_or_default();
        (spare < all).then_some(Self { tokens: all, spare })
    }

    /// How full it is, in percent. `None` when more is in it than fits: then
    /// this is not its room.
    #[must_use]
    pub fn share(&self, held: u64) -> Option<u8> {
        if held > self.tokens {
            return None;
        }
        let share = held.saturating_mul(100) / self.tokens.checked_sub(self.spare)?.max(1);
        Some(u8::try_from(share).unwrap_or(100).min(100))
    }
}

/// A number such as `18.4k`, `400k` or `1M` at the beginning of a text.
fn number(text: &str) -> Option<u64> {
    let text = text.trim_start();
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    let (digits, rest) = text.split_at(end);
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let unit: u64 = match rest.chars().next() {
        Some('k' | 'K') => 1_000,
        Some('m' | 'M') => 1_000_000,
        _ => 1,
    };
    let mut value = whole.parse::<u64>().ok()?.checked_mul(unit)?;
    let mut place = unit;
    for digit in part.bytes() {
        place /= 10;
        value = value.checked_add(u64::from(digit.checked_sub(b'0')?).checked_mul(place)?)?;
    }
    Some(value)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    is_sidechain: Option<bool>,
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    model: String,
    usage: Usage,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
}

/// What the last reply in a conversation's file says about how much it holds.
/// `None` before the first one, and right after it was shortened.
///
/// # Errors
///
/// When the file can't be read.
pub fn held(file: &Path) -> io::Result<Option<Held>> {
    let size = std::fs::metadata(file)?.len();
    let mut look = FIRST_LOOK;
    loop {
        let begin = size.saturating_sub(look);
        // The first line of a part has most likely lost its beginning.
        let mut whole = begin == 0;
        let mut last = None;
        lines(file, begin, |line, _| {
            if std::mem::replace(&mut whole, true) {
                last = read(line).or_else(|| last.take());
            }
            true
        })?;
        if let Some(found) = last {
            return Ok(found);
        }
        if begin == 0 || look >= LAST_LOOK {
            return Ok(None);
        }
        look *= 4;
    }
}

/// What a line says about it, if anything.
fn read(line: &[u8]) -> Option<Option<Held>> {
    let has = |words: &str| memmem::find(line, words.as_bytes()).is_some();
    if has(r#""type":"system""#) && has(r#""subtype":"compact_boundary""#) {
        return Some(None);
    }
    if !has(r#""type":"assistant""#) {
        return None;
    }
    let entry: Entry = serde_json::from_slice(line).ok()?;
    let Message { model, usage } = entry.message;
    // Notes of Claude Code itself stand under a name in angle brackets.
    if entry.is_sidechain == Some(true) || model.starts_with('<') {
        return None;
    }
    let tokens = (usage.input_tokens)
        .saturating_add(usage.cache_read_input_tokens)
        .saturating_add(usage.cache_creation_input_tokens);
    Some(Some(Held { model, tokens }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = "## Context Usage\n\n**Model:** claude-opus-5-6\n\
        **Tokens:** 18.4k / 400k (5%)\n\n| Category | Tokens | Percentage |\n|---|---|---|\n\
        | Free space | 348.6k | 87.1% |\n| Autocompact buffer | 33k | 8.3% |\n";

    #[test]
    fn the_room_of_a_model_is_read() {
        let room = Room::read(ANSWER).expect("a room");
        assert_eq!((room.tokens, room.spare), (400_000, 33_000));
        assert_eq!(room.share(0), Some(0));
        assert_eq!(room.share(293_600), Some(80));
        assert_eq!(room.share(367_000), Some(100));
        assert_eq!(room.share(399_000), Some(100));
        // That was another model's room.
        assert_eq!(room.share(500_000), None);
        // Without shortening, all of it is used.
        let plain = Room::read("**Tokens:** 1.25k / 1M (0%)").expect("a room");
        assert_eq!((plain.tokens, plain.spare), (1_000_000, 0));
        for wrong in [
            "",
            "**Tokens:** many",
            "**Tokens:** 1k / 10k\nAutocompact buffer | 20k |",
        ] {
            assert_eq!(Room::read(wrong), None, "{wrong}");
        }
        assert_eq!(number("348.6k |"), Some(348_600));
    }

    #[test]
    fn the_last_reply_says_how_much_a_conversation_holds() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("talk.jsonl");
        let said = |model: &str, read: u64, aside: bool| {
            format!(
                r#"{{"type":"assistant","isSidechain":{aside},"message":{{"model":"{model}","content":[],"usage":{{"input_tokens":2,"cache_read_input_tokens":{read},"cache_creation_input_tokens":10,"output_tokens":9}}}}}}"#
            )
        };
        let is = |text: &str, held_: Option<(&str, u64)>| {
            std::fs::write(&file, text).expect("written");
            let found = held(&file).expect("read");
            let expected = held_.map(|(model, tokens)| Held {
                model: model.into(),
                tokens,
            });
            assert_eq!(found, expected);
        };
        is("", None);
        is(r#"{"type":"user","message":{"content":"hi"}}"#, None);
        let one = format!("{}\n", said("opus", 100, false));
        // Helpers and Claude Code's own notes don't count.
        let more = format!(
            "{one}{}\n{}\n",
            said("haiku", 7, true),
            said("<synthetic>", 0, false)
        );
        is(&more, Some(("opus", 112)));
        // The output of a tool may be longer than the first look.
        let long = format!(
            "{one}{{\"type\":\"user\",\"x\":\"{}\"}}\n",
            "y".repeat(700_000)
        );
        is(&long, Some(("opus", 112)));
        // After shortening, nobody knows until the next reply.
        let short = format!("{one}{{\"type\":\"system\",\"subtype\":\"compact_boundary\"}}\n");
        is(&short, None);
        is(
            &format!("{short}{}\n", said("opus", 50, false)),
            Some(("opus", 62)),
        );
        assert!(held(&folder.path().join("none")).is_err());
    }
}
