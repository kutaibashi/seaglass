//! The Claude Code sessions that run now.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// A session file is far smaller. A larger one is something else.
const LARGEST: u64 = 256 * 1024;

/// What Claude Code is doing, as it writes it down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    /// It works on a reply.
    Busy,
    /// It waits for a permission or an answer.
    Waiting,
    /// It waits for the next message.
    Idle,
    /// The same, while a command it started goes on.
    Shell,
}

/// One running session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Running {
    /// The name of its conversation, safe to put into a command.
    pub conversation: Option<String>,
    /// What it is doing.
    pub activity: Option<Activity>,
    /// The folder it works in.
    pub folder: Option<PathBuf>,
}

/// The folder where a running Claude Code keeps its things: one for each account.
#[must_use]
pub fn account(process: u32) -> Option<PathBuf> {
    let chosen = assistants::folder_in(process, "CLAUDE_CONFIG_DIR")?;
    if chosen.as_os_str().is_empty() {
        return Some(usual_account(&home()?));
    }
    Some(chosen)
}

pub(crate) fn usual_account(home: &Path) -> PathBuf {
    home.join(".claude")
}

fn home() -> Option<PathBuf> {
    std::env::home_dir()
}

/// What a running Claude Code wrote down about its session.
#[must_use]
pub fn running(account: &Path, process: u32) -> Option<Running> {
    let mut text = String::new();
    let file = File::open(account.join(format!("sessions/{process}.json"))).ok()?;
    let began = began(process, &file)?;
    file.take(LARGEST + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > LARGEST {
        return None;
    }
    read(&text, began.as_deref())
}

/// When a process began, as the system counts. Numbers of processes are used
/// again, but not together with this.
#[cfg(unix)]
fn began(process: u32, _file: &File) -> Option<Option<String>> {
    processes::began(process).map(Some)
}

/// The same. How Claude Code counts it on Windows is not known, so here a file
/// that is older than the process is one of another. What is in it isn't asked.
#[cfg(windows)]
fn began(process: u32, file: &File) -> Option<Option<String>> {
    let began = std::time::Duration::from_secs(processes::began(process)?);
    let changed = file.metadata().ok()?.modified().ok()?;
    (changed >= std::time::UNIX_EPOCH + began).then_some(None)
}

fn read(text: &str, began: Option<&str>) -> Option<Running> {
    let file: Value = serde_json::from_str(text).ok()?;
    let file = file.as_object()?;
    let word = |name: &str| file.get(name).and_then(Value::as_str);
    if word("procStart").is_some_and(|start| began.is_some_and(|began| start != began)) {
        return None;
    }
    Some(Running {
        conversation: word("sessionId")
            .filter(|id| is_safe(id))
            .map(str::to_owned),
        activity: match word("status") {
            Some("busy") => Some(Activity::Busy),
            Some("waiting") => Some(Activity::Waiting),
            Some("idle") => Some(Activity::Idle),
            Some("shell") => Some(Activity::Shell),
            _ => None,
        },
        folder: word("cwd")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute()),
    })
}

/// Whether the name of a conversation can be nothing but a name.
#[must_use]
pub fn is_safe(conversation: &str) -> bool {
    (8..=64).contains(&conversation.len())
        && !conversation.starts_with('-')
        && conversation
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "3f2b8c1e-0000-4000-8000-123456789abc";

    const FOLDER: &str = if cfg!(windows) {
        "C:/me/مشروع"
    } else {
        "/home/me/مشروع"
    };

    fn file(status: &str) -> String {
        format!(
            r#"{{"pid":7,"sessionId":"{ID}","cwd":"{FOLDER}","procStart":"4711","status":"{status}","new":[1]}}"#
        )
    }

    #[test]
    fn reads_a_session_file() {
        let activity =
            |status| read(&file(status), Some("4711")).and_then(|running| running.activity);
        assert_eq!(activity("busy"), Some(Activity::Busy));
        assert_eq!(activity("waiting"), Some(Activity::Waiting));
        assert_eq!(activity("idle"), Some(Activity::Idle));
        assert_eq!(activity("shell"), Some(Activity::Shell));
        assert_eq!(activity("dreaming"), None);
        let running = read(&file("busy"), Some("4711")).expect("a session");
        assert_eq!(running.conversation.as_deref(), Some(ID));
        assert_eq!(running.folder, Some(FOLDER.into()));
    }

    #[test]
    fn a_leftover_file_of_another_process_is_not_ours() {
        assert_eq!(read(&file("busy"), Some("4712")), None);
    }

    #[test]
    fn broken_or_unknown_files_are_nothing() {
        for text in ["", "{", "[]", "7", &file("busy")[..40]] {
            assert_eq!(read(text, Some("4711")), None, "{text}");
        }
        assert_eq!(read("{}", Some("4711")), Some(Running::default()));
        assert_eq!(
            read(r#"{"sessionId":7,"status":[],"cwd":"here"}"#, Some("4711")),
            Some(Running::default())
        );
    }

    #[test]
    fn a_name_that_could_be_a_command_is_refused() {
        let long = "a".repeat(65);
        for id in ["", "a; rm -rf x", "../../x", "--help-me", "$(ls)ls", &long] {
            let text = format!(r#"{{"sessionId":"{id}"}}"#);
            assert_eq!(read(&text, Some("")), Some(Running::default()), "{id}");
        }
    }

    #[test]
    fn reads_the_file_of_a_real_process() {
        let account = tempfile::tempdir().expect("a folder");
        let sessions = account.path().join("sessions");
        std::fs::create_dir(&sessions).expect("a folder");
        let me = std::process::id();
        assert_eq!(running(account.path(), me), None);
        let began = processes::began(me).expect("this process began");
        let path = sessions.join(format!("{me}.json"));
        std::fs::write(&path, file("idle").replace("4711", &began.to_string())).expect("written");
        let found = running(account.path(), me).and_then(|running| running.activity);
        assert_eq!(found, Some(Activity::Idle));
        let huge = format!("{}{}", file("idle"), " ".repeat(300 * 1024));
        std::fs::write(&path, huge.replace("4711", &began.to_string())).expect("written");
        assert_eq!(running(account.path(), me), None);
    }
}
