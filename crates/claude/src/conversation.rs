//! What was said in saved conversations. They are only read.

use std::borrow::Cow;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use memchr::{memchr, memmem};
use serde::Deserialize;

use crate::running::is_safe;

/// A longer line holds pictures or the output of tools.
const LONGEST: usize = 8 * 1024 * 1024;
/// How much of the end of a file is looked at first for replies, and at most.
const FIRST_LOOK: u64 = 1024 * 1024;
const LAST_LOOK: u64 = 256 * 1024 * 1024;

/// Who said something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaker {
    /// The person.
    Person,
    /// Claude.
    Claude,
}

/// One thing that was said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Who said it.
    pub by: Speaker,
    /// When, in seconds since 1970. 0 when that is not known.
    pub at: i64,
    /// The words.
    pub text: String,
}

/// What a part of a conversation's file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    /// What was said, in order.
    pub pieces: Vec<Piece>,
    /// The folder it began in.
    pub folder: Option<PathBuf>,
    /// What it is about, by its last word on that.
    pub title: Option<String>,
    /// Where to go on reading.
    pub read: u64,
}

/// A reply of Claude to one message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    /// Where its message ends in the file. No other reply has the same place.
    pub place: u64,
    /// The message.
    pub question: String,
    /// When the last of it was said, in seconds since 1970.
    pub at: i64,
    /// What Claude said after its last step, as Markdown.
    pub text: String,
}

/// A conversation on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// Its name, safe to put into a command.
    pub id: String,
    /// Its file.
    pub file: PathBuf,
    /// How long the file is.
    pub size: u64,
    /// When it last changed, in seconds since 1970.
    pub changed: i64,
}

/// Reads a conversation from a place in its file on, about `most` bytes of it
/// and at least one line. Only whole lines count; a line Claude Code is still
/// writing is left for the next time. At the end, `read` stays where it was.
///
/// # Errors
///
/// When the file can't be read.
pub fn read_from(file: &Path, begin: u64, most: u64) -> io::Result<Part> {
    let mut part = Part {
        read: begin,
        ..Part::default()
    };
    let mut title = None;
    let end = begin.saturating_add(most);
    part.read = lines(file, begin, |line, after| {
        if let Some(line) = Line::read(line) {
            if part.folder.is_none() {
                part.folder = line.folder();
            }
            for event in line.events() {
                match event {
                    Event::Said(piece) => part.pieces.push(piece),
                    Event::Title(text) => title = Some(text),
                    Event::Step => {}
                }
            }
        }
        after < end
    })?;
    part.title = title;
    Ok(part)
}

/// What the person wrote first in a conversation.
///
/// # Errors
///
/// When the file can't be read.
pub fn first_message(file: &Path) -> io::Result<Option<String>> {
    /// It stands near the beginning.
    const MOST: u64 = 4 * 1024 * 1024;
    let mut first = None;
    lines(file, 0, |line, after| {
        let events = Line::read(line).map_or_else(Vec::new, |line| line.events());
        first = events.into_iter().find_map(|event| match event {
            Event::Said(piece) if piece.by == Speaker::Person => Some(piece.text),
            _ => None,
        });
        first.is_none() && after < MOST
    })?;
    Ok(first)
}

/// The last replies, the newest first. Only as much of the file is read as they need.
///
/// # Errors
///
/// When the file can't be read.
pub fn replies(file: &Path, most: usize) -> io::Result<Vec<Reply>> {
    let size = std::fs::metadata(file)?.len();
    let mut look = FIRST_LOOK;
    loop {
        let begin = size.saturating_sub(look);
        let mut turns = vec![Turn::default()];
        let mut whole = begin == 0;
        lines(file, begin, |line, after| {
            // The first line of a part has most likely lost its beginning.
            if !std::mem::replace(&mut whole, true) {
                return true;
            }
            for event in Line::read(line).iter().flat_map(Line::events) {
                match event {
                    Event::Said(piece) if piece.by == Speaker::Person => turns.push(Turn {
                        place: after,
                        question: piece.text,
                        ..Turn::default()
                    }),
                    Event::Said(piece) => {
                        if let Some(turn) = turns.last_mut() {
                            turn.say(piece);
                        }
                    }
                    Event::Step => {
                        if let Some(turn) = turns.last_mut() {
                            turn.stepped = true;
                        }
                    }
                    Event::Title(_) => {}
                }
            }
            true
        })?;
        let all = begin == 0 || look >= LAST_LOOK;
        if !all {
            // Its message stands further up.
            turns.remove(0);
        }
        let mut replies: Vec<_> = turns.into_iter().filter_map(Turn::reply).collect();
        if all || replies.len() >= most {
            replies.reverse();
            replies.truncate(most);
            return Ok(replies);
        }
        look *= 4;
    }
}

