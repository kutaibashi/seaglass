//! What each part of a command means.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use crate::Language;
use crate::line::{Join, Step, Tongue, Word, read};

/// Words in both languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Both {
    arabic: &'static str,
    english: &'static str,
}

impl Both {
    pub(crate) fn in_(self, language: Language) -> &'static str {
        // Some descriptions are only in English.
        if self.arabic.is_empty() {
            return self.english;
        }
        language.of(self.arabic, self.english)
    }
}

pub(crate) struct Choice {
    pub(crate) words: Both,
    /// A word follows it.
    pub(crate) takes: bool,
}

pub(crate) struct Entry {
    pub(crate) words: Both,
    pub(crate) options: HashMap<&'static str, Choice>,
}

/// What a part of a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartKind {
    /// The name of a command.
    Command,
    /// The name of a command that isn't known here.
    Unknown,
    /// How it should do it.
    Choice,
    /// A place such as `~`.
    Place,
    /// What joins two commands.
    Join,
}

/// A part of a line, and what it means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Its bytes in the line.
    pub range: Range<usize>,
    /// How it is written. Of `-rf`, each letter is a part.
    pub text: String,
    /// What it is.
    pub kind: PartKind,
    /// What it means. Empty for what isn't known.
    pub words: String,
}

static BOOK: LazyLock<HashMap<&'static str, Entry>> =
    LazyLock::new(|| parse(include_str!("../data/commands.txt")));

/// From tldr-pages, CC BY 4.0. See `tools/get-descriptions.py`.
static MORE: LazyLock<HashMap<&'static str, Both>> = LazyLock::new(|| {
    let lines = include_str!("../data/tldr.tsv").lines();
    lines
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let (name, english, arabic) = (fields.next()?, fields.next()?, fields.next()?);
            let bare = |words: &'static str| words.trim_end_matches('.');
            let (arabic, english) = (bare(arabic), bare(english));
            Some((name, Both { arabic, english }))
        })
        .collect()
});

