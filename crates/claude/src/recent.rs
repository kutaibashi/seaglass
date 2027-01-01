//! The end of a conversation: what was said last, what Claude did since a moment,
//! and the pictures the person sent.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use memchr::{memchr, memmem, memrchr};
use serde::Deserialize;
use serde_json::Value;

use crate::conversation::{Event, Line as Told, Speaker, lines, read_from};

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

/// What kind of thing Claude does with a tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Runs a command.
    Command,
    /// Writes to a file.
    Change,
    /// Reads a file.
    Read,
    /// Looks for something in files.
    Search,
    /// Reads a page on the web.
    Page,
    /// Looks for something on the web.
    LookUp,
    /// Lets another agent do it.
    Helper,
    /// Asks the person.
    Question,
    /// Shows its plan and wants to begin.
    Plan,
    /// Looks at a picture.
    Look,
    /// Makes a picture.
    Draw,
    /// Anything else.
    Tool,
}

/// One use of a tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// What kind it is.
    pub deed: Deed,
    /// With what: a command, the name of a file, a question.
    pub about: String,
    /// What it says a command is for. Mostly empty.
    pub purpose: String,
}

impl Step {
    /// Nothing for tools with which Claude only keeps order for itself.
    pub(crate) fn read(tool: &Value) -> Option<Self> {
        let input = &tool["input"];
        let word = |name: &str| input[name].as_str().unwrap_or_default().trim().to_owned();
        let file = |name: &str| {
            let path = word(name);
            let end = path.rsplit(['/', '\\']).next();
            end.unwrap_or_default().to_owned()
        };
        let name = tool["name"].as_str()?;
        let mut purpose = String::new();
        let (deed, about) = match name {
            "Bash" | "PowerShell" => {
                purpose = word("description");
                (Deed::Command, word("command"))
            }
            "Edit" | "MultiEdit" | "Write" => (Deed::Change, file("file_path")),
            "NotebookEdit" => (Deed::Change, file("notebook_path")),
            "Read" => (Deed::Read, file("file_path")),
            "Grep" | "Glob" => (Deed::Search, word("pattern")),
            "WebFetch" => {
                let address = word("url");
                let host = address.split("://").last().unwrap_or_default();
                let host = host.split('/').next().unwrap_or_default();
                (Deed::Page, host.to_owned())
            }
            "WebSearch" => (Deed::LookUp, word("query")),
            "Agent" | "Task" => (Deed::Helper, word("description")),
            "AskUserQuestion" => {
                let question = input["questions"][0]["question"].as_str();
                (Deed::Question, question?.trim().to_owned())
            }
            "ExitPlanMode" => return Some(Self::of(Deed::Plan, String::new(), purpose)),
            _ if name.starts_with("mcp__") => {
                let tool = name.rsplit("__").next().unwrap_or(name);
                (Deed::Tool, tool.replace('_', " "))
            }
            "Skill" => (Deed::Tool, word("skill")),
            _ => return None,
        };
        (!about.is_empty()).then(|| Self::of(deed, about, purpose))
    }

    fn of(deed: Deed, about: String, purpose: String) -> Self {
        Self {
            deed,
            about,
            purpose,
        }
    }
}

/// What a conversation has come to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Latest {
    /// What was said last.
    pub words: String,
    /// The person said it, not Claude.
    pub by_person: bool,
    /// What Claude began after that, the last of it.
    pub step: Option<Step>,
    /// The first step without a result. If Claude waits for the person, it is
    /// about this one.
    pub open: Option<Step>,
}

