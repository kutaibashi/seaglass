use std::cell::Cell;
use std::fmt::Write;
use std::time::Duration;

use serde_json::json;
use tempfile::TempDir;

use Assistant::Codex;

use super::*;

const HOUR: i64 = 3600;
/// 1 January 2027, 10:00.
const TEN: i64 = 1_798_797_600;
const ASKED: &str = "Look at the three covers of the book and say which one is the clearest, \
                     and why the others are not.";

fn id(number: u32) -> String {
    format!("{number:08}-0000-4000-8000-123456789abc")
}

fn time(at: i64) -> String {
    let minutes = (at - TEN) / 60 + 600;
    let (hours, minutes, seconds) = (minutes / 60, minutes % 60, at % 60);
    format!("2027-01-01T{hours:02}:{minutes:02}:{seconds:02}.000Z")
}

struct Room {
    home: TempDir,
}

impl Room {
    fn new() -> Self {
        let home = tempfile::tempdir().expect("a folder");
        std::fs::create_dir_all(home.path().join(".claude/projects/x")).expect("made");
        Self { home }
    }

    /// Something a chat did at some time.
    fn did(&self, chat: u32, at: i64, input: &Value) {
        let step = json!({"type": "tool_use", "id": "a", "name": "Bash", "input": input});
        let line = json!({
            "type": "assistant", "timestamp": time(at), "message": {"content": [step]}
        });
        self.add(&format!("{}.jsonl", id(chat)), &line);
    }

    fn add(&self, name: &str, line: &Value) {
        let file = self.home.path().join(".claude/projects/x").join(name);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        let mut text = std::fs::read_to_string(&file).unwrap_or_default();
        writeln!(text, "{line}").expect("written");
        std::fs::write(file, text).expect("written");
    }

    fn codex(&self, number: u32, at: i64, folder: &str, question: &str) {
        self.codex_by(
            number,
            at,
            &json!({"cwd": folder, "source": "exec"}),
            question,
        );
    }

    /// The same with other facts about it.
    fn codex_by(&self, number: u32, at: i64, facts: &Value, question: &str) {
        let line = |kind: &str, payload: &Value| {
            json!({"timestamp": time(at), "type": kind, "payload": payload}).to_string() + "\n"
        };
        let content = json!([{"type": "text", "text": question}]);
        let item = json!({"type": "UserMessage", "content": content});
        let over = json!({"type": "task_complete", "last_agent_message": "The first."});
        let text = line("session_meta", facts)
            + &line(
                "event_msg",
                &json!({"type": "item_completed", "item": item}),
            )
            + &line("event_msg", &over);
        let days = self.home.path().join(".codex/sessions/2027/01/01");
        std::fs::create_dir_all(&days).expect("made");
        let name = format!("rollout-2027-01-01T10-00-00-{}.jsonl", id(number));
        std::fs::write(days.join(name), text).expect("written");
    }

    /// What is found with these settled.
    fn finds(&self, now: i64, settled: &[Name], before: &mut Before) -> Older {
        let accounts = [self.home.path().join(".claude")];
        let settled = settled.iter().cloned().collect();
        let found = older(self.home.path(), &accounts, now, &settled, before, || true);
        found.expect("nobody stopped it")
    }

    fn named(&self, assistant: Assistant, number: u32) -> Name {
        let own = usual_home(assistant, self.home.path()).expect("a folder");
        Name::new(assistant, own, &id(number)).expect("a name")
    }

    fn looks(&self, now: i64) -> (Vec<(String, String)>, Vec<String>) {
        let found = self.finds(now, &[], &mut Before::default());
        let calls = found.calls.into_iter();
        let mut calls: Vec<_> = calls.map(|one| (one.caller.id, one.called.id)).collect();
        calls.sort_unstable();
        let looked = found.looked.into_iter().map(|one| one.id);
        (calls, looked.collect())
    }

