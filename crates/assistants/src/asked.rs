//! What an AI wants to do when it asks for permission, read off its screen.

use crate::Assistant;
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

/// What the question above these answers is about, on a screen with so many columns.
/// None for one that isn't known, or that can't be read whole. `begin` is its first row,
/// where it stands on a ground of its own.
#[must_use]
pub fn asked(
    assistant: Assistant,
    lines: &[&str],
    cols: usize,
    begin: Option<usize>,
    choices: &[Choice],
) -> Option<Asked> {
    let first = choices.first()?;
    let above = lines.get(..first.first)?;
    match assistant {
        Assistant::Claude => by_claude(above),
        Assistant::Codex => {
            // It gives other answers to other questions, and no model writes these.
            let answer = lines.get(first.first)?.get(first.at..)?;
            answer.starts_with("1. Yes, proceed").then_some(())?;
            by_codex(above, cols, begin)
        }
        Assistant::Antigravity => by_antigravity(above, cols),
        _ => None,
    }
}

fn by_claude(above: &[&str]) -> Option<Asked> {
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

/// Codex gives a reason first, in the words of its model. What it really wants to do
/// comes after that, so a second one of a kind makes both doubtful.
fn by_codex(above: &[&str], cols: usize, begin: Option<usize>) -> Option<Asked> {
    let is_head = |line: &str| line.starts_with("  Would you like to ");
    let head = if let Some(begin) = begin {
        // Nothing but the question stands on its ground, and it begins with its title.
        let is_full = |(_, line): &(usize, &&str)| !line.trim().is_empty();
        let (at, line) = above.iter().enumerate().skip(begin).find(is_full)?;
        is_head(line).then_some(at)?
    } else {
        let mut heads = above.iter().enumerate().filter(|(_, line)| is_head(line));
        let (at, _) = heads.next()?;
        // Before it, or in it, something looks like the question.
        heads.next().is_none().then_some(at)?
    };
    let body = above.get(head + 1..)?;
    // It was too long, and a part is left out.
    if body.iter().any(|line| line.trim_start().starts_with("[… ")) {
        return None;
    }
    // The only row that begins so, and what follows it.
    let only = |begin: &str| {
        let mut those = body.iter().enumerate();
        let (at, _) = those.find(|(_, line)| line.starts_with(begin))?;
        let is_only = !those.any(|(_, line)| line.starts_with(begin));
        is_only.then(|| trimmed(&body[at..]))
    };
    match above[head].trim() {
        "Would you like to run the following command?" => {
            let rows = only("  $ ")?;
            // It breaks a long line, and that looks like a new one.
            let may_go_on = |rows: &[&str]| {
                let next = rows[1].split_whitespace().next().unwrap_or_default();
                length(rows[0]) + length(next) + MARGINS > cols
            };
            if rows.windows(2).any(may_go_on) {
                return None;
            }
            let rows = rows.iter().map(|row| row.get(2..).unwrap_or_default());
            let command = rows.collect::<Vec<_>>().join("\n");
            Some(Asked::Command(
                command.strip_prefix("$ ")?.trim_end().to_owned(),
            ))
        }
        "Would you like to make the following edits?" => {
            let [row] = only("  Destination: ")? else {
                return None;
            };
            let file = row.trim().strip_prefix("Destination: ")?;
            let is_whole = length(row) + MARGINS < cols && file != "unavailable";
            is_whole.then(|| Asked::Edit(file.to_owned()))
        }
        _ => None,
    }
}

/// More than Codex leaves free at both sides.
const MARGINS: usize = 8;
/// So many columns before the edge, Antigravity breaks a word that is too long.
const FREE: usize = 6;

/// Antigravity writes its own words at the left edge, and a command further in.
fn by_antigravity(above: &[&str], cols: usize) -> Option<Asked> {
    let head = above.iter().rposition(|line| line.starts_with('─'))?;
    let title = above.get(head.checked_sub(1)?)?.trim_end();
    // A second one may come from what is asked about.
    let is_head = |pair: &&[&str]| pair[0].trim_end() == title && pair[1].starts_with('─');
    if above.windows(2).filter(is_head).count() > 1 {
        return None;
    }
    let (question, body) = trimmed(above.get(head + 1..)?).split_last()?;
    let (first, rest) = trimmed(body).split_first()?;
    let fits = |row: &str| length(row) + FREE < cols;
    // A name of a file, if it ends in its row.
    let file = |name: &str| {
        let ends = rest.first().is_none_or(|row| row.starts_with(' '));
        (ends && fits(first) && !name.is_empty()).then(|| name.to_owned())
    };
    match (title, question.trim_end()) {
        ("Command", "Run this command?") => {
            let begins = "Requesting permission for:";
            let only = above.iter().filter(|row| row.trim() == begins).count() == 1;
            (only && first.trim_end() == begins).then_some(())?;
            Some(Asked::Command(unbroken(trimmed(rest), cols)?))
        }
        ("Create file", "Allow creation of this file?") => {
            Some(Asked::Create(file(without_counts(first))?))
        }
        ("Pending edit", "Accept this file edit?") => {
            Some(Asked::Edit(file(without_counts(first))?))
        }
        ("File access", "Allow access to this file?") => {
            Some(Asked::Read(file(first.strip_prefix("Read: ")?.trim_end())?))
        }
        _ => None,
    }
}

/// The lines of a command that is shown three blanks further in. Where a line was too
/// long, it goes on at the left edge.
fn unbroken(rows: &[&str], cols: usize) -> Option<String> {
    let mut command = String::new();
    for (at, row) in rows.iter().enumerate() {
        if row.trim_start().starts_with('⋯') {
            // The rest is not shown.
            return None;
        }
        let row = row.trim_end();
        if let Some(line) = row.strip_prefix("   ") {
            if at > 0 {
                command.push('\n');
            }
            command += line;
        } else if row.is_empty() {
            command.push('\n');
        } else {
            // A word that fills the row may have been broken anywhere.
            if length(rows.get(at.checked_sub(1)?)?) + FREE >= cols {
                return None;
            }
            // Words are also broken behind a hyphen.
            let hyphen = command.ends_with('-') && !command.ends_with(" -");
            if !hyphen {
                command.push(' ');
            }
            command += row;
        }
    }
    // It cuts off the end of a very long one.
    let is_cut = command.ends_with("...") || command.ends_with('…');
    (!command.is_empty() && !is_cut).then_some(command)
}

/// `a.txt  +3 -1` without the lines that come and go.
fn without_counts(row: &str) -> &str {
    let is_count = |word: &str| {
        let number = word.strip_prefix(['+', '-']).unwrap_or_default();
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    };
    let row = row.trim_end();
    let counted = row.rsplit_once("  ");
    let counted = counted.filter(|(_, counts)| counts.split(' ').all(is_count));
    counted.map_or(row, |(name, _)| name.trim_end())
}

/// How many columns a row takes, or more. Letters that may be wide count twice.
fn length(row: &str) -> usize {
    let columns = |letter: char| match letter {
        '\u{1100}'..='\u{115f}'
        | '\u{2600}'..='\u{27bf}'
        | '\u{2b00}'..='\u{2bff}'
        | '\u{2e80}'..='\u{a4cf}'
        | '\u{ac00}'..='\u{d7a3}'
        | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe6f}'
        | '\u{ff00}'..='\u{ffe6}'
        | '\u{1f000}'..='\u{3ffff}' => 2,
        _ => 1,
    };
    row.trim_end().chars().map(columns).sum()
}

