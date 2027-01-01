//! Conversations of Codex. It calls their files "rollouts".

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use claude::{Deed, millis, seconds};
use memchr::memmem;
use serde_json::Value;

use crate::reader::Open;
use crate::{By, Did, Piece, Talk, Typed, file_name};

/// The length of its names.
const NAME: usize = 36;

pub(crate) fn file_of(home: &Path, id: &str) -> Option<PathBuf> {
    let found = files(home).into_iter().filter(|(known, _)| known == id);
    // While one is packed, there are two.
    found.map(|(_, file)| file).min()
}

pub(crate) fn all(home: &Path) -> Vec<(String, PathBuf)> {
    let mut all = files(home);
    all.sort_unstable();
    all.dedup_by(|(one, _), (other, _)| one == other);
    all
}

/// The folders are years, months and days. What was put away lies in one.
fn files(home: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut folders = vec![
        (home.join("sessions"), 3),
        (home.join("archived_sessions"), 0),
    ];
    while let Some((folder, deeper)) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if let Some(id) = name_in(&path) {
                found.push((id, path));
            } else if deeper > 0 && path.is_dir() {
                folders.push((path, deeper - 1));
            }
        }
    }
    found
}

fn name_in(file: &Path) -> Option<String> {
    let name = file.file_name()?.to_str()?;
    let name = name.strip_suffix(".zst").unwrap_or(name);
    let name = name.strip_prefix("rollout-")?.strip_suffix(".jsonl")?;
    let id = name.get(name.len().checked_sub(NAME)?..)?;
    Some(id.to_owned())
}

/// Its home and its name.
pub(crate) fn held_in(file: &Path) -> Option<(PathBuf, String)> {
    let id = name_in(file)?;
    let mut above = file.ancestors();
    let sessions = above.find(|above| above.file_name().is_some_and(|name| name == "sessions"))?;
    Some((sessions.parent()?.to_owned(), id))
}

