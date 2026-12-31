//! The end of a conversation: what was said last, what Claude did since a moment,
//! and the pictures the person sent.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use memchr::{memchr, memmem, memrchr};
use serde::Deserialize;
use serde_json::Value;

use crate::conversation::{Speaker, lines, read_from};

/// How much of the end of a file is looked at first for the last words, and at
/// most.
const FIRST_LOOK: u64 = 256 * 1024;
const LAST_LOOK: u64 = 64 * 1024 * 1024;
/// Of a file that is searched for a picture, at a time.
const STEP: u64 = 4 * 1024 * 1024;
/// A line with more than that holds no picture anybody could look at.
const LONGEST_PICTURE: u64 = 64 * 1024 * 1024;

/// What was said last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LastWords {
    /// By the person. Empty when they said nothing yet.
    pub asked: String,
    /// By Claude, as Markdown. It may be about an earlier message.
    pub said: String,
}

/// Reads the last words of both.
///
/// # Errors
///
/// When the file can't be read.
pub fn last_words(file: &Path) -> io::Result<LastWords> {
    let size = std::fs::metadata(file)?.len();
    let mut look = FIRST_LOOK;
    loop {
        // A line that has lost its beginning can't be read, and is passed over.
        let begin = size.saturating_sub(look);
        let part = read_from(file, begin, u64::MAX)?;
        let mut words = LastWords::default();
        for piece in part.pieces {
            match piece.by {
                Speaker::Person => words.asked = piece.text,
                Speaker::Claude => words.said = piece.text,
            }
        }
        let has_both = !words.asked.is_empty() && !words.said.is_empty();
        if has_both || begin == 0 || look >= LAST_LOOK {
            return Ok(words);
        }
        look *= 8;
    }
}

/// What Claude did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// The files it wrote to, each once, in the order it came to them.
    pub files: Vec<PathBuf>,
    /// How many commands it ran.
    pub commands: u32,
}

/// Reads what was done from a place in the file on.
///
/// # Errors
///
/// When the file can't be read.
pub fn done_since(file: &Path, begin: u64) -> io::Result<Done> {
    #[derive(Deserialize)]
    struct Line {
        message: Message,
    }
    #[derive(Deserialize)]
    struct Message {
        content: Vec<Value>,
    }
    let mut done = Done::default();
    lines(file, begin, |line, _| {
        let is_step = |word: &str| memmem::find(line, word.as_bytes()).is_some();
        if !is_step(r#""type":"assistant""#) || !is_step(r#""tool_use""#) {
            return true;
        }
        let Ok(line) = serde_json::from_slice::<Line>(line) else {
            return true;
        };
        for block in &line.message.content {
            if block["type"] != "tool_use" {
                continue;
            }
            let input = &block["input"];
            match block["name"].as_str() {
                Some("Edit" | "MultiEdit" | "Write" | "NotebookEdit") => {
                    let path = input["file_path"].as_str();
                    let path = path.or_else(|| input["notebook_path"].as_str());
                    if let Some(path) = path.map(PathBuf::from)
                        && !done.files.contains(&path)
                    {
                        done.files.push(path);
                    }
                }
                Some("Bash" | "PowerShell") => done.commands += 1,
                _ => {}
            }
        }
        true
    })?;
    Ok(done)
}

/// A picture as it stands in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Such as `image/png`.
    pub kind: String,
    /// Its bytes in Base64.
    pub data: String,
}

/// The picture that the conversation calls `[Image #number]`. Numbers can come
/// again, so it is the last one of that name.
///
/// # Errors
///
/// When the file can't be read.
pub fn picture(file: &Path, number: u32) -> io::Result<Option<Picture>> {
    /// It stands behind the pictures of a message. Where a text holds these words,
    /// their quotes have a stroke before them.
    const NUMBERS: &[u8] = br#""imagePasteIds":["#;
    let mut file = File::open(file)?;
    let size = file.metadata()?.len();
    let mut end = size;
    let mut bytes = Vec::new();
    while end > 0 {
        let begin = end.saturating_sub(STEP);
        // Words that lie across the edge are found from the other side.
        let more = (end + NUMBERS.len() as u64 + 400).min(size);
        read_part(&mut file, begin..more, &mut bytes)?;
        for at in memmem::rfind_iter(&bytes, NUMBERS) {
            let place = begin + at as u64;
            if place >= end {
                continue;
            }
            let list = &bytes[at + NUMBERS.len()..];
            let list = &list[..memchr(b']', list).unwrap_or(0)];
            let has = list
                .split(|byte| *byte == b',')
                .any(|id| id.trim_ascii() == number.to_string().as_bytes());
            if has && let Some(found) = picture_in(&line_around(&mut file, place)?, number) {
                return Ok(Some(found));
            }
        }
        end = begin;
    }
    Ok(None)
}

fn read_part(file: &mut File, part: std::ops::Range<u64>, into: &mut Vec<u8>) -> io::Result<()> {
    into.clear();
    file.seek(SeekFrom::Start(part.start))?;
    file.take(part.end - part.start).read_to_end(into)?;
    Ok(())
}

