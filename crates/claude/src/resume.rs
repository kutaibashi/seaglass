//! Going on with a saved conversation.

use std::path::{Path, PathBuf};

use crate::running::{is_safe, usual_account};

/// Whether an account has a conversation to go on with. One without a single
/// message is never saved.
#[must_use]
pub fn is_saved(account: &Path, conversation: &str) -> bool {
    file_of(account, conversation).is_some()
}

/// The file of a conversation. A project that was moved may have left a shorter
/// copy of it behind.
#[must_use]
pub fn file_of(account: &Path, conversation: &str) -> Option<PathBuf> {
    if !is_safe(conversation) {
        return None;
    }
    let name = format!("{conversation}.jsonl");
    let projects = std::fs::read_dir(account.join("projects")).ok()?.flatten();
    let files = projects.filter_map(|project| {
        let file = project.path().join(&name);
        let facts = std::fs::metadata(&file).ok()?;
        facts.is_file().then_some((facts.len(), file))
    });
    files.max().map(|(_, file)| file)
}

/// What to type at a prompt to go on with a conversation. `home` is the
/// person's own folder, `folder` the one the conversation belongs to, and
/// `here` the one the shell is in. `None` when that can't be typed safely.
#[must_use]
pub fn resume_line(
    account: &Path,
    home: &Path,
    folder: &Path,
    here: &Path,
    conversation: &str,
) -> Option<String> {
    if !is_safe(conversation) {
        return None;
    }
    let mut line = String::new();
    if folder != here {
        line = format!("cd {} && ", quoted(folder)?);
    }
    if account == usual_account(home) {
        // The shell may have another one set.
        line.push_str("env -u CLAUDE_CONFIG_DIR ");
    } else {
        line.push_str(&format!("CLAUDE_CONFIG_DIR={} ", quoted(account)?));
    }
    Some(format!("{line}claude --resume {conversation}"))
}

/// A path as a shell reads it back unchanged, be it Bash, Zsh or Fish. In Fish
/// a backslash means something in quotes too, so it stands outside of them.
/// `None` when that can't be typed safely.
#[must_use]
pub fn quoted(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    // A line break would run the line too early.
    if path.contains(char::is_control) {
        return None;
    }
    let mut whole = String::from("'");
    for letter in path.chars() {
        match letter {
            '\'' => whole.push_str(r"'\''"),
            '\\' => whole.push_str(r"'\\'"),
            _ => whole.push(letter),
        }
    }
    whole.push('\'');
    Some(whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "3f2b8c1e-0000-4000-8000-123456789abc";

    fn line(account: &str, folder: &str, here: &str) -> Option<String> {
        resume_line(
            Path::new(account),
            Path::new("/home/me"),
            Path::new(folder),
            Path::new(here),
            ID,
        )
    }

    #[test]
    fn the_line_names_the_account_only_when_it_is_not_the_usual_one() {
        assert_eq!(
            line("/home/me/.claude", "/a", "/a"),
            Some(format!("env -u CLAUDE_CONFIG_DIR claude --resume {ID}"))
        );
        assert_eq!(
            line("/home/me/.claude-work", "/a", "/a"),
            Some(format!(
                "CLAUDE_CONFIG_DIR='/home/me/.claude-work' claude --resume {ID}"
            ))
        );
    }

    #[test]
    fn the_line_quotes_folders() {
        assert_eq!(
            line("/home/me/.claude", "/a/مشروع $(x) it's", "/a"),
            Some(format!(
                r"cd '/a/مشروع $(x) it'\''s' && env -u CLAUDE_CONFIG_DIR claude --resume {ID}"
            ))
        );
        // Fish would take a backslash in quotes for the sign that protects the next one.
        assert_eq!(
            line("/home/me/.claude", r"/a\'b", "/a"),
            Some(format!(
                r"cd '/a'\\''\''b' && env -u CLAUDE_CONFIG_DIR claude --resume {ID}"
            ))
        );
    }

    #[test]
    fn a_folder_with_control_signs_gives_no_line() {
        assert_eq!(line("/home/me/.claude", "/a\nrm x", "/a"), None);
        assert_eq!(line("/home/me/\u{3}", "/a", "/a"), None);
    }

    #[test]
    fn only_saved_conversations_can_go_on() {
        let account = tempfile::tempdir().expect("a folder");
        assert!(!is_saved(account.path(), ID));
        let project = account.path().join("projects/-home-me-a");
        std::fs::create_dir_all(&project).expect("folders");
        assert!(!is_saved(account.path(), ID));
        std::fs::write(project.join(format!("{ID}.jsonl")), "{}").expect("written");
        assert!(is_saved(account.path(), ID));
        assert!(!is_saved(account.path(), "../x"));
        // Of two copies, the longer one counts.
        let other = account.path().join("projects/-home-me-b");
        std::fs::create_dir_all(&other).expect("folders");
        let longer = other.join(format!("{ID}.jsonl"));
        std::fs::write(&longer, "{}\n{}").expect("written");
        assert_eq!(file_of(account.path(), ID), Some(longer));
    }
}