    /// Who called anything.
    fn callers(&self) -> Vec<String> {
        let calls = self.looks(TEN + 9 * HOUR).0.into_iter();
        calls.map(|(caller, _)| caller).collect()
    }
}

#[test]
fn the_chat_that_wrote_the_question_has_called() {
    // In a command, in a file it wrote, and in a script, where the lines are
    // broken in other places.
    let broken = ASKED.replace("and say", "and\\\n  say");
    let inputs = [
        json!({"command": format!("codex exec \"{ASKED}\" < /dev/null")}),
        json!({"file_path": "/x/brief.md", "content": format!("# Brief\n\n{ASKED}\n")}),
        json!({"command": "python3 x", "parts": [{ "text": broken }]}),
    ];
    for input in inputs {
        let room = Room::new();
        room.did(1, TEN, &input);
        room.did(2, TEN, &json!({"command": "ls codex"}));
        room.codex(9, TEN + 60, "/home/me", ASKED);
        assert_eq!(room.callers(), [id(1)], "{input}");
    }
}

#[test]
fn what_a_helper_of_the_chat_wrote_counts_for_the_chat() {
    let room = Room::new();
    room.did(1, TEN, &json!({"command": "ls"}));
    let step = json!({"type": "tool_use", "input": {"command": ASKED}});
    let line = json!({
        "type": "assistant", "isSidechain": true, "timestamp": time(TEN + 5),
        "message": {"content": [step]}
    });
    room.add(&format!("{}/subagents/agent-a.jsonl", id(1)), &line);
    room.codex(9, TEN + 60, "/home/me", ASKED);
    assert_eq!(room.callers(), [id(1)]);
}

#[test]
fn nobody_is_named_who_is_not_certain() {
    let command = json!({ "command": ASKED });
    // Two chats wrote the same.
    let room = Room::new();
    room.did(1, TEN, &command);
    room.did(2, TEN, &command);
    room.codex(9, TEN + 60, "/home/me", ASKED);
    assert!(room.callers().is_empty());
    // The words came afterwards: the chat only looks at what was asked.
    let room = Room::new();
    room.did(1, TEN, &json!({"command": "ls"}));
    room.did(1, TEN + 120, &command);
    room.codex(9, TEN + 60, "/home/me", ASKED);
    assert!(room.callers().is_empty());
    // The chat had long ended.
    let room = Room::new();
    room.did(1, TEN, &command);
    room.codex(9, TEN + 3 * HOUR, "/home/me", ASKED);
    assert!(room.callers().is_empty());
    // Anybody could ask this, and that a command names the program says nothing.
    let room = Room::new();
    room.did(1, TEN, &json!({"command": "codex exec 'Go on'"}));
    room.codex(9, TEN + 60, "/home/me", "Go on");
    assert!(room.callers().is_empty());
}

// On Windows, these paths are none.
#[test]
#[cfg(unix)]
fn the_temporary_folder_of_a_chat_names_it() {
    let own = |chat: u32| format!("/tmp/claude-1000/-home-me-site/{}/scratchpad", id(chat));
    let room = Room::new();
    room.did(1, TEN, &json!({"command": format!("cd {} && ls", own(1))}));
    room.did(2, TEN, &json!({"command": "ls"}));
    room.codex(9, TEN + 60, &own(1), "Go on");
    assert_eq!(room.callers(), [id(1)]);
    // The short ones belong to whoever names them most.
    let short = "/tmp/claude-1000/s/012345678901/scratchpad";
    let room = Room::new();
    for _ in 0..20 {
        room.did(1, TEN, &json!({"command": format!("ls {short}")}));
    }
    room.did(2, TEN, &json!({"command": format!("ls {short}")}));
    room.codex(9, TEN + 60, &format!("{short}/x"), "Go on");
    assert_eq!(room.callers(), [id(1)]);
    // The folder says one thing, the words another.
    room.did(2, TEN, &json!({ "command": ASKED }));
    room.codex(9, TEN + 60, &format!("{short}/x"), ASKED);
    assert!(room.callers().is_empty());
}