/// A message of the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// Where it ends in the file, as in [`Reply`].
    pub place: u64,
    /// When, in seconds since 1970. 0 when that is not known.
    pub at: i64,
    /// The words.
    pub text: String,
}

/// Everything the person said in a conversation, the oldest first.
///
/// # Errors
///
/// When the file can't be read.
pub fn messages(file: &Path) -> io::Result<Vec<Message>> {
    let mut found = Vec::new();
    lines(file, 0, |line, after| {
        for event in Line::read(line).iter().flat_map(Line::events) {
            if let Event::Said(piece) = event
                && piece.by == Speaker::Person
            {
                found.push(Message {
                    place: after,
                    at: piece.at,
                    text: piece.text,
                });
            }
        }
        true
    })?;
    Ok(found)
}

/// A message and what followed it.
#[derive(Default)]
struct Turn {
    place: u64,
    question: String,
    at: i64,
    last: Vec<String>,
    /// Claude did something since it last spoke.
    stepped: bool,
}

impl Turn {
    fn say(&mut self, piece: Piece) {
        if std::mem::take(&mut self.stepped) {
            self.last.clear();
        }
        self.at = piece.at;
        self.last.push(piece.text);
    }

    fn reply(self) -> Option<Reply> {
        (!self.last.is_empty()).then(|| Reply {
            place: self.place,
            question: self.question,
            at: self.at,
            text: self.last.join("\n\n"),
        })
    }
}

/// The accounts of Claude Code on this computer that have conversations.
#[must_use]
pub fn accounts(home: &Path) -> Vec<PathBuf> {
    let mut accounts: Vec<_> = std::fs::read_dir(home)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name == ".claude" || name.starts_with(".claude-")
        })
        .map(|entry| entry.path())
        .filter(|account| account.join("projects").is_dir())
        .collect();
    accounts.sort_unstable();
    accounts
}

/// The conversations of an account, without those of its helpers.
#[must_use]
pub fn conversations(account: &Path) -> Vec<Saved> {
    let list = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
    list(&account.join("projects"))
        .flat_map(|project| list(&project.path()))
        .filter_map(|entry| {
            let file = entry.path();
            let id = file.file_name()?.to_str()?.strip_suffix(".jsonl")?;
            let id = is_safe(id).then(|| id.to_owned())?;
            let facts = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
            let changed = facts.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
            Some(Saved {
                id,
                file,
                size: facts.len(),
                changed: i64::try_from(changed.as_secs()).ok()?,
            })
        })
        .collect()
}

/// When a conversation began, in seconds since 1970.
#[must_use]
pub fn began(file: &Path) -> Option<i64> {
    /// Before the first message there are only a few lines about other things.
    const MOST: usize = 200;
    #[derive(Deserialize)]
    struct Time {
        timestamp: Option<String>,
    }
    let mut time = None;
    let mut read = 0;
    let look = |line: &[u8], _| {
        let told = serde_json::from_slice::<Time>(line).ok();
        time = told.and_then(|told| seconds(&told.timestamp?));
        read += 1;
        time.is_none() && read < MOST
    };
    lines(file, 0, look).ok()?;
    time
}

/// Hands over whole lines from a place on, each with the place after it, until
/// told to stop. Gives the place after the last one. Lines that are too long
/// are passed over without being held.
pub(crate) fn lines(
    file: &Path,
    begin: u64,
    take: impl FnMut(&[u8], u64) -> bool,
) -> io::Result<u64> {
    let mut file = BufReader::with_capacity(256 * 1024, File::open(file)?);
    file.seek(SeekFrom::Start(begin))?;
    lines_in(file, begin, take)
}

/// The same with what stands at that place, wherever it comes from.
///
/// # Errors
///
/// When it can't be read.
pub fn lines_in(
    mut file: impl BufRead,
    begin: u64,
    mut take: impl FnMut(&[u8], u64) -> bool,
) -> io::Result<u64> {
    let mut line = Vec::new();
    let mut length = 0;
    let mut after = begin;
    loop {
        let bytes = file.fill_buf()?;
        if bytes.is_empty() {
            return Ok(after);
        }
        let end = memchr(b'\n', bytes);
        let part = &bytes[..end.unwrap_or(bytes.len())];
        length += part.len();
        if length <= LONGEST {
            line.extend_from_slice(part);
        }
        let used = end.map_or(bytes.len(), |end| end + 1);
        file.consume(used);
        if end.is_none() {
            continue;
        }
        after += length as u64 + 1;
        let whole: &[u8] = if length <= LONGEST { &line } else { &[] };
        if !take(whole, after) {
            return Ok(after);
        }
        line.clear();
        length = 0;
    }
}

