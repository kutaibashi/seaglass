//! Conversations of Antigravity.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use claude::{Deed, seconds};
use serde_json::Value;

use crate::reader::Open;
use crate::{Did, Piece, Talk, Typed, file_name};

/// Around what it was asked. Behind it stand facts for the program.
const QUESTION: (&str, &str) = ("<USER_REQUEST>", "</USER_REQUEST>");

const WHOLE: &str = "transcript_full.jsonl";
/// Long texts are shortened in this one.
const SHORTENED: &str = "transcript.jsonl";

pub(crate) fn file_of(home: &Path, id: &str) -> Option<PathBuf> {
    let folder = home.join("brain").join(id).join(".system_generated/logs");
    [WHOLE, SHORTENED]
        .iter()
        .map(|name| folder.join(name))
        .find(|file| file.is_file())
}

/// The whole one beside a shortened one. It may come later.
pub(crate) fn whole_of(file: &Path) -> Option<PathBuf> {
    (file.file_name()? == SHORTENED).then(|| file.with_file_name(WHOLE))
}

pub(crate) fn all(home: &Path) -> Vec<(String, PathBuf)> {
    let talks = std::fs::read_dir(home.join("brain"));
    let talks = talks.into_iter().flatten().flatten();
    talks
        .filter_map(|talk| {
            let id = talk.file_name().to_str()?.to_owned();
            Some((id.clone(), file_of(home, &id)?))
        })
        .collect()
}

/// It lists what a person typed, with the time in milliseconds. The first message
/// has no conversation yet.
pub(crate) fn typed(home: &Path) -> Vec<Typed> {
    let lines = std::fs::read(home.join("history.jsonl")).unwrap_or_default();
    let lines = lines.split(|byte| *byte == b'\n');
    lines
        .filter_map(|line| {
            let line: Value = serde_json::from_slice(line).ok()?;
            let folder = line["workspace"].as_str().map(PathBuf::from);
            Some(Typed {
                at: line["timestamp"].as_i64()? / 1000,
                conversation: line["conversationId"].as_str().map(str::to_owned),
                folder: folder.filter(|folder| folder.is_absolute()),
            })
        })
        .collect()
}

/// Each has a small file with its title: `title:"…"`.
pub(crate) fn titles(home: &Path) -> HashMap<String, String> {
    let files = std::fs::read_dir(home.join("annotations"));
    let files = files.into_iter().flatten().flatten();
    files
        .filter_map(|file| {
            let id = file
                .file_name()
                .to_str()?
                .strip_suffix(".pbtxt")?
                .to_owned();
            let text = std::fs::read_to_string(file.path()).ok()?;
            let title = text.lines().find_map(|line| {
                let words = line.trim().strip_prefix("title:")?.trim();
                words.strip_prefix('"')?.strip_suffix('"')
            })?;
            let title = unquoted(title)?.trim().to_owned();
            (!title.is_empty()).then_some((id, title))
        })
        .collect()
}

/// The bytes that are no plain letters may stand there as `\330`.
fn unquoted(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        bytes.push(match rest.next()? {
            b'n' | b't' | b'r' => b' ',
            first @ b'0'..=b'3' => {
                let digit = |byte: u8| matches!(byte, b'0'..=b'7').then(|| byte - b'0');
                (first - b'0') * 64 + digit(rest.next()?)? * 8 + digit(rest.next()?)?
            }
            other => other,
        });
    }
    String::from_utf8(bytes).ok()
}

/// The same for what is in front now.
pub(crate) fn in_front(file: &Path) -> Option<(PathBuf, String)> {
    (file.extension()? == "lock").then(|| held_in(file))?
}

/// When the turn began that a line begins, in milliseconds. It writes down whole
/// seconds, so this is the middle of one.
pub(crate) fn turn(line: &[u8]) -> Option<i64> {
    let line: Value = serde_json::from_slice(line).ok()?;
    let is_turn = line["type"] == "USER_INPUT";
    let at = seconds(line["created_at"].as_str().filter(|_| is_turn)?)?;
    Some(at * 1000 + 500)
}

