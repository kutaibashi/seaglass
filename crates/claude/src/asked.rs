//! What Claude Code wants to do when it asks for permission, read off its
//! screen.

use crate::choices::Choice;

/// What it asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// To run this command.
    Command(String),
    /// To make this file.
    Create(String),
    /// To change this file.
    Edit(String),
    /// To read this file.
    Read(String),
    /// To get this from the internet.
    Fetch(String),
}

/// What the question above these answers is about. None for one that isn't known.
#[must_use]
pub fn asked(lines: &[&str], choices: &[Choice]) -> Option<Asked> {
    let above = lines.get(..choices.first()?.first)?;
    let head = above.iter().rposition(|line| is_rule(line, '─'))?;
    let mut rows = above.get(head + 1..)?.iter();
    let title = rows.next()?.trim();
    let rest: Vec<&str> = rows.copied().collect();
    let body = rest.split(|line| is_rule(line, '╌')).nth(1)?;
    let name = || rest.first().map(|line| line.trim().to_owned());
    match title {
        "Bash command" => Some(Asked::Command(command(body)?)),
        "Create file" | "Overwrite file" => Some(Asked::Create(name()?)),
        "Edit file" => Some(Asked::Edit(name()?)),
        "Read file" => Some(Asked::Read(in_brackets(body)?)),
        "Fetch" => Some(Asked::Fetch(body.first()?.trim().to_owned())),
        _ => None,
    }
}

fn is_rule(line: &str, sign: char) -> bool {
    let line = line.trim();
    line.chars().count() > 9 && line.chars().all(|letter| letter == sign)
}

/// The lines of a command. One that was too long goes on further in.
fn command(body: &[&str]) -> Option<String> {
    let mut command = String::new();
    for line in body {
        let bare = line.trim_start();
        let inner = bare.strip_prefix('│').unwrap_or(line);
        let inner = inner.strip_prefix(' ').unwrap_or(inner);
        if !command.is_empty() {
            command.push(if inner.starts_with(' ') { ' ' } else { '\n' });
        }
        command += inner.trim();
    }
    (!command.is_empty()).then_some(command)
}

/// `Read(/etc/hostname)`, maybe in several lines.
fn in_brackets(body: &[&str]) -> Option<String> {
    let whole: String = body.iter().map(|line| line.trim()).collect();
    let (_, inner) = whole.split_once('(')?;
    Some(inner.strip_suffix(')')?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choices;

    fn read(screen: &str) -> Option<Asked> {
        let screen = screen
            .replace("──", &"─".repeat(60))
            .replace("╌╌", &"╌".repeat(60));
        let lines: Vec<&str> = screen.lines().collect();
        asked(&lines, &choices(&lines))
    }

    // As Claude Code 2.1.358 shows them.

    #[test]
    fn a_command_is_read_whole() {
        let screen = "● Bash(rm)
──
 Bash command
 Remove the folder and list the rest
╌╌
 │ rm -rf '/tmp/not here' && ls -la
 │  /tmp/look
╌╌
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and allow access to /tmp/look and rm -rf
      '/tmp/not here' commands
   3. No
 tab to amend · esc to cancel";
        let command = "rm -rf '/tmp/not here' && ls -la /tmp/look";
        assert_eq!(read(screen), Some(Asked::Command(command.to_owned())));
    }

    #[test]
    fn lines_of_a_command_stay_lines() {
        let screen = "──
 Bash command
 Change to look folder, create x, and list it
╌╌
 │ cd /tmp/look
 │ mkdir x
 │ ls x
╌╌
 │ This command changes folder, so what it may create can't be checked before it
 │ runs
 Do you want to proceed?
 ❯ 1. Yes
   2. No";
        let command = "cd /tmp/look\nmkdir x\nls x";
        assert_eq!(read(screen), Some(Asked::Command(command.to_owned())));
        // Without the line at its side, as in the version before.
        let screen = "──
 Bash command
 Create empty file
╌╌
 touch made-by-test.txt
╌╌
 Do you want to proceed?
 ❯ 1. Yes
   2. No";
        assert_eq!(
            read(screen),
            Some(Asked::Command("touch made-by-test.txt".to_owned()))
        );
    }

    #[test]
    fn files_are_known() {
        let screen = "──
 Create file
 ../look/new.txt
╌╌
  1 hello
╌╌
 Do you want to create new.txt?
 ❯ 1. Yes
   2. No";
        assert_eq!(
            read(screen),
            Some(Asked::Create("../look/new.txt".to_owned()))
        );
        assert_eq!(
            read(&screen.replace("Create file", "Edit file")),
            Some(Asked::Edit("../look/new.txt".to_owned()))
        );
        let screen = "──
 Read file
╌╌
 Read(/etc/hostname)
╌╌
 Do you want to proceed?
 ❯ 1. Yes
   2. No";
        assert_eq!(read(screen), Some(Asked::Read("/etc/hostname".to_owned())));
    }

    #[test]
    fn other_questions_are_not_guessed_at() {
        assert_eq!(read("Which colour?\n❯ 1. Red\n  2. Blue"), None);
        assert_eq!(
            read("──\n Something new\n╌╌\n a\n╌╌\n Go on?\n ❯ 1. Yes\n   2. No"),
            None
        );
        assert_eq!(read("nothing"), None);
    }
}