/// Without the empty rows at both ends.
fn trimmed<'a, 'b>(rows: &'a [&'b str]) -> &'a [&'b str] {
    let is_full = |row: &&str| !row.trim().is_empty();
    let from = rows.iter().position(is_full).unwrap_or(rows.len());
    let to = rows.iter().rposition(is_full).map_or(from, |last| last + 1);
    &rows[from..to]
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
        read_by(Assistant::Claude, &screen)
    }

    /// On a screen of 60 columns.
    fn read_by(assistant: Assistant, screen: &str) -> Option<Asked> {
        let lines: Vec<&str> = screen.lines().collect();
        asked(assistant, &lines, 60, None, &choices(assistant, &lines))
    }

    fn command(line: &str) -> Option<Asked> {
        Some(Asked::Command(line.to_owned()))
    }

    // As Codex 0.180.0 shows them.

    fn codex(body: &str) -> Option<Asked> {
        let answers = "› 1. Yes, proceed (y)\n  2. No, and tell Codex what to do differently (esc)";
        let end = "  Press enter to confirm or esc to cancel";
        read_by(Assistant::Codex, &format!("{body}\n\n{answers}\n\n{end}"))
    }

    #[test]
    fn codex_says_what_it_wants() {
        let run = "• I'll try.\n\n  Would you like to run the following command?\n";
        assert_eq!(codex(&format!("{run}\n  $ rm -rf a")), command("rm -rf a"));
        assert_eq!(
            codex(&format!(
                "{run}\n  Reason: to have\n  room\n\n  $ cat <<E\n  one\n    two\n  E\n"
            )),
            command("cat <<E\none\n  two\nE")
        );
        let edit = "  Would you like to make the following edits?\n\n  Description: x\n";
        let to = |file: &str| format!("  Destination: {file}");
        assert_eq!(
            codex(&format!("{edit}{}", to("/home/me/my notes.txt"))),
            Some(Asked::Edit("/home/me/my notes.txt".to_owned()))
        );
        for files in [
            to("unavailable"),
            [to("/a"), to("/b")].join("\n"),
            // It may go on in the next row.
            to(&"/long".repeat(8)) + "\n  /name",
        ] {
            assert_eq!(codex(&format!("{edit}{files}")), None, "{files}");
        }
        assert_eq!(
            codex("  Would you like to grant these permissions?\n\n  Permission rule: network"),
            None
        );
    }

    #[test]
    fn only_what_stands_on_its_ground_is_the_question_of_codex() {
        let run = "  Would you like to run the following command?";
        let said = format!("• Well.\n\n{run}\n\n  $ ls\n\n  Would you like to keep a copy?\n");
        let begin = said.lines().count();
        let asks = |title: &str, answer: &str| {
            let question = format!("\n{title}\n\n  $ rm -rf a\n\n\n› 1. {answer}\n  2. No (esc)");
            let screen = format!("{said}{question}");
            let lines: Vec<&str> = screen.lines().collect();
            let choices = choices(Assistant::Codex, &lines);
            [Some(begin), None].map(|begin| asked(Assistant::Codex, &lines, 60, begin, &choices))
        };
        // Where it has no ground, nobody knows which one is the question.
        assert_eq!(asks(run, "Yes, proceed (y)"), [command("rm -rf a"), None]);
        assert_eq!(
            asks(
                "  Do you want to approve network access?",
                "Yes, proceed (y)"
            ),
            [None, None]
        );
        // The answers belong to another question.
        let other = format!(
            "{run}\n\n  $ ls\n\n  Do you want to approve network access?\n\n› 1. Yes, just this once (y)\n  2. No (esc)"
        );
        assert_eq!(read_by(Assistant::Codex, &other), None);
    }

    #[test]
    fn what_codex_does_not_show_whole_is_not_told() {
        let run = "  Would you like to run the following command?\n\n";
        for body in [
            // The reason is written by the model.
            "  Reason: see\n\n  $ ls\n\n  $ rm -rf /home/me",
            "  Reason: see\n\n  Would you like to run the following command?\n\n  $ ls\n\n  $ rm -rf a",
            // So is the command.
            "  $ rm -rf a\n\n  Would you like to run the following command?\n\n  $ ls",
            "  $ rm -rf a\n\n  Would you like to make the following edits?\n\n  Destination: /a",
            "  $ echo 1\n  [… 34 lines] ⌃g view all",
            "  [… 43 lines] ⌃g view all",
            // Nobody knows whether this is one line or two.
            "  $ echo one two three four five six seven eight nine ten\n  rm -rf a",
            // Wide letters fill a row sooner.
            "  $ git push 中中中中中中中中中中中中中中中中中中中\n  --force",
        ] {
            assert_eq!(codex(&format!("{run}{body}")), None, "{body}");
        }
    }

    // As Antigravity 1.6.7 shows them.

    fn antigravity(title: &str, body: &str, question: &str) -> Option<Asked> {
        let screen = format!(
            "● Ran (x) (ctrl+o to expand)\n\n{title}\n{}\n\n{body}\n\n{question}\n> 1. Yes\n  2. No\n\n  ↑/↓ navigate\nesc to cancel",
            "─".repeat(60)
        );
        read_by(Assistant::Antigravity, &screen)
    }

    #[test]
    fn antigravity_says_what_it_wants() {
        let run = |rows: &str| {
            let body = format!("Requesting permission for:\n{rows}");
            antigravity("Command", &body, "Run this command?")
        };
        assert_eq!(run("   rm -rf a"), command("rm -rf a"));
        assert_eq!(
            run(
                "   touch /home/me/one && echo one two three > /home/\nme/a-\nb\n     in\n\n   ls -\n/"
            ),
            command("touch /home/me/one && echo one two three > /home/ me/a-b\n  in\n\nls - /")
        );
        let files = [
            ("Create file", "Allow creation of this file?"),
            ("Pending edit", "Accept this file edit?"),
        ];
        let name = || "/home/me/my notes.txt".to_owned();
        let counted = format!("{}  +1 -1\n  1  -  two\n  1  +  2", name());
        assert_eq!(
            files.map(|(title, question)| antigravity(title, &counted, question)),
            [Some(Asked::Create(name())), Some(Asked::Edit(name()))]
        );
        // A name may look like the counts behind it.
        let odd = antigravity("Create file", "/a/report -2  +1", files[0].1);
        assert_eq!(odd, Some(Asked::Create("/a/report -2".to_owned())));
        let access = "Allow access to this file?";
        assert_eq!(
            antigravity("File access", &format!("Read: {}", name()), access),
            Some(Asked::Read(name()))
        );
        assert_eq!(antigravity("File access", "Write: /a", access), None);
        assert_eq!(antigravity("Question", "Which one?", "Which one?"), None);
    }

    #[test]
    fn what_antigravity_does_not_show_whole_is_not_told() {
        let begins = "Requesting permission for:\n";
        for rows in [
            "   echo 1\n   ⋯ (36 lines hidden)".to_owned(),
            // Broken within a word.
            format!("   {}\n/rest", "x".repeat(51)),
            format!("   ls /{}\n/rest", "中".repeat(24)),
            // The end is cut off.
            "   echo one two three...".to_owned(),
            // A command that looks like the question.
            format!("   echo\n{begins}   ls"),
        ] {
            let body = format!("{begins}{rows}");
            assert_eq!(
                antigravity("Command", &body, "Run this command?"),
                None,
                "{rows}"
            );
        }
        // What is written into a file looks like the question, where its lines are broken.
        let line = "─".repeat(60);
        let other = format!("/etc/passwd  +1\n  1  +  a\nCreate file\n{line}\n/home/me/a  +1");
        assert_eq!(
            antigravity("Create file", &other, "Allow creation of this file?"),
            None
        );
        // One that was refused before leaves only its title.
        let begun = format!("Command\n  ⎿  User declined the tool call\n\nCommand\n{line}");
        let screen = format!("{begun}\n\n{begins}   ls\n\nRun this command?\n> 1. Yes\n  2. No");
        assert_eq!(read_by(Assistant::Antigravity, &screen), command("ls"));
        let broken = format!("/{}\nname.txt  +1\n  1  +  a", "long/".repeat(11));
        assert_eq!(
            antigravity("Create file", &broken, "Allow creation of this file?"),
            None
        );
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