/// What one line tells.
pub(crate) enum Event {
    Said(Piece),
    /// Claude used a tool.
    Step,
    Title(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Line<'a> {
    #[serde(rename = "type", borrow)]
    kind: Cow<'a, str>,
    timestamp: Option<String>,
    cwd: Option<PathBuf>,
    ai_title: Option<String>,
    is_meta: Option<bool>,
    is_compact_summary: Option<bool>,
    is_sidechain: Option<bool>,
    origin: Option<Origin>,
    message: Option<Words>,
    attachment: Option<Attachment>,
}

#[derive(Deserialize)]
struct Origin {
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Words {
    content: Content,
}

/// Something typed while Claude worked is kept as one of these.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attachment {
    #[serde(rename = "type")]
    kind: String,
    prompt: Option<Content>,
    origin: Option<Origin>,
    is_meta: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

impl<'a> Line<'a> {
    pub(crate) fn read(line: &'a [u8]) -> Option<Self> {
        // Most lines, and by far the longest, hold something else.
        const WANTED: [&str; 4] = [
            r#""type":"user""#,
            r#""type":"assistant""#,
            r#""ai-title""#,
            r#""queued_command""#,
        ];
        let has = |word: &&str| memmem::find(line, word.as_bytes()).is_some();
        if !WANTED.iter().any(has) {
            return None;
        }
        serde_json::from_slice(line).ok()
    }

    pub(crate) fn folder(&self) -> Option<PathBuf> {
        self.cwd.clone().filter(|folder| folder.is_absolute())
    }

    /// It belongs to another agent.
    pub(crate) fn is_aside(&self) -> bool {
        self.is_sidechain == Some(true)
    }

    /// All words of a message and when it came, whatever they look like.
    pub(crate) fn handed(&self) -> Option<(i64, String)> {
        let is_own = self.is_meta == Some(true) || self.is_compact_summary == Some(true);
        if self.kind != "user" || is_own {
            return None;
        }
        let text = match &self.message.as_ref()?.content {
            Content::Text(text) => text.clone(),
            Content::Blocks(blocks) if blocks.iter().any(|block| block.kind == "tool_result") => {
                return None;
            }
            Content::Blocks(blocks) => {
                let texts = blocks.iter().filter_map(|block| block.text.as_deref());
                texts.collect::<Vec<_>>().join("\n\n")
            }
        };
        let at = self.timestamp.as_deref().and_then(seconds);
        Some((at.unwrap_or_default(), text))
    }