/// Its home and its name.
pub(crate) fn held_in(file: &Path) -> Option<(PathBuf, String)> {
    let id = file.file_stem()?.to_str()?;
    let folder = file.parent()?;
    let ending = file.extension()?;
    let holds = (folder.ends_with("conversations") && ending == "db")
        || (folder.ends_with("presence") && ending == "lock");
    holds.then(|| Some((folder.parent()?.to_owned(), id.to_owned())))?
}

pub(crate) fn take(talk: &mut Talk, open: &mut Open, line: &[u8]) {
    let Ok(line) = serde_json::from_slice::<Value>(line) else {
        return;
    };
    let word = |name: &str| line[name].as_str().unwrap_or_default();
    let at = seconds(word("created_at")).unwrap_or(0);
    let text = word("content");
    match word("type") {
        "USER_INPUT" => {
            open.clear();
            talk.ask(at, asked(text));
        }
        "PLANNER_RESPONSE" => {
            talk.say(at, text);
            let steps = line["tool_calls"].as_array().map_or(&[][..], |steps| steps);
            for call in steps {
                let place = step(call, at).map(|did| {
                    talk.pieces.push(Piece::Did(did));
                    talk.pieces.len() - 1
                });
                // Their results come in this order, and have no names.
                open.insert(format!("{:020}", next(open)), place);
            }
            let ends = steps.is_empty() && !text.trim().is_empty() && word("status") == "DONE";
            talk.end(ends);
            talk.busy = open.values().any(Option::is_some);
        }
        "GENERIC" if word("status") != "RUNNING" => {
            let first = open.keys().min().cloned();
            let place = first.and_then(|first| open.remove(&first)).flatten();
            if let Some(Piece::Did(did)) = place.and_then(|place| talk.pieces.get_mut(place)) {
                did.failed = matches!(word("status"), "ERROR" | "INVALID" | "CANCELED");
            }
            talk.busy = open.values().any(Option::is_some);
        }
        "ERROR_MESSAGE" => text.trim().clone_into(&mut talk.trouble),
        _ => return,
    }
    talk.at(at);
}

fn next(open: &Open) -> u64 {
    let last = open.keys().max().and_then(|last| last.parse::<u64>().ok());
    last.map_or(0, |last| last + 1)
}

fn asked(text: &str) -> &str {
    let (begin, end) = QUESTION;
    let Some((_, asked)) = text.split_once(begin) else {
        return text;
    };
    // What was asked may itself speak of such a sign.
    let own = asked.find("\n<ADDITIONAL_METADATA>").unwrap_or(asked.len());
    let own = &asked[..own];
    own.rsplit_once(end).map_or(own, |(own, _)| own)
}

/// Nothing for what it does only to keep order for itself.
fn step(call: &Value, at: i64) -> Option<Did> {
    let words = &call["args"];
    let word = |name: &str| words[name].as_str().unwrap_or_default().trim();
    let file = |name: &str| file_name(word(name));
    let mut changed = None;
    let (deed, about) = match call["name"].as_str()? {
        "run_command" => (Deed::Command, word("CommandLine").to_owned()),
        "read_file" if words["ImageOptions"].is_object() || is_picture(word("Path")) => {
            (Deed::Look, file("Path"))
        }
        "read_file" => (Deed::Read, file("Path")),
        "view_file" => (Deed::Read, file("AbsolutePath")),
        "search_web" => (Deed::LookUp, word("query").to_owned()),
        "generate_image" => (Deed::Draw, word("ImageName").to_owned()),
        "replace_file_content" | "write_to_file" | "write_file" | "edit_file" => {
            let named = ["TargetFile", "Path", "AbsolutePath"];
            let path = named.iter().map(|name| word(name));
            let path = { path }.find(|path| !path.is_empty())?;
            changed = Some(PathBuf::from(path));
            (Deed::Change, file_name(path))
        }
        "invoke_subagent" => (Deed::Helper, word("Role").to_owned()),
        "call_mcp_tool" => (Deed::Tool, word("ToolName").replace('_', " ")),
        "update_steps" | "manage_task" | "manage_subagents" | "finish" | "send_message" => {
            return None;
        }
        other => (Deed::Tool, other.replace('_', " ")),
    };
    (!about.is_empty()).then(|| Did {
        at,
        deed,
        about,
        purpose: word("toolSummary").to_owned(),
        failed: false,
        file: changed,
    })
}

