//! What people want to do, and the command for it.

use std::sync::LazyLock;

use crate::Language;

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

static TASKS: LazyLock<Vec<Task>> = LazyLock::new(|| {
    let lines = include_str!("../data/tasks.txt").lines();
    lines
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
});

/// Where the programs of a system come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Ubuntu, Debian.
    Apt,
    /// Fedora.
    Dnf,
    /// Arch.
    Pacman,
}

/// The same command with what a system gets its programs from.
#[must_use]
pub fn for_source(line: &str, source: Source) -> String {
    match source {
        Source::Apt => line.to_owned(),
        Source::Dnf => for_dnf(line),
        Source::Pacman => for_pacman(line),
    }
}

/// Arch updates everything at once. Renewing the list alone would break things
/// there.
fn for_pacman(line: &str) -> String {
    if line == "sudo apt update && sudo apt upgrade" {
        return "sudo pacman -Syu".to_owned();
    }
    let known = [
        ("apt install", "pacman -S"),
        ("apt remove", "pacman -Rs"),
        ("apt search", "pacman -Ss"),
    ];
    let same = known.iter().find(|(apt, _)| line.contains(apt));
    same.map_or_else(
        || line.to_owned(),
        |(apt, pacman)| line.replacen(apt, pacman, 1),
    )
}

/// One command renews the list of programs and updates them.
fn for_dnf(line: &str) -> String {
    if line == "sudo apt update && sudo apt upgrade" {
        return "sudo dnf upgrade".to_owned();
    }
    let words = line
        .split(' ')
        .map(|word| if word == "apt" { "dnf" } else { word });
    words.collect::<Vec<_>>().join(" ")
}

/// All of them, the commonest first.
#[must_use]
pub fn tasks() -> &'static [Task] {
    &TASKS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meaning::{PartKind, explain};

    #[test]
    fn fedora_has_a_command_for_every_task() {
        assert_eq!(
            for_dnf("sudo apt install '{{program}}'"),
            "sudo dnf install '{{program}}'"
        );
        for task in tasks() {
            let line = for_dnf(&task.line(Language::English));
            assert!(!line.split_whitespace().any(|word| word == "apt"), "{line}");
            for part in explain(&line, Language::Arabic) {
                assert_ne!(part.kind, PartKind::Unknown, "{}: {line}", part.text);
            }
        }
    }

    #[test]
    fn arch_has_a_command_for_every_task() {
        let arch = |line: &str| for_source(line, Source::Pacman);
        assert_eq!(
            arch("sudo apt install '{{program}}'"),
            "sudo pacman -S '{{program}}'"
        );
        assert_eq!(
            arch("sudo apt update && sudo apt upgrade"),
            "sudo pacman -Syu"
        );
        for task in tasks() {
            let line = arch(&task.line(Language::English));
            assert!(!line.split_whitespace().any(|word| word == "apt"), "{line}");
            let parts = explain(&line, Language::Arabic);
            for part in &parts {
                assert_ne!(part.kind, PartKind::Unknown, "{}: {line}", part.text);
            }
            // The letters say what it does, so they are explained, too.
            let of_pacman = line.contains("pacman");
            assert!(
                !of_pacman || parts.iter().any(|part| part.kind == PartKind::Choice),
                "{line}"
            );
        }
    }

    #[test]
    fn every_task_is_whole_and_its_command_is_known() {
        let text = include_str!("../data/tasks.txt");
        let written = text
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        assert_eq!(written.count(), tasks().len());
        assert!(tasks().len() >= 35);
        for task in tasks() {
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
            let parts = explain(&english, Language::Arabic);
            assert!(!parts.is_empty(), "{english}");
            for part in parts {
                assert_ne!(part.kind, PartKind::Unknown, "{}: {english}", part.text);
            }
        }
    }
}