    pub(crate) fn events(&self) -> Vec<Event> {
        let at = self.timestamp.as_deref().and_then(seconds);
        let said = |by, text| {
            Event::Said(Piece {
                by,
                at: at.unwrap_or_default(),
                text,
            })
        };
        let by_person = |origin: &Option<Origin>, meta: Option<bool>| {
            let kind = origin.as_ref().and_then(|origin| origin.kind.as_deref());
            meta != Some(true) && kind.is_none_or(|kind| kind == "human")
        };
        if self.is_aside() || self.is_compact_summary == Some(true) {
            return Vec::new();
        }
        match &*self.kind {
            "ai-title" => {
                let title = self.ai_title.iter().filter(|title| !title.is_empty());
                title.cloned().map(Event::Title).collect()
            }
            "user" if by_person(&self.origin, self.is_meta) => {
                let content = self.message.as_ref().map(|message| &message.content);
                let text = content.and_then(typed);
                text.map(|text| said(Speaker::Person, text))
                    .into_iter()
                    .collect()
            }
            "attachment" => {
                let queued = self.attachment.iter().filter(|attachment| {
                    // Unlike a message, it always says where it came from.
                    attachment.kind == "queued_command"
                        && attachment.origin.is_some()
                        && by_person(&attachment.origin, attachment.is_meta)
                });
                queued
                    .filter_map(|attachment| typed(attachment.prompt.as_ref()?))
                    .map(|text| said(Speaker::Person, text))
                    .collect()
            }
            "assistant" => match self.message.as_ref().map(|message| &message.content) {
                Some(Content::Text(text)) => vec![said(Speaker::Claude, text.clone())],
                Some(Content::Blocks(blocks)) => blocks
                    .iter()
                    .filter_map(|block| match (&*block.kind, &block.text) {
                        ("text", Some(text)) if !text.trim().is_empty() => {
                            Some(said(Speaker::Claude, text.trim().to_owned()))
                        }
                        ("tool_use" | "server_tool_use", _) => Some(Event::Step),
                        _ => None,
                    })
                    .collect(),
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }
}

/// What a person typed, without what Claude Code put around it.
fn typed(content: &Content) -> Option<String> {
    let blocks = match content {
        Content::Text(text) => vec![&**text],
        // The results of tools come under the name of the person.
        Content::Blocks(blocks) if blocks.iter().any(|block| block.kind == "tool_result") => {
            return None;
        }
        Content::Blocks(blocks) => blocks
            .iter()
            .filter_map(|block| block.text.as_deref())
            .collect(),
    };
    let own: Vec<_> = blocks
        .into_iter()
        .map(str::trim)
        .filter(|text| {
            !text.is_empty() && !text.starts_with('<') && !text.starts_with("[Request interrupted")
        })
        .collect();
    (!own.is_empty()).then(|| own.join("\n\n"))
}

/// Seconds since 1970 of a time like `2026-12-29T00:59:30.250Z`.
#[must_use]
pub fn seconds(time: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| -> Option<i64> { time.get(range)?.parse().ok() };
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !time.ends_with('Z') {
        return None;
    }
    // Years that begin in March have the leap day at their end.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day - 1;
    Some((days - 719_468) * 86_400 + hour * 3600 + minute * 60 + second)
}

/// The same in milliseconds.
#[must_use]
pub fn millis(time: &str) -> Option<i64> {
    let part = time.get(20..).unwrap_or_default();
    let digits = part.bytes().take_while(u8::is_ascii_digit).take(3);
    let (mut part, mut worth) = (0, 100);
    for digit in digits {
        part += i64::from(digit - b'0') * worth;
        worth /= 10;
    }
    Some(seconds(time)? * 1000 + part)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use serde_json::json;
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn a_conversation_began_with_its_first_time() {
        let folder = TempDir::new().expect("a folder");
        let file = folder.path().join("x.jsonl");
        let later = AT.replace(":30.", ":40.");
        let text = format!(
            "{{\"type\":\"mode\"}}\nno json\n{}\n{{\"timestamp\":\"{later}\"}}\n",
            person("one")
        );
        std::fs::write(&file, text).expect("written");
        assert_eq!(began(&file), Some(SECONDS));
        std::fs::write(&file, "{}\n").expect("written");
        assert_eq!(began(&file), None);
        assert_eq!(began(&folder.path().join("gone")), None);
    }

    const AT: &str = "2026-12-29T00:59:30.250Z";
    const SECONDS: i64 = 1_798_505_970;
    const ALL: u64 = u64::MAX;

    fn person(text: &str) -> serde_json::Value {
        json!({"type": "user", "timestamp": AT, "cwd": "/home/me/موقعي",
            "message": {"role": "user", "content": text}})
    }

    fn claude(kind: &str, text: &str) -> serde_json::Value {
        let block = match kind {
            "tool_use" => json!({"type": kind, "id": "t", "name": "Bash", "input": {"text": text}}),
            "thinking" => json!({"type": kind, "thinking": text}),
            _ => json!({"type": kind, "text": text}),
        };
        json!({"type": "assistant", "timestamp": AT, "cwd": "/home/me/موقعي",
            "message": {"role": "assistant", "content": [block]}})
    }

    fn result(text: &str) -> serde_json::Value {
        json!({"type": "user", "timestamp": AT, "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "t", "content": text},
            {"type": "tool_result", "tool_use_id": "t", "content": [{"type": "text", "text": text}]}]}})
    }

    fn with(
        mut line: serde_json::Value,
        name: &str,
        value: serde_json::Value,
    ) -> serde_json::Value {
        line[name] = value;
        line
    }

    fn saved(lines: &[serde_json::Value]) -> (TempDir, PathBuf) {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("a.jsonl");
        let text = lines.iter().fold(String::new(), |mut text, line| {
            writeln!(text, "{line}").expect("written");
            text
        });
        std::fs::write(&file, text).expect("written");
        (folder, file)
    }

    fn texts(part: &Part) -> Vec<&str> {
        part.pieces.iter().map(|piece| &*piece.text).collect()
    }