#[test]
fn a_called_claude_is_found_and_a_chat_of_the_person_is_none() {
    let room = Room::new();
    room.did(1, TEN, &json!({ "command": ASKED }));
    let asked = |by: &str| {
        json!({
            "type": "user", "entrypoint": by, "timestamp": time(TEN + 60), "cwd": "/home/me",
            "message": {"content": ASKED}
        })
    };
    room.add(&format!("{}.jsonl", id(8)), &asked("sdk-cli"));
    room.add(&format!("{}.jsonl", id(7)), &asked("cli"));
    assert_eq!(room.looks(TEN + 9 * HOUR).0, [(id(1), id(8))]);
}

#[test]
fn one_that_may_still_be_at_work_has_not_failed() {
    let room = Room::new();
    room.did(1, TEN, &json!({ "command": ASKED }));
    room.codex(9, TEN + 60, "/home/me", ASKED);
    // It has no answer yet.
    let file = room.home.path().join(".codex/sessions/2027/01/01");
    let file = file.join(format!("rollout-2027-01-01T10-00-00-{}.jsonl", id(9)));
    let text = std::fs::read_to_string(&file).expect("read");
    let (begin, _) = text.trim_end().rsplit_once('\n').expect("lines");
    std::fs::write(&file, format!("{begin}\n")).expect("written");
    assert_eq!(room.looks(TEN + 120), (Vec::new(), Vec::new()));
    let found = room.finds(TEN + 9 * HOUR, &[], &mut Before::default());
    assert_eq!(found.calls[0].state, State::Failed);
}

#[test]
fn what_is_settled_is_not_looked_at_again_and_what_is_new_is() {
    let room = Room::new();
    room.codex(9, TEN, "/home/me", ASKED);
    assert!(room.looks(TEN + 60).1.is_empty());
    assert_eq!(room.looks(TEN + 2 * HOUR).1, [id(9)]);
    let now = TEN + 9 * HOUR;
    let settled = [room.named(Codex, 9), room.named(Codex, 8)];
    let found = room.finds(now, &settled, &mut Before::default());
    assert!(found.looked.is_empty());
    // One of them was deleted, so its name is not kept either.
    assert_eq!(found.gone, [room.named(Codex, 8)]);
    // Somebody closes the window while it reads.
    let asked = Cell::new(0);
    let stops = || {
        asked.set(asked.get() + 1);
        asked.get() < 2
    };
    room.did(1, TEN, &json!({ "command": ASKED }));
    let accounts = [room.home.path().join(".claude")];
    let before = &mut Before::default();
    let found = older(
        room.home.path(),
        &accounts,
        now,
        &HashSet::new(),
        before,
        stops,
    );
    assert!(found.is_none());
}

#[test]
fn what_a_person_or_a_helper_began_is_no_call() {
    let began = |facts: &Value| {
        let room = Room::new();
        // The chat wrote the brief, and the person pasted it.
        let brief = json!({"file_path": "/x/brief.md", "content": ASKED});
        room.did(1, TEN, &brief);
        room.codex_by(9, TEN + 60, facts, ASKED);
        room.looks(TEN + 120)
    };
    let none = (Vec::new(), vec![id(9)]);
    assert_eq!(began(&json!({"source": "cli"})), none);
    assert_eq!(
        began(&json!({"source": "vscode", "originator": "codex_vscode"})),
        none
    );
    let helper = json!({"source": {"subagent": {"thread_spawn": {"depth": 1}}}});
    assert_eq!(began(&helper), none);
    // A plugin asks the server of Codex in the name of the chat.
    let plugin = json!({"source": "vscode", "originator": "Claude Code"});
    assert_eq!(began(&plugin).0, [(id(1), id(9))]);
    assert_eq!(began(&json!({})).0, [(id(1), id(9))]);
}