/// The whole line around a place. Nothing when it is too long.
fn line_around(file: &mut File, place: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut begin = place;
    loop {
        let from = begin.saturating_sub(STEP);
        read_part(file, from..begin, &mut bytes)?;
        if let Some(at) = memrchr(b'\n', &bytes) {
            begin = from + at as u64 + 1;
            break;
        }
        begin = from;
        if begin == 0 {
            break;
        }
        if place - begin > LONGEST_PICTURE {
            return Ok(Vec::new());
        }
    }
    read_part(file, begin..place + LONGEST_PICTURE, &mut bytes)?;
    let end = memchr(b'\n', &bytes).unwrap_or(bytes.len());
    bytes.truncate(end);
    Ok(bytes)
}

fn picture_in(line: &[u8], number: u32) -> Option<Picture> {
    let line: Value = serde_json::from_slice(line).ok()?;
    // What was typed while Claude worked is kept in another way.
    let said = [
        (&line["imagePasteIds"], &line["message"]["content"]),
        (
            &line["attachment"]["imagePasteIds"],
            &line["attachment"]["prompt"],
        ),
    ];
    said.into_iter().find_map(|(numbers, content)| {
        let mut numbers = numbers.as_array()?.iter();
        let at = numbers.position(|id| id.as_u64() == Some(u64::from(number)))?;
        let pictures = content.as_array()?.iter();
        let mut pictures = pictures.filter(|block| block["type"] == "image");
        let source = &pictures.nth(at)?["source"];
        let kind = source["media_type"].as_str()?;
        let data = source["data"].as_str()?;
        let is_known = matches!(
            kind,
            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
        );
        let is_data = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=');
        (is_known && data.bytes().all(is_data)).then(|| Picture {
            kind: kind.to_owned(),
            data: data.to_owned(),
        })
    })
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use tempfile::NamedTempFile;

    use super::*;

    fn file(text: &str) -> NamedTempFile {
        let file = tempfile::NamedTempFile::new().expect("a file");
        std::fs::write(file.path(), text).expect("written");
        file
    }

    fn said(who: &str, text: &str) -> String {
        format!(r#"{{"type":"{who}","message":{{"content":[{{"type":"text","text":"{text}"}}]}}}}"#)
            + "\n"
    }

    fn step(name: &str, input: &str) -> String {
        format!(
            r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","name":"{name}","input":{input}}}]}}}}"#
        ) + "\n"
    }

    fn sent(numbers: &str, pictures: &[&str]) -> String {
        let mut line = String::from(
            r#"{"type":"user","message":{"content":[{"type":"text","text":"[Image #1] \"imagePasteIds\":[9] ما هذا؟"}"#,
        );
        for data in pictures {
            write!(line, r#",{{"type":"image","source":{{"type":"base64","media_type":"image/png","data":"{data}"}}}}"#).expect("written");
        }
        line + &format!("]}},\"imagePasteIds\":[{numbers}]}}\n")
    }

    #[test]
    fn the_last_words_of_both_are_found() {
        let talk = said("user", "أول") + &said("assistant", "جواب") + &said("user", "ثانٍ");
        let words = last_words(file(&talk).path()).expect("read");
        assert_eq!((&*words.asked, &*words.said), ("ثانٍ", "جواب"));
        // Far behind what tools wrote.
        let noise = r#"{"type":"progress"}"#.repeat(20_000) + "\n";
        let words = last_words(file(&(talk + &noise.repeat(3))).path()).expect("read");
        assert_eq!((&*words.asked, &*words.said), ("ثانٍ", "جواب"));
        let none = last_words(file("").path()).expect("read");
        assert_eq!(none, LastWords::default());
    }

    #[test]
    fn what_was_done_since_a_moment_is_counted() {
        let before = step("Write", r#"{"file_path":"/a/old"}"#);
        let after = step("Edit", r#"{"file_path":"/a/one"}"#)
            + &step("Bash", r#"{"command":"ls"}"#)
            + &step("Edit", r#"{"file_path":"/a/one"}"#)
            + &step("Write", r#"{"file_path":"/a/two"}"#)
            + &step("Read", r#"{"file_path":"/a/three"}"#)
            + "{broken\n";
        let file = file(&(before.clone() + &after));
        let done = done_since(file.path(), before.len() as u64).expect("read");
        assert_eq!(done.files, [Path::new("/a/one"), Path::new("/a/two")]);
        assert_eq!(done.commands, 1);
        // In the middle of a line it begins with the next one.
        let done = done_since(file.path(), 3).expect("read");
        assert_eq!(done.files.len(), 2);
    }

    #[test]
    fn a_picture_is_found_by_its_number() {
        let long = "QUJD".repeat(1_500_000);
        let talk = sent("1", &["T2xk"])
            + &sent("1,2", &["Rmlyc3Q=", &long])
            + &said("assistant", "ok")
            + &sent("12", &["VHdlbHZl"]);
        let file = file(&talk);
        let data = |number| {
            let found = picture(file.path(), number).expect("read");
            found.map(|picture| picture.data)
        };
        // The newest of that name.
        assert_eq!(data(1).as_deref(), Some("Rmlyc3Q="));
        assert_eq!(data(2), Some(long));
        assert_eq!(data(12).as_deref(), Some("VHdlbHZl"));
        assert_eq!(data(9), None);
        assert_eq!(data(3), None);
    }

    #[test]
    fn what_is_no_picture_is_not_handed_out() {
        let page = sent("1", &["PHNjcmlwdD4="]).replace("image/png", "text/html");
        assert_eq!(picture(file(&page).path(), 1).expect("read"), None);
        let other = sent("1", &["a'b"]);
        assert_eq!(picture(file(&other).path(), 1).expect("read"), None);
    }
}