    #[test]
    fn only_what_was_said_is_read() {
        let queued = |kind: &str, text: &str| {
            json!({"type": "attachment", "timestamp": AT, "attachment":
                {"type": "queued_command", "prompt": text, "origin": {"kind": kind}}})
        };
        let (_folder, file) = saved(&[
            json!({"type": "mode", "mode": "normal"}),
            with(person("meta"), "isMeta", json!(true)),
            person("أصلح الملف"),
            claude("thinking", "hidden"),
            claude("text", "سأقرأ الملف."),
            claude("tool_use", "ls"),
            result("a tool said \"type\":\"text\""),
            queued("human", "ولا تنس الاختبار"),
            queued("task-notification", "a helper ended"),
            claude("text", "تم."),
            person("<command-name>/clear</command-name>"),
            person("[Request interrupted by user]"),
            with(person("summary"), "isCompactSummary", json!(true)),
            with(claude("text", "a helper"), "isSidechain", json!(true)),
            with(
                person("a helper ended"),
                "origin",
                json!({"kind": "task-notification"}),
            ),
            json!({"type": "ai-title", "aiTitle": "old"}),
            json!({"type": "ai-title", "aiTitle": "إصلاح الملف"}),
            json!({"type": "user", "timestamp": "nonsense", "message": {"role": "user",
                "content": [{"type": "image"}, {"type": "text", "text": "ما هذا؟"}]}}),
        ]);
        let part = read_from(&file, 0, ALL).expect("read");
        assert_eq!(
            texts(&part),
            [
                "أصلح الملف",
                "سأقرأ الملف.",
                "ولا تنس الاختبار",
                "تم.",
                "ما هذا؟"
            ]
        );
        let by = |index: usize| part.pieces[index].by;
        assert_eq!(
            (by(0), by(1), by(2)),
            (Speaker::Person, Speaker::Claude, Speaker::Person)
        );
        assert_eq!((part.pieces[0].at, part.pieces[4].at), (SECONDS, 0));
        // It means nothing on Windows.
        let folder = cfg!(unix).then_some(Path::new("/home/me/موقعي"));
        assert_eq!(part.folder.as_deref(), folder);
        assert_eq!(part.title.as_deref(), Some("إصلاح الملف"));
        assert_eq!(part.read, std::fs::metadata(&file).expect("there").len());
    }

    #[test]
    fn a_line_being_written_is_read_the_next_time() {
        let (_folder, file) = saved(&[person("one")]);
        let whole = std::fs::read_to_string(&file).expect("read");
        let second = format!("{}\n", claude("text", "two"));
        std::fs::write(&file, format!("{whole}{}", &second[..40])).expect("written");
        let part = read_from(&file, 0, ALL).expect("read");
        assert_eq!(texts(&part), ["one"]);
        assert_eq!(part.read, whole.len() as u64);
        std::fs::write(&file, format!("{whole}{second}")).expect("written");
        let part = read_from(&file, part.read, ALL).expect("read");
        assert_eq!(texts(&part), ["two"]);
        assert_eq!(
            read_from(&file, part.read, ALL).expect("read").read,
            part.read
        );
    }

