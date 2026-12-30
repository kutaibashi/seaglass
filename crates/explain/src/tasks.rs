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
