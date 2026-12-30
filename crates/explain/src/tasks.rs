//! What people want to do, and the command for it.

use std::sync::LazyLock;

use crate::Language;
use crate::line::Tongue;

/// A task in plain words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task {
    arabic: &'static str,
    english: &'static str,
    arabic_line: &'static str,
    english_line: &'static str,
    /// Other words that people may look for, in both languages.
    pub words: &'static str,
}

impl Task {
    /// What it is about.
    #[must_use]
    pub fn title(&self, language: Language) -> &'static str {
        language.of(self.arabic, self.english)
    }

    /// The command, with blanks such as `{{file}}`.
    #[must_use]
    pub fn line(&self, language: Language) -> String {
        let line = language.of(self.arabic_line, self.english_line);
        line.replace("\\|", "|")
    }
}

static TASKS: LazyLock<Vec<Task>> = LazyLock::new(|| read(include_str!("../data/tasks.txt")));
static FOR_POWERSHELL: LazyLock<Vec<Task>> =
    LazyLock::new(|| read(include_str!("../data/power-tasks.txt")));

fn read(text: &'static str) -> Vec<Task> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split(" | ");
            Some(Task {
                arabic: fields.next()?,
                english: fields.next()?,
                arabic_line: fields.next()?,
                english_line: fields.next()?,
                words: fields.next()?,
            })
        })
        .collect()
}

/// The same command where programs come from `dnf`, as in Fedora. There, one
/// command renews the list of programs and updates them.
#[must_use]
pub fn for_dnf(line: &str) -> String {
    if line == "sudo apt update && sudo apt upgrade" {
        return "sudo dnf upgrade".to_owned();
    }
    let words = line
        .split(' ')
        .map(|word| if word == "apt" { "dnf" } else { word });
    words.collect::<Vec<_>>().join(" ")
}

/// All of them for a shell, the commonest first.
#[must_use]
pub fn tasks(tongue: Tongue) -> &'static [Task] {
    match tongue {
        Tongue::Bash => &TASKS,
        Tongue::PowerShell => &FOR_POWERSHELL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meaning::{PartKind, explain, explain_in};

    #[test]
    fn fedora_has_a_command_for_every_task() {
        assert_eq!(
            for_dnf("sudo apt install '{{program}}'"),
            "sudo dnf install '{{program}}'"
        );
        for task in tasks(Tongue::Bash) {
            let line = for_dnf(&task.line(Language::English));
            assert!(!line.split_whitespace().any(|word| word == "apt"), "{line}");
            for part in explain(&line, Language::Arabic) {
                assert_ne!(part.kind, PartKind::Unknown, "{}: {line}", part.text);
            }
        }
    }

    #[test]
    fn every_task_is_whole_and_its_command_is_known() {
        for (tongue, text) in [
            (Tongue::Bash, include_str!("../data/tasks.txt")),
            (Tongue::PowerShell, include_str!("../data/power-tasks.txt")),
        ] {
            let written = text
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'));
            assert_eq!(written.count(), tasks(tongue).len());
            assert!(tasks(tongue).len() >= 35);
        }
        let both = [Tongue::Bash, Tongue::PowerShell].into_iter();
        let all = both.flat_map(|tongue| tasks(tongue).iter().map(move |task| (tongue, task)));
        for (tongue, task) in all {
            assert!(
                task.title(Language::Arabic)
                    .chars()
                    .any(|c| ('\u{600}'..='\u{6FF}').contains(&c))
            );
            let (arabic, english) = (task.line(Language::Arabic), task.line(Language::English));
            assert_eq!(
                arabic.matches("{{").count(),
                english.matches("{{").count(),
                "{english}"
            );
            // Whoever takes one is told what it does.
            let parts = explain_in(&english, tongue, Language::Arabic);
            assert!(!parts.is_empty(), "{english}");
            for part in parts {
                assert_ne!(part.kind, PartKind::Unknown, "{}: {english}", part.text);
            }
        }
    }
}