    #[test]
    fn a_long_file_is_read_in_parts() {
        let lines: Vec<_> = (0..20).map(|n| person(&format!("{n}"))).collect();
        let (_folder, file) = saved(&lines);
        let mut place = 0;
        let mut found = Vec::new();
        for _ in 0..30 {
            let part = read_from(&file, place, 300).expect("read");
            assert!(part.pieces.len() <= 3, "{}", part.pieces.len());
            found.extend(part.pieces.into_iter().map(|piece| piece.text));
            place = part.read;
        }
        let expected: Vec<_> = (0..20).map(|n| n.to_string()).collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn knows_the_time() {
        assert_eq!(seconds(AT), Some(SECONDS));
        assert_eq!(seconds("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(seconds("2028-02-29T12:00:00Z"), Some(1_835_438_400));
        assert_eq!(seconds("2026-13-01T00:00:00Z"), None);
        assert_eq!(seconds("today"), None);
        let parts = [(".250Z", 250), (".5Z", 500), (".037506935Z", 37), ("Z", 0)];
        for (part, wanted) in parts {
            let time = format!("1970-01-01T00:00:01{part}");
            assert_eq!(millis(&time), Some(1000 + wanted));
        }
    }

    #[test]
    fn broken_and_huge_lines_cost_only_themselves() {
        let (_folder, file) = saved(&[person("one"), claude("text", "two")]);
        let whole = std::fs::read_to_string(&file).expect("read");
        let huge = person(&"x".repeat(9 * 1024 * 1024));
        let broken = r#"{"type":"user","message":{"content":"cut"#;
        std::fs::write(&file, format!("{broken}\n[1]\n{huge}\n\u{0}\n{whole}")).expect("written");
        assert_eq!(
            texts(&read_from(&file, 0, ALL).expect("read")),
            ["one", "two"]
        );
        assert!(read_from(Path::new("/nothing/here"), 0, ALL).is_err());
    }

    #[test]
    fn a_reply_is_what_follows_the_last_step() {
        let (_folder, file) = saved(&[
            person("first"),
            claude("text", "answer"),
            person("second"),
            claude("text", "let me look"),
            claude("tool_use", "ls"),
            result("out"),
            claude("text", "still looking"),
            claude("tool_use", "ls"),
            result("out"),
            claude("text", "# Done"),
            claude("text", "All good."),
            person("third"),
            claude("text", "a moment"),
            claude("tool_use", "ls"),
        ]);
        let replies = replies(&file, 10).expect("read");
        let said: Vec<_> = replies
            .iter()
            .map(|reply| (&*reply.question, &*reply.text))
            .collect();
        // While Claude works, its last note is all there is.
        let expected = [
            ("third", "a moment"),
            ("second", "# Done\n\nAll good."),
            ("first", "answer"),
        ];
        assert_eq!(said, expected);
        assert_eq!(replies[1].at, SECONDS);
        let places: Vec<_> = replies.iter().map(|reply| reply.place).collect();
        assert!(places.is_sorted_by(|one, next| one > next), "{places:?}");
        assert_eq!(super::replies(&file, 2).expect("read").len(), 2);
    }

    #[test]
    fn a_message_without_an_answer_is_no_reply() {
        let (_folder, file) = saved(&[claude("text", "hello"), person("one"), person("two")]);
        let replies = replies(&file, 10).expect("read");
        assert_eq!(replies.len(), 1);
        assert_eq!((&*replies[0].question, &*replies[0].text), ("", "hello"));
    }

    #[test]
    fn replies_are_found_from_the_end_of_a_long_file() {
        let mut lines = Vec::new();
        for number in 0..60 {
            lines.push(person(&format!("question {number}")));
            lines.push(claude("text", &format!("answer {number}")));
            lines.push(claude("tool_use", "ls"));
            lines.push(result(&"x".repeat(200_000)));
            lines.push(claude("text", &format!("end {number}")));
        }
        let (_folder, file) = saved(&lines);
        let first = &super::replies(&file, 1).expect("read")[0];
        let replies = replies(&file, 30).expect("read");
        assert_eq!(replies.len(), 30);
        // It has the same place, however much was read.
        assert_eq!(*first, replies[0]);
        for (reply, number) in replies.iter().zip((0..60).rev()) {
            assert_eq!(reply.question, format!("question {number}"));
            assert_eq!(reply.text, format!("end {number}"));
        }
    }

    #[test]
    fn finds_accounts_and_their_conversations() {
        let home = tempfile::tempdir().expect("a folder");
        let id = "3f2b8c1e-0000-4000-8000-123456789abc";
        for folder in [
            ".claude/projects/a",
            ".claude-work/projects/b",
            ".claude-empty",
            ".config/projects",
        ] {
            std::fs::create_dir_all(home.path().join(folder)).expect("made");
        }
        let account = home.path().join(".claude-work");
        assert_eq!(
            accounts(home.path()),
            [home.path().join(".claude"), account.clone()]
        );
        let project = account.join("projects/b");
        std::fs::create_dir_all(project.join(id).join("subagents")).expect("made");
        for name in [&*format!("{id}.jsonl"), "a;rm -rf.jsonl", "notes.md"] {
            std::fs::write(project.join(name), "{}\n").expect("written");
        }
        std::fs::write(
            project.join(id).join("subagents/agent-12345678.jsonl"),
            "{}\n",
        )
        .expect("written");
        let found = conversations(&account);
        assert_eq!(found.len(), 1);
        assert_eq!((&*found[0].id, found[0].size), (id, 3));
        assert_eq!(found[0].file, project.join(format!("{id}.jsonl")));
        assert!(found[0].changed > SECONDS - 86_400 * 365);
        assert_eq!(conversations(Path::new("/nothing/here")), []);
    }
}