pub(crate) fn parse(text: &'static str) -> HashMap<&'static str, Entry> {
    let mut book = HashMap::new();
    let mut name = "";
    for line in text.lines() {
        let mut fields = line.split(" | ").map(str::trim);
        let (Some(names), Some(arabic), Some(english)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if names.starts_with('#') {
            continue;
        }
        let words = Both { arabic, english };
        if !line.starts_with(' ') {
            name = names;
            let options = HashMap::new();
            book.insert(name, Entry { words, options });
        } else if let Some(entry) = book.get_mut(name) {
            for option in names.split(' ') {
                let bare = option.strip_suffix('=');
                let takes = bare.is_some();
                let choice = Choice { words, takes };
                entry.options.insert(bare.unwrap_or(option), choice);
            }
        }
    }
    book
}

/// What the parts of a line mean, for the shell it is written for.
#[must_use]
pub fn explain_in(line: &str, tongue: Tongue, language: Language) -> Vec<Part> {
    match tongue {
        Tongue::Bash => explain(line, language),
        Tongue::PowerShell => crate::power::explain(line, language),
    }
}

/// The commands in a line, by the names they are known by here.
#[must_use]
pub fn names_in(line: &str, tongue: Tongue) -> Vec<String> {
    match tongue {
        Tongue::Bash => names(line),
        Tongue::PowerShell => crate::power::names(line),
    }
}

/// What the parts of a line for Bash mean, in their order. Names of files and other
/// words that speak for themselves are left out.
#[must_use]
pub fn explain(line: &str, language: Language) -> Vec<Part> {
    let mut parts = Vec::new();
    for step in &read(line).steps {
        explain_step(line, step, language, &mut parts);
    }
    parts
}

/// The commands in a line for Bash, by the names they are known by here.
#[must_use]
pub fn names(line: &str) -> Vec<String> {
    let mut names = Vec::new();
    for step in &read(line).steps {
        let mut words = &step.words[..];
        while let Some(found) = name_of(words) {
            names.push(found.name);
            words = if found.leads {
                words.get(found.length..).unwrap_or_default()
            } else {
                &[]
            };
        }
    }
    names
}

struct Name {
    name: String,
    /// How many words it has.
    length: usize,
    /// It runs the command after it, such as `sudo`.
    leads: bool,
}

/// Settings before a command, such as `LANG=C`.
fn is_setting(word: &Word) -> bool {
    word.text.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}

fn name_of(words: &[Word]) -> Option<Name> {
    let settings = words.iter().take_while(|word| is_setting(word)).count();
    let first = words.get(settings)?;
    let name = first.text.rsplit('/').next().unwrap_or_default();
    if name.is_empty() || first.computed {
        return None;
    }
    let leads = matches!(name, "sudo" | "pkexec" | "env" | "time" | "nohup" | "xargs");
    // `git -C place commit`: its own options come first.
    let entry = BOOK.get(name);
    let mut at = settings + 1;
    while let Some(word) = words.get(at).filter(|word| word.text.starts_with('-')) {
        let takes = entry
            .and_then(|entry| entry.options.get(word.text.as_str()))
            .is_some_and(|choice| choice.takes);
        at += 1 + usize::from(takes);
    }
    if !leads && let Some(second) = words.get(at) {
        let both = format!("{name} {}", second.text);
        if BOOK.contains_key(both.as_str()) || MORE.contains_key(both.as_str()) {
            return Some(Name {
                name: both,
                length: at + 1,
                leads,
            });
        }
    }
    Some(Name {
        name: name.to_owned(),
        length: if leads { at } else { settings + 1 },
        leads,
    })
}

fn known(name: &str) -> Option<Both> {
    (BOOK.get(name).map(|entry| entry.words)).or_else(|| MORE.get(name).copied())
}

pub(crate) fn explain_step(line: &str, step: &Step, language: Language, parts: &mut Vec<Part>) {
    let mut words = &step.words[..];
    while let Some(name) = name_of(words) {
        let settings = words.iter().take_while(|word| is_setting(word)).count();
        let own = &words[settings..name.length.min(words.len())];
        let rest = words.get(name.length..).unwrap_or_default();
        let (Some(first), Some(last)) = (own.first(), own.last()) else {
            return;
        };
        let base = name.name.split(' ').next().unwrap_or_default();
        let two = name.name.contains(' ');
        // Options between the two words of a name belong to the first.
        let end = if two { last.range.end } else { first.range.end };
        let meaning = known(&name.name);
        parts.push(Part {
            range: first.range.start..end,
            text: name.name.clone(),
            kind: meaning.map_or(PartKind::Unknown, |_| PartKind::Command),
            words: meaning.map_or_else(String::new, |both| both.in_(language).to_owned()),
        });
        let inner = if two { 1..own.len() - 1 } else { 1..own.len() };
        choices(line, &own[inner], &[base], language, parts);
        if name.leads {
            words = rest;
            continue;
        }
        // `tar xzf` does without the dash.
        let bare = base == "tar" && rest.first().is_some_and(|word| !word.text.starts_with('-'));
        if bare && let Some((word, others)) = rest.split_first() {
            let letters = word.text.chars().map(|letter| format!("-{letter}"));
            let choice = |option: &String| BOOK.get(base)?.options.get(option.as_str());
            let known: Option<Vec<_>> = letters
                .map(|option| Some((option.clone(), choice(&option)?)))
                .collect();
            for (option, choice) in known.unwrap_or_default() {
                parts.push(part_of(word.range.clone(), option, choice, language));
            }
            choices(line, others, &[base], language, parts);
        } else {
            choices(line, rest, &[&name.name, base], language, parts);
        }
        break;
    }
    for (join, range, _) in &step.files {
        parts.push(join_part(line, *join, range, language));
    }
    if let Some((join, range)) = &step.joined
        && *join != Join::Then
    {
        parts.push(join_part(line, *join, range, language));
    }
}

pub(crate) fn part_of(
    range: Range<usize>,
    text: String,
    choice: &Choice,
    language: Language,
) -> Part {
    Part {
        range,
        text,
        kind: PartKind::Choice,
        words: choice.words.in_(language).to_owned(),
    }
}

/// Explains the options in some words, with what the first of `names` says of
/// them, or else the next.
fn choices(line: &str, words: &[Word], names: &[&str], language: Language, parts: &mut Vec<Part>) {
    let find = |option: &str| (names.iter()).find_map(|name| BOOK.get(*name)?.options.get(option));
    let mut words = words.iter().peekable();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        let written = |to: usize| line[word.range.start..to].to_owned();
        if let Some(choice) = find(text) {
            let end = match words.next_if(|_| choice.takes) {
                Some(value) => value.range.end,
                None => word.range.end,
            };
            parts.push(part_of(
                word.range.start..end,
                written(end),
                choice,
                language,
            ));
        } else if let Some((option, _)) = text.split_once('=')
            && let Some(choice) = find(option)
        {
            let end = word.range.end;
            parts.push(part_of(word.range.clone(), written(end), choice, language));
        } else if text.starts_with("--") && text.len() > 2 {
            // A long one that isn't in the list.
        } else if let Some(letters) = text.strip_prefix('-').filter(|rest| !rest.is_empty()) {
            for (at, letter) in letters.char_indices() {
                let option = format!("-{letter}");
                let Some(choice) = find(&option) else {
                    // The rest may be a value, as in `-n5`.
                    break;
                };
                let after = &letters[at + letter.len_utf8()..];
                if choice.takes {
                    let value = if after.is_empty() { words.next() } else { None };
                    let end = value.map_or(word.range.end, |value| value.range.end);
                    let shown = value.map_or_else(
                        || format!("{option}{after}"),
                        |value| format!("{option} {}", &line[value.range.clone()]),
                    );
                    parts.push(part_of(word.range.start..end, shown, choice, language));
                    break;
                }
                parts.push(part_of(word.range.clone(), option, choice, language));
            }
        } else if let Some(words) = place(text, word, language) {
            parts.push(Part {
                range: word.range.clone(),
                text: text.to_owned(),
                kind: PartKind::Place,
                words: words.to_owned(),
            });
        }
    }
}

/// Places whose signs nobody can know who wasn't told.
pub(crate) fn place(text: &str, word: &Word, language: Language) -> Option<&'static str> {
    Some(match text {
        "~" | "~/" => language.of("مجلدك الشخصي", "your home folder"),
        ".." | "../" => language.of("المجلد الذي فوق هذا", "the folder above this one"),
        "." | "./" => language.of("هذا المجلد", "this folder"),
        "/" => language.of("الجهاز كله", "the whole computer"),
        "*" | "./*" if word.pattern => {
            language.of("كل ما في هذا المجلد", "everything in this folder")
        }
        _ => return None,
    })
}

