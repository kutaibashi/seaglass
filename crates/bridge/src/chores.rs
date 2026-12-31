//! Finds the task somebody means, however they put it.

use explain::Language;
use explain::line::Tongue;
use explain::tasks::{Source, for_source, tasks};
use find::fold;

use crate::ffi::TaskData;

/// Words that say nothing about what is wanted.
const EMPTY: [&str; 40] = [
    "a",
    "an",
    "the",
    "i",
    "me",
    "my",
    "to",
    "do",
    "how",
    "can",
    "want",
    "please",
    "of",
    "in",
    "on",
    "is",
    "it",
    "and",
    "with",
    "for",
    "كيف",
    "اريد",
    "ان",
    "في",
    "من",
    "الى",
    "على",
    "عن",
    "هل",
    "ما",
    "هذا",
    "هذه",
    "لي",
    "بدي",
    "ممكن",
    "استطيع",
    "يمكن",
    "احد",
    "شيء",
    "اي",
];

/// How well a word fits a task: by what it is called, or by what it is about.
const CALLED: u32 = 3;
const ABOUT: u32 = 2;

/// The tasks that fit, the best first, with the commands of this system.
pub(crate) fn chores(
    wanted: &str,
    language: Language,
    tongue: Tongue,
    source: Source,
) -> Vec<TaskData> {
    let known: Vec<_> = tasks(tongue)
        .iter()
        .map(|task| {
            let both = [Language::Arabic, Language::English];
            let called: Vec<_> = both
                .iter()
                .flat_map(|language| words(task.title(*language)))
                .collect();
            // Some know the command, but not how to write the rest of it.
            let names = explain::meaning::names_in(&task.line(Language::English), tongue).join(" ");
            (called, words(&format!("{} {names}", task.words)))
        })
        .collect();
    let hits = |word: &str| -> Vec<u32> {
        let among = |words: &[String]| words.iter().any(|known| fits(word, known));
        let hit = |(called, about): &(Vec<String>, Vec<String>)| match (among(called), among(about))
        {
            (true, _) => CALLED,
            (_, true) => ABOUT,
            _ => 0,
        };
        known.iter().map(hit).collect()
    };
    let wanted: Vec<_> = words(wanted).iter().map(|word| hits(word)).collect();
    let mut found: Vec<_> = (tasks(tongue).iter().enumerate())
        .filter_map(|(at, task)| {
            let mine = wanted.iter().filter(|hits| hits[at] > 0).count();
            // A word that fits many tasks, such as "file", says little.
            let score = |hits: &Vec<u32>| {
                let many = hits.iter().filter(|hit| **hit > 0).count();
                let many = u32::try_from(many.max(1)).unwrap_or(u32::MAX);
                1000 * hits[at] / many
            };
            let score: u32 = wanted.iter().map(score).sum();
            (mine * 2 >= wanted.len()).then_some((score, task))
        })
        .collect();
    // In their own order where they fit equally well.
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    (found.into_iter())
        .map(|(_, task)| TaskData {
            title: task.title(language).to_owned(),
            line: for_source(&task.line(language), source),
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {
    let text = fold(text);
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    words
        .map(|word| {
            word.strip_prefix("ال")
                .filter(|rest| rest.chars().count() > 2)
                .unwrap_or(word)
        })
        .filter(|word| !word.is_empty() && !EMPTY.contains(word))
        .map(str::to_owned)
        .collect()
}

/// Whether two words are about the same, whatever stands before or behind them.
fn fits(word: &str, known: &str) -> bool {
    begins(word, known) || begins(bare(word), bare(known))
}

fn begins(word: &str, known: &str) -> bool {
    let short = word.chars().count().min(known.chars().count());
    word == known || (short >= 3 && (known.starts_with(word) || word.starts_with(known)))
}

/// An Arabic word without the letter that says who does it, as in "I delete".
fn bare(word: &str) -> &str {
    let rest = word.strip_prefix(['ا', 'ن', 'ي', 'ت', 'ل', 'ب', 'و', 'ف']);
    rest.filter(|rest| rest.chars().count() >= 3)
        .unwrap_or(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(wanted: &str) -> String {
        let found = chores(wanted, Language::English, Tongue::Bash, Source::Apt);
        found
            .first()
            .map_or_else(String::new, |task| task.line.clone())
    }

    #[test]
    fn people_find_it_in_their_own_words() {
        for (wanted, line) in [
            ("unzip", "unzip"),
            ("how do I unpack a zip file", "unzip"),
            ("فك ضغط", "unzip"),
            ("delete a file", "gio trash"),
            ("أريد أن أحذف ملف", "gio trash"),
            ("حذف", "gio trash"),
            ("make folder", "mkdir"),
            ("إنشاء مجلد", "mkdir"),
            ("rename", "mv"),
            ("install", "sudo apt install"),
            ("تثبيت برنامج", "sudo apt install"),
            ("disk space", "df"),
            ("كم المساحة الباقية", "df"),
            ("claude", "claude"),
        ] {
            assert!(
                first(wanted).starts_with(line),
                "{wanted}: {}",
                first(wanted)
            );
        }
    }

    #[test]
    fn every_system_gets_its_own_commands() {
        for (source, line) in [
            (Source::Apt, "sudo apt install '{{program}}'"),
            (Source::Dnf, "sudo dnf install '{{program}}'"),
            (Source::Pacman, "sudo pacman -S '{{program}}'"),
        ] {
            let found = chores("install a program", Language::English, Tongue::Bash, source);
            assert_eq!(found[0].line, line);
        }
    }

    #[test]
    fn what_nobody_offers_is_not_found() {
        assert_eq!(
            chores(
                "quantum banana",
                Language::Arabic,
                Tongue::Bash,
                Source::Apt
            ),
            []
        );
        // Without words, all of them are there.
        assert_eq!(
            chores("", Language::Arabic, Tongue::Bash, Source::Apt).len(),
            tasks(Tongue::Bash).len()
        );
        assert!(
            chores("", Language::Arabic, Tongue::Bash, Source::Apt)[0]
                .title
                .starts_with("أعرض")
        );
    }
}