/// When the turn began that a line begins, in milliseconds.
pub(crate) fn turn(line: &[u8]) -> Option<i64> {
    memmem::find(line, br#""task_started""#)?;
    let line: Value = serde_json::from_slice(line).ok()?;
    let is_turn = line["type"] == "event_msg" && line["payload"]["type"] == "task_started";
    millis(line["timestamp"].as_str().filter(|_| is_turn)?)
}

/// It lists them with the title it shows, by now. The last line about one counts.
pub(crate) fn titles(home: &Path) -> HashMap<String, String> {
    let lines = std::fs::read(home.join("session_index.jsonl")).unwrap_or_default();
    let lines = lines.split(|byte| *byte == b'\n');
    lines
        .filter_map(|line| {
            let line: Value = serde_json::from_slice(line).ok()?;
            let word = |name: &str| Some(line[name].as_str()?.trim().to_owned());
            Some((word("id")?, word("thread_name")?))
        })
        .filter(|(_, title)| !title.is_empty())
        .collect()
}

/// It lists what a person typed. What a command was given isn't in there.
pub(crate) fn typed(home: &Path) -> Vec<Typed> {
    let lines = std::fs::read(home.join("history.jsonl")).unwrap_or_default();
    let lines = lines.split(|byte| *byte == b'\n');
    lines
        .filter_map(|line| {
            let line: Value = serde_json::from_slice(line).ok()?;
            Some(Typed {
                at: line["ts"].as_i64()?,
                conversation: Some(line["session_id"].as_str()?.to_owned()),
                folder: None,
            })
        })
        .collect()
}

/// How much is used, as Codex tells it itself: what it always needs counts neither
/// as used nor as room.
fn full(info: &Value) -> Option<u8> {
    const ALWAYS: i64 = 12_000;
    let held = info["last_token_usage"]["total_tokens"].as_i64()?;
    let room = info["model_context_window"].as_i64()? - ALWAYS;
    if room <= 0 {
        return None;
    }
    let used = (held - ALWAYS).clamp(0, room);
    // Rounded.
    u8::try_from((used * 200 + room) / (room * 2)).ok()
}

pub(crate) fn take(talk: &mut Talk, _open: &mut Open, line: &[u8]) {
    const WANTED: [&str; 7] = [
        r#""session_meta""#,
        r#""item_completed""#,
        r#""task_started""#,
        r#""task_complete""#,
        r#""turn_aborted""#,
        r#""token_count""#,
        r#""error""#,
    ];
    let has = |word: &&str| memmem::find(line, word.as_bytes()).is_some();
    if !WANTED.iter().any(has) {
        return;
    }
    let Ok(line) = serde_json::from_slice::<Value>(line) else {
        return;
    };
    let at = line["timestamp"].as_str().and_then(seconds).unwrap_or(0);
    let about = &line["payload"];
    let word = |name: &str| about[name].as_str().unwrap_or_default();
    match (line["type"].as_str(), about["type"].as_str()) {
        (Some("session_meta"), _) => {
            let folder = Some(PathBuf::from(word("cwd"))).filter(|folder| folder.is_absolute());
            talk.folder = talk.folder.take().or(folder);
            if talk.by == By::Unknown {
                talk.by = begun_by(about);
            }
        }
        (Some("event_msg"), Some("task_started")) => talk.wait(),
        (Some("event_msg"), Some("task_complete")) => {
            let answered = !word("last_agent_message").trim().is_empty();
            talk.end(answered);
        }
        (Some("event_msg"), Some("turn_aborted")) => {
            talk.end(false);
        }
        (Some("event_msg"), Some("error")) => {
            word("message").trim().clone_into(&mut talk.trouble);
        }
        (Some("event_msg"), Some("token_count")) => {
            talk.full = full(&about["info"]).or(talk.full);
            return;
        }
        (Some("event_msg"), Some("item_completed")) => item(talk, at, &about["item"]),
        _ => return,
    }
    talk.at(at);
}

fn begun_by(about: &Value) -> By {
    let word = |name: &str| about[name].as_str().unwrap_or_default();
    if about["source"].is_object() || !matches!(word("thread_source"), "" | "user") {
        return By::Itself;
    }
    match word("source") {
        "exec" | "mcp" => By::Program,
        "cli" => By::Person,
        // Whoever uses its server says so. Its own windows have its name.
        "vscode" if word("originator").to_lowercase().starts_with("codex") => By::Person,
        _ => By::Unknown,
    }
}

fn item(talk: &mut Talk, at: i64, item: &Value) {
    let word = |name: &str| item[name].as_str().unwrap_or_default();
    let texts = || {
        let content = item["content"].as_array().into_iter().flatten();
        let texts: Vec<_> = content.filter_map(|part| part["text"].as_str()).collect();
        texts.join("\n\n")
    };
    let did = |deed, about: &str| Did {
        at,
        deed,
        about: about.trim().to_owned(),
        purpose: String::new(),
        failed: matches!(word("status"), "failed" | "declined"),
        file: None,
    };
    let steps = match word("type") {
        "UserMessage" => return talk.ask(at, &texts()),
        "AgentMessage" => return talk.say(at, &texts()),
        "CommandExecution" => vec![command(item, did)],
        "ImageView" => vec![did(Deed::Look, &file_name(word("path")))],
        "FileChange" => changed(&item["changes"])
            .iter()
            .map(|file| Did {
                file: Some(file.into()),
                ..did(Deed::Change, &file_name(file))
            })
            .collect(),
        "McpToolCall" => vec![did(Deed::Tool, &word("tool").replace('_', " "))],
        "WebSearch" => vec![did(Deed::LookUp, word("query"))],
        "Extension" if !word("savedPath").is_empty() => {
            vec![did(Deed::Draw, &file_name(word("savedPath")))]
        }
        "Extension" => vec![did(Deed::LookUp, word("query"))],
        _ => return,
    };
    let steps = steps.into_iter().filter(|did| !did.about.is_empty());
    talk.pieces.extend(steps.map(Piece::Did));
}

/// A command, or what Codex itself says that it only reads.
fn command(item: &Value, did: impl Fn(Deed, &str) -> Did) -> Did {
    let parts = item["parsed_cmd"].as_array().map_or(&[][..], |parts| parts);
    let all = |kind: &str| !parts.is_empty() && parts.iter().all(|part| part["type"] == kind);
    let words = |name: &str| {
        let words: Vec<_> = parts
            .iter()
            .filter_map(|part| part[name].as_str())
            .collect();
        words.join(", ")
    };
    if all("read") {
        return did(Deed::Read, &words("name"));
    }
    if all("search") {
        return did(Deed::Search, &words("query"));
    }
    // Before it stand the shell and its `-c`.
    let line = item["command"].as_array().and_then(|words| words.last());
    did(
        Deed::Command,
        line.and_then(Value::as_str).unwrap_or_default(),
    )
}

/// The files that were written to, as a list or by their names.
fn changed(changes: &Value) -> Vec<String> {
    match changes {
        Value::Object(files) => files.keys().cloned().collect(),
        Value::Array(files) => files
            .iter()
            .filter_map(|file| file["path"].as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use assistants::Assistant;
    use tempfile::TempDir;

    use crate::goes_on_from;

    use super::*;
    use crate::{Name, Reader};

    const ID: &str = "01a2d10b-0000-7000-8000-123456789abc";

    pub(crate) fn line(second: u32, kind: &str, payload: &str) -> String {
        format!(
            r#"{{"timestamp":"2027-01-01T10:00:{second:02}.000Z","type":"{kind}","payload":{payload}}}"#
        ) + "\n"
    }

    fn event(second: u32, payload: &str) -> String {
        line(second, "event_msg", payload)
    }

    fn done(second: u32, item: &str) -> String {
        event(
            second,
            &format!(r#"{{"type":"item_completed","item":{item}}}"#),
        )
    }

    fn asked(second: u32, text: &str) -> String {
        event(second, r#"{"type":"task_started"}"#)
            + &done(
                second,
                &format!(
                    r#"{{"type":"UserMessage","content":[{{"type":"text","text":"{text}"}},{{"type":"local_image","path":"/x/a.png"}}]}}"#
                ),
            )
    }

    fn said(second: u32, text: &str) -> String {
        done(
            second,
            &format!(r#"{{"type":"AgentMessage","content":[{{"type":"Text","text":"{text}"}}]}}"#),
        )
    }

    fn ran(second: u32, line: &str, parsed: &str, status: &str) -> String {
        done(
            second,
            &format!(
                r#"{{"type":"CommandExecution","command":["/bin/bash","-lc","{line}"],"parsed_cmd":[{parsed}],"status":"{status}","aggregated_output":"much"}}"#
            ),
        )
    }

    fn over(second: u32, answer: &str) -> String {
        event(
            second,
            &format!(r#"{{"type":"task_complete","last_agent_message":{answer}}}"#),
        )
    }

    struct Room {
        home: TempDir,
        file: PathBuf,
    }

    impl Room {
        fn new(text: &str) -> Self {
            let home = tempfile::tempdir().expect("a folder");
            let folder = home.path().join("sessions/2027/01/01");
            std::fs::create_dir_all(&folder).expect("made");
            let file = folder.join(format!("rollout-2027-01-01T13-00-00-{ID}.jsonl"));
            std::fs::write(&file, text).expect("written");
            Self { home, file }
        }

        fn name(&self) -> Name {
            Name::new(Assistant::Codex, self.home.path().into(), ID).expect("a name")
        }

        fn add(&self, text: &str) {
            let mut all = std::fs::read_to_string(&self.file).expect("read");
            all += text;
            std::fs::write(&self.file, all).expect("written");
        }
    }

    fn deeds(talk: &Talk) -> Vec<(Deed, &str, bool)> {
        let did = talk.pieces.iter().filter_map(|piece| match piece {
            Piece::Did(did) => Some((did.deed, &*did.about, did.failed)),
            _ => None,
        });
        did.collect()
    }

    #[test]
    fn a_conversation_is_read_while_it_goes_on() {
        let room = Room::new(
            &(line(0, "session_meta", r#"{"id":"x","cwd":"/home/me/site"}"#)
                + &asked(1, "Which one is clearer?")
                + &line(2, "response_item", r#"{"type":"message"}"#)
                + &ran(
                    3,
                    "sed -n 1,9p a.css",
                    r#"{"type":"read","name":"a.css"}"#,
                    "completed",
                )
                + &ran(4, "npm test", r#"{"type":"unknown"}"#, "failed")),
        );
        let name = room.name();
        assert_eq!(name.file().as_deref(), Some(&*room.file));
        let mut reader = Reader::open(&name, room.file.clone());
        assert!(reader.look().expect("read"));
        let talk = reader.talk();
        // On Windows, such a path is none.
        let site = Some(Path::new("/home/me/site")).filter(|site| site.is_absolute());
        assert_eq!(talk.folder.as_deref(), site);
        assert_eq!(talk.began, 1_798_797_600);
        assert_eq!(talk.last, 1_798_797_604);
        assert_eq!(talk.question(), "Which one is clearer?");
        assert_eq!(
            deeds(talk),
            [
                (Deed::Read, "a.css", false),
                (Deed::Command, "npm test", true)
            ]
        );
        assert!(!talk.answered && talk.answer().is_empty());
        assert!(!reader.look().expect("read"));
        room.add(
            &(said(5, "I look.") + &said(6, "The **second**.") + &over(7, r#""The second.""#)),
        );
        assert!(reader.look().expect("read"));
        assert!(reader.talk().answered);
        assert_eq!(reader.talk().answer(), "The **second**.");
        // It is asked once more.
        room.add(&asked(8, "Why?"));
        reader.look().expect("read");
        assert!(!reader.talk().answered && reader.talk().answer().is_empty());
        assert_eq!(reader.talk().question(), "Which one is clearer?");
    }

    #[test]
    fn every_kind_of_step_is_named() {
        let searched = r#"{"type":"search","query":"cover","path":"src"}"#;
        let two = r#"{"type":"read","name":"a.rs"},{"type":"read","name":"b.rs"}"#;
        let steps = [
            ran(1, "rg cover src", searched, "completed"),
            ran(1, "cat a.rs b.rs", two, "completed"),
            done(2, r#"{"type":"ImageView","path":"/x/cover.png"}"#),
            done(
                3,
                r#"{"type":"FileChange","changes":{"/x/a.css":{"type":"update"}},"status":"completed"}"#,
            ),
            done(
                3,
                r#"{"type":"FileChange","changes":[{"path":"C:\\x\\b.css"}],"status":"declined"}"#,
            ),
            done(
                4,
                r#"{"type":"McpToolCall","server":"docs","tool":"read_page"}"#,
            ),
            done(5, r#"{"type":"WebSearch","query":"qt"}"#),
            done(
                6,
                r#"{"type":"Extension","query":"kde","action":{"type":"search"}}"#,
            ),
            done(7, r#"{"type":"Extension","savedPath":"/x/new.png"}"#),
            done(8, r#"{"type":"Reasoning","summary_text":[]}"#),
            done(8, r#"{"type":"Dream"}"#),
            done(8, "7"),
        ];
        let room = Room::new(&steps.concat());
        let mut reader = Reader::open(&room.name(), room.file.clone());
        reader.look().expect("read");
        assert_eq!(
            deeds(reader.talk()),
            [
                (Deed::Search, "cover", false),
                (Deed::Read, "a.rs, b.rs", false),
                (Deed::Look, "cover.png", false),
                (Deed::Change, "a.css", false),
                (Deed::Change, "b.css", true),
                (Deed::Tool, "read page", false),
                (Deed::LookUp, "qt", false),
                (Deed::LookUp, "kde", false),
                (Deed::Draw, "new.png", false),
            ]
        );
    }

    #[test]
    fn one_that_ends_without_an_answer_says_why() {
        let broken = asked(1, "Go") + &event(2, r#"{"type":"error","message":"No more today."}"#);
        let room = Room::new(&(broken + &over(3, "null")));
        let mut reader = Reader::open(&room.name(), room.file.clone());
        reader.look().expect("read");
        assert!(!reader.talk().answered);
        assert_eq!(reader.talk().trouble, "No more today.");
        room.add(&(asked(4, "Again") + &said(5, "Half") + &event(6, r#"{"type":"turn_aborted"}"#)));
        reader.look().expect("read");
        assert!(!reader.talk().answered && reader.talk().trouble.is_empty());
    }

    #[test]
    fn what_is_damaged_or_not_finished_is_passed_over() {
        let mut text = String::new();
        writeln!(
            text,
            "no json \"error\"\n{{\"type\":\"event_msg\",\"payload\":[\"error\"]}}"
        )
        .expect("written");
        text += &asked(1, "Go");
        let half = said(2, "Done");
        let room = Room::new(&(text + &half[..40]));
        let mut reader = Reader::open(&room.name(), room.file.clone());
        reader.look().expect("read");
        assert_eq!(reader.talk().pieces.len(), 1);
        room.add(&half[40..]);
        reader.look().expect("read");
        assert_eq!(reader.talk().pieces.len(), 2);
        // Another file is there now.
        std::fs::write(&room.file, asked(3, "New")).expect("written");
        reader.look().expect("read");
        assert_eq!(reader.talk().question(), "New");
        assert_eq!(reader.talk().pieces.len(), 1);
        std::fs::remove_file(&room.file).expect("gone");
        assert!(reader.look().is_err());
        assert_eq!(reader.talk().question(), "New");
    }

    #[test]
    fn a_packed_file_is_the_same_conversation() {
        use ruzstd::encoding::{CompressionLevel, compress_to_vec};
        let text = asked(1, "Go") + &said(2, "Done") + &over(3, r#""Done""#);
        let room = Room::new(&text);
        let mut reader = Reader::open(&room.name(), room.file.clone());
        reader.look().expect("read");
        let packed = PathBuf::from(format!("{}.zst", room.file.display()));
        let bytes = compress_to_vec(text.as_bytes(), CompressionLevel::Fastest);
        std::fs::write(&packed, bytes).expect("written");
        assert_eq!(all(room.home.path()).len(), 1);
        std::fs::remove_file(&room.file).expect("gone");
        reader.look().expect("read");
        assert_eq!(reader.talk().answer(), "Done");
        assert_eq!(room.name().file(), Some(packed.clone()));
        assert_eq!(held_in(&packed), Some((room.home.path().into(), ID.into())));
        // What was read of the packed one is no place in the other.
        let size = std::fs::metadata(&packed).expect("there").len();
        assert!(goes_on_from(&packed, size));
        std::fs::write(&room.file, &text).expect("written");
        let first = u64::try_from(asked(1, "Go").len()).expect("a place");
        assert!(goes_on_from(&room.file, 0) && goes_on_from(&room.file, first));
        assert!(!goes_on_from(&room.file, first - 1));
        std::fs::write(&packed, "no such thing").expect("written");
        assert!(reader.look().is_err());
    }

    #[test]
    fn only_its_own_files_are_conversations() {
        let room = Room::new("");
        let beside = room.file.with_file_name("notes.jsonl");
        std::fs::write(&beside, "").expect("written");
        assert_eq!(all(room.home.path()), [(ID.to_owned(), room.file.clone())]);
        assert_eq!(held_in(&beside), None);
        assert_eq!(held_in(Path::new("/dev/null")), None);
        assert!(all(Path::new("/nowhere")).is_empty());
        for id in ["", "a; rm", "../../../etc", "-h"] {
            assert_eq!(Name::new(Assistant::Codex, "/x".into(), id), None);
        }
        assert_eq!(Name::new(Assistant::Gemini, "/x".into(), ID), None);
    }
}