fn is_picture(path: &str) -> bool {
    let ending = path.rsplit('.').next().unwrap_or_default();
    ["png", "jpg", "jpeg", "webp", "gif", "avif"]
        .iter()
        .any(|known| ending.eq_ignore_ascii_case(known))
}

#[cfg(test)]
mod tests {
    use assistants::Assistant;
    use tempfile::TempDir;

    use super::*;
    use crate::{Name, Reader};

    const ID: &str = "bf9821e9-0000-4000-8000-123456789abc";

    fn line(second: u32, kind: &str, status: &str, more: &str) -> String {
        format!(
            r#"{{"step_index":{second},"type":"{kind}","status":"{status}","created_at":"2027-01-01T10:00:{second:02}Z"{more}}}"#
        ) + "\n"
    }

    fn asked(second: u32, text: &str) -> String {
        let content = format!(
            r"<USER_REQUEST>\n{text}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nsecret\n</ADDITIONAL_METADATA>"
        );
        line(
            second,
            "USER_INPUT",
            "DONE",
            &format!(r#","content":"{content}""#),
        )
    }

    fn planned(second: u32, text: &str, tools: &str) -> String {
        let more = format!(r#","content":"{text}","tool_calls":[{tools}]"#);
        line(second, "PLANNER_RESPONSE", "DONE", &more)
    }

    fn room(text: &str) -> (TempDir, PathBuf, Reader) {
        let home = tempfile::tempdir().expect("a folder");
        let folder = home.path().join("brain").join(ID);
        let folder = folder.join(".system_generated/logs");
        std::fs::create_dir_all(&folder).expect("made");
        let file = folder.join("transcript_full.jsonl");
        std::fs::write(&file, text).expect("written");
        std::fs::write(folder.join("transcript.jsonl"), "").expect("written");
        let name = Name::new(Assistant::Antigravity, home.path().into(), ID).expect("a name");
        assert_eq!(name.file().as_deref(), Some(&*file));
        let mut reader = Reader::open(&name, file.clone());
        reader.look().expect("read");
        (home, file, reader)
    }

    fn deeds(talk: &Talk) -> Vec<(Deed, &str, bool)> {
        let did = talk.pieces.iter().filter_map(|piece| match piece {
            Piece::Did(did) => Some((did.deed, &*did.about, did.failed)),
            _ => None,
        });
        did.collect()
    }

    #[test]
    fn the_whole_texts_are_read_once_they_are_there() {
        let long = asked(1, "Which of these three covers is the clearest?");
        let (_home, file, _) = room(&long);
        let shortened = file.with_file_name(SHORTENED);
        std::fs::write(&shortened, asked(1, "Which of these...")).expect("written");
        std::fs::remove_file(&file).expect("removed");
        let name = Name::new(Assistant::Antigravity, "/x".into(), ID).expect("a name");
        let mut reader = Reader::open(&name, shortened);
        let question = |reader: &Reader| match reader.talk().pieces.as_slice() {
            [Piece::Asked(words)] => words.text.clone(),
            other => panic!("one question, not {other:?}"),
        };
        reader.look().expect("read");
        assert_eq!(question(&reader), "Which of these...");
        assert_eq!(crate::began(&name, &file), 0);
        std::fs::write(&file, &long).expect("written");
        assert!(reader.look().expect("read"));
        assert_eq!(crate::began(&name, &file), reader.talk().began);
        assert_eq!(
            question(&reader),
            "Which of these three covers is the clearest?"
        );
    }

    const TWO: &str = r#"{"name":"read_file","args":{"Path":"/x/a.png"}},{"name":"run_command","args":{"CommandLine":"npm test","toolSummary":"Run the tests"}}"#;

    #[test]
    fn a_conversation_is_read_while_it_goes_on() {
        let begun = asked(1, "Which one is clearer?") + &planned(2, "I look.", TWO);
        let (home, file, mut reader) = room(&begun);
        let talk = reader.talk();
        assert_eq!(talk.question(), "Which one is clearer?");
        assert_eq!(talk.began, 1_798_797_601);
        assert!(talk.busy && !talk.answered);
        let open = |talk: &Talk| talk.latest().open.map(|step| step.about);
        assert_eq!(open(talk).as_deref(), Some("a.png"));
        let more =
            line(3, "GENERIC", "RUNNING", "") + &line(3, "GENERIC", "DONE", r#","content":"much""#);
        let text = begun + &more;
        std::fs::write(&file, &text).expect("written");
        reader.look().expect("read");
        // The second one still goes on.
        assert!(reader.talk().busy);
        assert_eq!(open(reader.talk()).as_deref(), Some("npm test"));
        let text = text
            + &line(4, "GENERIC", "ERROR", r#","content":"no""#)
            + &planned(5, "The **second**.", "");
        std::fs::write(&file, &text).expect("written");
        reader.look().expect("read");
        let talk = reader.talk();
        assert_eq!(
            deeds(talk),
            [
                (Deed::Look, "a.png", false),
                (Deed::Command, "npm test", true)
            ]
        );
        assert!(talk.answered && !talk.busy && talk.open.is_none());
        assert_eq!(talk.answer(), "The **second**.");
        std::fs::write(&file, text + &asked(6, "Why?")).expect("written");
        reader.look().expect("read");
        assert!(!reader.talk().answered && reader.talk().answer().is_empty());
        drop(home);
    }

    #[test]
    fn what_a_person_typed_first_is_told_by_its_time() {
        let home = tempfile::tempdir().expect("a folder");
        let first = || crate::typed_first(Assistant::Antigravity, home.path());
        assert!(first().is_empty());
        let lines = [
            r#"{"display":"Hello","timestamp":1798797600123,"workspace":"/a"}"#,
            r#"{"display":"And?","timestamp":1798797700123,"conversationId":"x"}"#,
            "{ broken",
        ];
        let file = home.path().join("history.jsonl");
        std::fs::write(file, lines.join("\n")).expect("written");
        assert_eq!(first(), [1_798_797_600]);
        let typed = typed(home.path());
        // On Windows, such a path is none.
        let folder = Some(Path::new("/a")).filter(|folder| folder.is_absolute());
        assert_eq!(typed[0].folder.as_deref(), folder);
        assert_eq!(typed[1].conversation.as_deref(), Some("x"));
        assert_eq!(typed.len(), 2);
    }

    #[test]
    fn its_titles_are_read_however_they_are_written() {
        let home = tempfile::tempdir().expect("a folder");
        assert!(titles(home.path()).is_empty());
        let folder = home.path().join("annotations");
        std::fs::create_dir(&folder).expect("a folder");
        for (name, text) in [
            ("a", r#"title:"The \"garden\" gate""#),
            ("b", "pinned: true\ntitle: \"بوابة\"\n"),
            ("c", r#"title:"\330\250\331\210""#),
            ("d", r#"title:"broken \3"#),
            ("e", "title:\"\""),
        ] {
            std::fs::write(folder.join(format!("{name}.pbtxt")), text).expect("written");
        }
        let titles = titles(home.path());
        let title = |name: &str| titles.get(name).map(String::as_str);
        assert_eq!(title("a"), Some(r#"The "garden" gate"#));
        assert_eq!((title("b"), title("c")), (Some("بوابة"), Some("بو")));
        assert_eq!(titles.len(), 3);
    }

    #[test]
    fn every_kind_of_step_is_named() {
        let tools = [
            r#"{"name":"read_file","args":{"Path":"/x/a.rs"}}"#,
            r#"{"name":"read_file","args":{"Path":"/x/a","ImageOptions":{}}}"#,
            r#"{"name":"view_file","args":{"AbsolutePath":"/x/b.rs"}}"#,
            r#"{"name":"search_web","args":{"query":"qt"}}"#,
            r#"{"name":"generate_image","args":{"ImageName":"cover"}}"#,
            r#"{"name":"replace_file_content","args":{"TargetFile":"/x/c.rs"}}"#,
            r#"{"name":"write_file","args":{"Path":"/x/d.rs"}}"#,
            r#"{"name":"invoke_subagent","args":{"Role":"Reader"}}"#,
            r#"{"name":"call_mcp_tool","args":{"ToolName":"read_page"}}"#,
            r#"{"name":"update_steps","args":{}}"#,
            r#"{"name":"dream_up","args":{}}"#,
            r#"{"name":"run_command"}"#,
            "7",
        ];
        let (_home, _file, reader) = room(&planned(1, "", &tools.join(",")));
        let wanted = [
            (Deed::Read, "a.rs", false),
            (Deed::Look, "a", false),
            (Deed::Read, "b.rs", false),
            (Deed::LookUp, "qt", false),
            (Deed::Draw, "cover", false),
            (Deed::Change, "c.rs", false),
            (Deed::Change, "d.rs", false),
            (Deed::Helper, "Reader", false),
            (Deed::Tool, "read page", false),
            (Deed::Tool, "dream up", false),
        ];
        assert_eq!(deeds(reader.talk()), wanted);
    }

    #[test]
    fn what_went_wrong_is_told_and_damage_is_passed_over() {
        let text = asked(1, "Go")
            + "{\n7\n"
            + &line(2, "ERROR_MESSAGE", "DONE", r#","content":"No more today.""#)
            + &line(3, "DREAM", "DONE", "");
        let (_home, _file, reader) = room(&text);
        assert_eq!(reader.talk().trouble, "No more today.");
        assert!(!reader.talk().answered);
        assert_eq!(reader.talk().last, 1_798_797_602);
    }

    #[test]
    fn a_question_may_speak_of_its_own_signs() {
        assert_eq!(asked_text("plain"), "plain");
        let text =
            "<USER_REQUEST>\nWhat is </USER_REQUEST>?\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nx";
        assert_eq!(asked_text(text), "What is </USER_REQUEST>?");
    }

    fn asked_text(text: &str) -> &str {
        super::asked(text).trim()
    }

    #[test]
    fn a_file_it_holds_names_the_conversation() {
        let home = Path::new("/home/me/.gemini/antigravity-cli");
        let wanted = Some((home.to_owned(), ID.to_owned()));
        assert_eq!(
            held_in(&home.join(format!("conversations/{ID}.db"))),
            wanted
        );
        assert_eq!(held_in(&home.join(format!("presence/{ID}.lock"))), wanted);
        assert_eq!(
            held_in(&home.join(format!("conversations/{ID}.db-wal"))),
            None
        );
        assert_eq!(held_in(Path::new("/x/some.db")), None);
        // It keeps those from before open.
        let held = [
            "conversations/x.db".to_owned(),
            format!("presence/{ID}.lock"),
        ];
        let held = held.map(|file| home.join(file));
        assert_eq!(crate::in_front(Assistant::Antigravity, &held), wanted);
        assert_eq!(crate::in_front(Assistant::Antigravity, &held[..1]), None);
        assert_eq!(crate::in_front(Assistant::Codex, &held), None);
    }
}