/// Reads the last thing in a conversation. It is all there while Claude still
/// waits for an answer.
///
/// # Errors
///
/// When the file can't be read.
pub fn latest(file: &Path) -> io::Result<Latest> {
    let size = std::fs::metadata(file)?.len();
    let mut look = FIRST_LOOK;
    loop {
        let begin = size.saturating_sub(look);
        let mut latest = Latest::default();
        let mut open: Vec<(String, Option<Step>)> = Vec::new();
        lines(file, begin, |line, _| {
            let Some(told) = Told::read(line) else {
                return true;
            };
            for event in told.events() {
                if let Event::Said(piece) = event {
                    latest.by_person = piece.by == Speaker::Person;
                    latest.words = piece.text;
                    latest.step = None;
                    if latest.by_person {
                        open.clear();
                    }
                }
            }
            if !told.is_aside() && memmem::find(line, br#""tool_use"#).is_some() {
                let line: Value = serde_json::from_slice(line).unwrap_or_default();
                for block in line["message"]["content"].as_array().into_iter().flatten() {
                    if let Some(id) = block["tool_use_id"].as_str() {
                        open.retain(|(known, _)| known != id);
                    } else if block["type"] == "tool_use" {
                        let id = block["id"].as_str().unwrap_or_default();
                        let step = Step::read(block);
                        latest.step = step.clone().or(latest.step.take());
                        open.push((id.to_owned(), step));
                    }
                }
            }
            true
        })?;
        latest.open = open.into_iter().next().and_then(|(_, step)| step);
        let is_known = !latest.words.is_empty() || latest.step.is_some();
        if is_known || begin == 0 || look >= LAST_LOOK {
            return Ok(latest);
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

    fn begun(id: &str, name: &str, input: &str) -> String {
        step(name, input).replace(r#""tool_use","#, &format!(r#""tool_use","id":"{id}","#))
    }

    fn result(id: &str) -> String {
        format!(
            r#"{{"type":"user","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}","content":"ok"}}]}}}}"#
        ) + "\n"
    }

    #[test]
    fn the_latest_thing_is_what_was_said_or_begun() {
        let of = |text: &str| latest(file(text).path()).expect("read");
        let about = |step: Option<Step>| step.map(|step| (step.deed, step.about));
        assert_eq!(of(""), Latest::default());
        let mut talk = said("user", "أصلح القائمة");
        assert!(of(&talk).by_person);
        talk += &said("assistant", "أبدأ الآن.");
        talk += &begun("a", "Read", r#"{"file_path":"/x/Side bar.qml"}"#);
        let now = of(&talk);
        assert_eq!((&*now.words, now.by_person), ("أبدأ الآن.", false));
        assert_eq!(about(now.step), Some((Deed::Read, "Side bar.qml".into())));
        assert_eq!(about(now.open), Some((Deed::Read, "Side bar.qml".into())));
        // Two at once: the first one without a result is the one it asks about.
        talk += &result("a");
        talk += &begun(
            "b",
            "Bash",
            r#"{"command":"npm test","description":"Run the tests"}"#,
        );
        talk += &begun("c", "Edit", r#"{"file_path":"/x/a.ts"}"#);
        let now = of(&talk);
        assert_eq!(about(now.step), Some((Deed::Change, "a.ts".into())));
        let open = now.open.expect("a step");
        assert_eq!(
            (&*open.about, &*open.purpose),
            ("npm test", "Run the tests")
        );
        talk += &(result("b") + &result("c") + &said("assistant", "تم."));
        let now = of(&talk);
        assert_eq!((&*now.words, now.step, now.open), ("تم.", None, None));
    }

    #[test]
    fn each_tool_has_its_words() {
        let of = |name: &str, input: &str| {
            let now = latest(file(&begun("a", name, input)).path()).expect("read");
            now.step.map(|step| (step.deed, step.about))
        };
        let is = |deed, about: &str| Some((deed, about.to_owned()));
        assert_eq!(
            of("Write", r#"{"file_path":"C:\\a\\b.ts"}"#),
            is(Deed::Change, "b.ts")
        );
        assert_eq!(of("Grep", r#"{"pattern":"row"}"#), is(Deed::Search, "row"));
        assert_eq!(
            of("WebFetch", r#"{"url":"https://a.org/b/c"}"#),
            is(Deed::Page, "a.org")
        );
        assert_eq!(of("WebSearch", r#"{"query":"q"}"#), is(Deed::LookUp, "q"));
        assert_eq!(
            of("Agent", r#"{"description":"Read it"}"#),
            is(Deed::Helper, "Read it")
        );
        assert_eq!(
            of(
                "AskUserQuestion",
                r#"{"questions":[{"question":"أي لون؟"}]}"#
            ),
            is(Deed::Question, "أي لون؟")
        );
        assert_eq!(of("ExitPlanMode", "{}"), is(Deed::Plan, ""));
        assert_eq!(
            of("mcp__some_server__take_picture", "{}"),
            is(Deed::Tool, "take picture")
        );
        // Its own lists say nothing to anybody else.
        assert_eq!(of("TodoWrite", r#"{"todos":[]}"#), None);
        // Another agent's steps are not those of this conversation.
        let aside = begun("a", "Read", r#"{"file_path":"/x"}"#).replace(
            r#"{"type":"assistant","#,
            r#"{"type":"assistant","isSidechain":true,"#,
        );
        assert_eq!(
            latest(file(&aside).path()).expect("read"),
            Latest::default()
        );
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