pub(crate) fn join_part(line: &str, join: Join, range: &Range<usize>, language: Language) -> Part {
    let words = match join {
        Join::Pipe => language.of("ويمرّر الناتج إلى", "and hands what it prints to"),
        Join::And => language.of("وإذا نجح", "and if that went well"),
        Join::Or => language.of("وإذا فشل", "and if that failed"),
        Join::Then => language.of("ثم", "and then"),
        Join::Behind => language.of(
            "في الخلفية، وتستطيع متابعة الكتابة",
            "behind the scenes, while you go on",
        ),
        Join::Into => language.of(
            "ويكتب الناتج في هذا الملف بدل ما فيه",
            "and writes what it prints into this file, in place of what was there",
        ),
        Join::Onto => language.of(
            "ويضيف الناتج إلى آخر هذا الملف",
            "and adds what it prints to the end of this file",
        ),
        Join::From => language.of("ويقرأ من هذا الملف", "and reads from this file"),
        Join::Errors => language.of("ويكتب الأخطاء هنا", "and writes errors here"),
    };
    Part {
        range: range.clone(),
        text: line[range.clone()].to_owned(),
        kind: PartKind::Join,
        words: words.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(line: &str) -> Vec<(String, String)> {
        (explain(line, Language::English).into_iter())
            .map(|part| (part.text, part.words))
            .collect()
    }

    fn texts(line: &str) -> Vec<String> {
        told(line).into_iter().map(|(text, _)| text).collect()
    }

    #[test]
    fn each_part_is_explained() {
        assert_eq!(
            told("rm -rf old"),
            [
                ("rm".into(), "deletes for good, not into the bin".into()),
                ("-r".into(), "folders with everything in them".into()),
                ("-f".into(), "without asking".into()),
            ]
        );
        let arabic = explain("ls -la ~", Language::Arabic);
        assert_eq!(arabic[0].words, "يعرض ما في المجلد");
        assert_eq!(arabic[3].words, "مجلدك الشخصي");
    }

    #[test]
    fn a_name_can_have_two_words() {
        assert_eq!(
            texts("git commit -am 'first try'"),
            ["git commit", "-a", "-m 'first try'"]
        );
        assert_eq!(texts("git -C ../site status"), ["git status", "-C ../site"]);
        assert_eq!(
            texts("sudo apt install -y vlc"),
            ["sudo", "apt install", "-y"]
        );
    }

    #[test]
    fn options_keep_their_values() {
        assert_eq!(texts("tail -n 20 -f a.log"), ["tail", "-n 20", "-f"]);
        assert_eq!(texts("head -n5 a"), ["head", "-n5"]);
        assert_eq!(texts("head --lines=5 a"), ["head", "--lines=5"]);
        assert_eq!(
            texts("tar -xzf a.tgz -C b"),
            ["tar", "-x", "-z", "-f a.tgz", "-C b"]
        );
        assert_eq!(texts("tar xzf a.tgz"), ["tar", "-x", "-z", "-f"]);
        assert_eq!(
            texts("find . -name '*.md' -delete"),
            ["find", ".", "-name '*.md'", "-delete"]
        );
    }

    #[test]
    fn joined_commands_are_told_one_after_the_other() {
        assert_eq!(
            texts("cat a | grep -i b > c"),
            ["cat", "|", "grep", "-i", ">"]
        );
        assert_eq!(texts("mkdir a && cd a"), ["mkdir", "&&", "cd"]);
    }

    #[test]
    fn what_is_not_known_is_called_so() {
        let parts = explain("frobnicate -x", Language::Arabic);
        assert_eq!(parts.len(), 1);
        assert_eq!(
            (parts[0].kind, parts[0].words.as_str()),
            (PartKind::Unknown, "")
        );
        // An option that isn't in the list is left out, never guessed.
        assert_eq!(texts("ls --hyperlink"), ["ls"]);
    }

    #[test]
    fn other_commands_come_from_the_pages() {
        let parts = explain("ffmpeg -i a.mov", Language::Arabic);
        assert_eq!(parts[0].kind, PartKind::Command);
        assert!(!parts[0].words.is_empty());
        assert!(MORE.len() > 3000);
    }

    #[test]
    fn commands_have_names_to_count_them_by() {
        assert_eq!(
            names("sudo apt update && git -C a push -f"),
            ["sudo", "apt update", "git push"]
        );
        assert_eq!(names("LANG=C /usr/bin/ls"), ["ls"]);
        assert_eq!(names("$EDITOR a"), Vec::<String>::new());
    }

    #[test]
    fn the_book_is_whole() {
        let text = include_str!("../data/commands.txt");
        let is_arabic = |words: &str| words.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c));
        let mut seen = std::collections::HashSet::new();
        for line in text
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let fields: Vec<_> = line.split(" | ").collect();
            assert_eq!(fields.len(), 3, "{line}");
            assert!(is_arabic(fields[1]) && !is_arabic(fields[2]), "{line}");
            assert!(
                !fields[1].ends_with('.') && !fields[2].ends_with('.'),
                "{line}"
            );
            assert!(
                line.starts_with(' ') || seen.insert(fields[0]),
                "twice: {line}"
            );
        }
        assert!(BOOK.len() > 150, "{}", BOOK.len());
    }

    #[test]
    fn no_line_brings_it_down() {
        for line in [
            "", " ", "|", ">", "sudo", "sudo -u", "git", "git -C", "tar", "tar -", "-", "&&&&",
            "'", "$(", "A=1", "rm -", "head -n", "é -ü",
        ] {
            for part in explain(line, Language::Arabic) {
                assert!(line.get(part.range).is_some(), "{line}");
            }
            assert!(names(line).len() < 9, "{line}");
        }
    }
}