#[test]
fn what_was_typed_into_antigravity_is_no_call() {
    let room = Room::new();
    room.did(1, TEN, &json!({ "command": ASKED }));
    let own = room.home.path().join(".gemini/antigravity-cli");
    for (number, at) in [(8, TEN + 60), (9, TEN + 120)] {
        let logs = own.join(format!("brain/{}/.system_generated/logs", id(number)));
        std::fs::create_dir_all(&logs).expect("made");
        let asked = json!({
            "type": "USER_INPUT", "created_at": time(at),
            "content": format!("<USER_REQUEST>\n{ASKED}\n</USER_REQUEST>")
        });
        let said = json!({
            "type": "PLANNER_RESPONSE", "created_at": time(at + 1), "status": "DONE",
            "content": "The first."
        });
        let file = logs.join("transcript_full.jsonl");
        std::fs::write(file, format!("{asked}\n{said}\n")).expect("written");
    }
    let typed = json!({"display": ASKED, "timestamp": (TEN + 61) * 1000, "workspace": "/x"});
    std::fs::write(own.join("history.jsonl"), format!("{typed}\n")).expect("written");
    let (calls, looked) = room.looks(TEN + 180);
    assert_eq!((calls, looked), (vec![(id(1), id(9))], vec![id(8)]));
}

#[test]
fn a_question_of_any_length_tells_who_began_it() {
    let room = Room::new();
    let long = format!("{ASKED} {}", "And this, too. ".repeat(9000));
    room.did(1, TEN, &json!({ "command": long }));
    let asked = json!({
        "type": "user", "timestamp": time(TEN + 60), "cwd": "/home/me",
        "message": {"content": long}, "zz": {}, "entrypoint": "sdk-cli"
    });
    // As it is written, with that behind the words.
    let text = asked.to_string();
    let behind = text.replacen(r#""entrypoint":"sdk-cli","#, "", 1);
    let behind = behind.trim_end_matches('}').to_owned() + r#"},"entrypoint":"sdk-cli"}"#;
    let file = room.home.path().join(".claude/projects/x");
    std::fs::write(file.join(format!("{}.jsonl", id(8))), behind + "\n").expect("written");
    assert_eq!(room.callers(), [id(1)]);
}

#[test]
#[cfg(unix)]
fn chats_that_had_ended_are_read_once_at_most() {
    let room = Room::new();
    let short = "/tmp/claude-1000/s/012345678901/scratchpad";
    for chat in [1, 2] {
        room.did(chat, TEN, &json!({"command": format!("ls {short}")}));
    }
    let chat = |number| {
        let name = format!(".claude/projects/x/{}.jsonl", id(number));
        room.home.path().join(name)
    };
    let set = |file: &Path, at: i64| {
        let at = UNIX_EPOCH + Duration::from_secs(at.try_into().expect("a time"));
        let file = File::options().append(true).open(file).expect("open");
        file.set_modified(at).expect("set");
    };
    set(&chat(1), TEN - 9 * HOUR);
    set(&chat(2), TEN + 60);
    // Only words are looked for. The first chat could not have asked this.
    let mut before = Before::default();
    room.codex(9, TEN + 60, "/home/me", ASKED);
    room.finds(TEN + 120, &[], &mut before);
    assert!(!before.0.contains_key(&chat(1)) && before.0.contains_key(&chat(2)));
    // The first one counts when a folder has to be known, and is then known.
    room.codex(8, TEN + 60, short, "Go on");
    room.finds(TEN + 120, &[], &mut before);
    assert!(before.0.contains_key(&chat(1)));
    let (_, looked) = before.0.get_mut(&chat(1)).expect("known");
    looked.folders.insert("kept".to_owned(), 1);
    room.finds(TEN + 120, &[], &mut before);
    assert!(before.0[&chat(1)].1.folders.contains_key("kept"));
    assert_eq!(before.0[&chat(2)].1.folders.len(), 1);
}
