//! One small file with what was said and what was run.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

use arabic::letters::is_mark;
use serde::{Deserialize, Serialize};

use crate::fold::{Rank, Wanted, fold};

/// Older commands are forgotten.
const MOST_COMMANDS: usize = 20_000;
/// Longer lines are cut around what fits. In letters.
const LONGEST_LINE: usize = 200;
/// How much stays in front of it.
const BEFORE: usize = 60;
/// The file is written anew when this much of it is outdated, and half of it.
const MOST_WASTE: usize = 1024 * 1024;

/// One conversation of one account.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Source {
    /// The command of its program, or empty for Claude Code.
    pub assistant: String,
    /// The folder of the account.
    pub account: PathBuf,
    /// The name of the conversation.
    pub conversation: String,
}

/// What a conversation is to the person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The person talks there.
    #[default]
    Chat,
    /// A command was given the question.
    Run,
    /// A helper that its program began. Nobody looks for it.
    Helper,
}

/// One thing that was said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// By the person, not by the AI.
    pub by_person: bool,
    /// When, in seconds since 1970.
    pub at: i64,
    /// The words.
    pub text: String,
}

/// What is new in a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    /// Which one.
    pub source: Source,
    /// What it is, if this part told.
    pub kind: Option<Kind>,
    /// The folder it belongs to, if this part told.
    pub folder: Option<PathBuf>,
    /// What it is about, if this part told.
    pub title: Option<String>,
    /// How far its file has been read now.
    pub read: u64,
    /// When the file last changed.
    pub changed: i64,
    /// What was said.
    pub said: Vec<Said>,
}

/// A command that was run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    /// The command.
    pub line: String,
    /// Where, if that is known.
    pub folder: Option<PathBuf>,
    /// When, in seconds since 1970. 0 when that is not known.
    pub at: i64,
    /// How it ended, if that is known.
    pub code: Option<i32>,
    /// How many seconds it took.
    pub took: u32,
}

/// A piece of a text that fits, and where.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Excerpt {
    /// One line of it.
    pub text: String,
    /// The parts that fit.
    pub marks: Vec<Range<usize>>,
}

/// A conversation that fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkFound {
    /// Which one.
    pub source: Source,
    /// Another AI or a command asked there, not the person.
    pub is_call: bool,
    /// The folder it belongs to. Empty for a call where that is not known.
    pub folder: PathBuf,
    /// What it is about. Without a title, the first thing the person said.
    pub title: Excerpt,
    /// The best line in it. Empty when only the title fits.
    pub line: Excerpt,
    /// When it last changed.
    pub at: i64,
    /// How well it fits.
    pub rank: Rank,
}

/// A command that fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RanFound {
    /// Its last run.
    pub ran: Ran,
    /// The parts of it that fit.
    pub marks: Vec<Range<usize>>,
    /// How well it fits.
    pub rank: Rank,
}

/// What was said and what was run, in memory and in a file.
#[derive(Debug, Default)]
pub struct Store {
    path: PathBuf,
    /// `None` when it can't be written, or another program does so.
    file: Option<File>,
    /// What says on Windows that the file is taken.
    lock: Option<File>,
    /// How long the file is, and how much of that is outdated.
    size: usize,
    waste: usize,
    talks: HashMap<Source, Talk>,
    /// By the time of the last run, and in order.
    commands: BTreeMap<When, Command>,
    whens: HashMap<String, When>,
    order: u64,
    history: bool,
}

type When = (i64, u64);

#[derive(Debug, Default)]
struct Talk {
    kind: Kind,
    folder: PathBuf,
    title: Option<(String, String)>,
    read: u64,
    changed: i64,
    said: Vec<(Said, String)>,
}

#[derive(Debug)]
struct Command {
    ran: Ran,
    folded: String,
}

/// One line of the file.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Record<'a> {
    Talk {
        #[serde(default, skip_serializing_if = "is_claude")]
        assistant: Cow<'a, str>,
        account: Cow<'a, Path>,
        conversation: Cow<'a, str>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<Kind>,
        folder: Option<Cow<'a, Path>>,
        title: Option<Cow<'a, str>>,
        read: u64,
        changed: i64,
        said: Vec<(bool, i64, Cow<'a, str>)>,
    },
    Gone {
        #[serde(default, skip_serializing_if = "is_claude")]
        assistant: Cow<'a, str>,
        account: Cow<'a, Path>,
        conversation: Cow<'a, str>,
    },
    Ran {
        line: Cow<'a, str>,
        folder: Option<Cow<'a, Path>>,
        at: i64,
        code: Option<i32>,
        took: u32,
    },
    History {
        lines: Vec<Cow<'a, str>>,
    },
}

/// As it was written before there were others.
fn is_claude(assistant: &str) -> bool {
    assistant.is_empty()
}

impl Store {
    /// Opens the file, or begins one. Damaged lines are left out. When another
    /// program has it open, this one only reads.
    #[must_use]
    pub fn open(file: &Path) -> Self {
        let mut store = Self {
            path: file.to_owned(),
            ..Self::default()
        };
        let mut bytes = Vec::new();
        // Without a file it still works, until the program ends.
        let opened = open(file).and_then(|mut opened| {
            opened.read_to_end(&mut bytes)?;
            Ok(opened)
        });
        store.size = bytes.len();
        for line in bytes.split(|byte| *byte == b'\n') {
            if let Ok(record) = serde_json::from_slice(line) {
                store.apply(record, line.len());
            }
        }
        store.take(opened);
        if bytes.last().is_some_and(|byte| *byte != b'\n') {
            // Otherwise the next record would be lost with the damaged one.
            store.append(b"\n");
        }
        store
    }

    /// How far a conversation has been read, and when it had last changed.
    #[must_use]
    pub fn place(&self, source: &Source) -> Option<(u64, i64)> {
        let talk = self.talks.get(source)?;
        Some((talk.read, talk.changed))
    }

    /// What a conversation is, and what it is called.
    #[must_use]
    pub fn known_as(&self, source: &Source) -> Option<(Kind, Option<&str>)> {
        let talk = self.talks.get(source)?;
        let title = talk.title.as_ref().map(|(title, _)| &**title);
        Some((talk.kind, title))
    }

    /// All conversations it knows.
    pub fn sources(&self) -> impl Iterator<Item = &Source> {
        self.talks.keys()
    }

    /// Adds what is new in a conversation.
    pub fn add(&mut self, news: News) {
        let said = news.said.iter();
        let size = self.write(&Record::Talk {
            assistant: Cow::Borrowed(&news.source.assistant),
            account: Cow::Borrowed(&news.source.account),
            conversation: Cow::Borrowed(&news.source.conversation),
            kind: news.kind,
            folder: news.folder.as_deref().map(Cow::Borrowed),
            title: news.title.as_deref().map(Cow::Borrowed),
            read: news.read,
            changed: news.changed,
            said: said
                .map(|said| (said.by_person, said.at, Cow::Borrowed(&*said.text)))
                .collect(),
        });
        self.learn(news, size);
        self.tidy();
    }

    /// Forgets a conversation.
    pub fn forget(&mut self, source: &Source) {
        self.write(&Record::Gone {
            assistant: Cow::Borrowed(&source.assistant),
            account: Cow::Borrowed(&source.account),
            conversation: Cow::Borrowed(&source.conversation),
        });
        self.unlearn(source);
        self.tidy();
    }

    /// Adds a command.
    pub fn ran(&mut self, ran: Ran) {
        self.write(&Record::of(&ran));
        self.remember(ran);
        self.tidy();
    }

    /// Whether the history of the shell was taken in.
    #[must_use]
    pub fn has_history(&self) -> bool {
        self.history
    }

    /// Takes in the history of the shell, the oldest command first.
    pub fn take_history(&mut self, lines: Vec<String>) {
        self.write(&Record::History {
            lines: lines.iter().map(|line| Cow::Borrowed(&**line)).collect(),
        });
        self.recall(lines);
    }

    /// Forgets everything, in memory and in the file.
    pub fn clear(&mut self) {
        self.talks.clear();
        self.commands.clear();
        self.whens.clear();
        if self.file.is_none() {
            // It was given up when the disk was full.
            self.take(open(&self.path));
        }
        if self.rewrite() {
            return;
        }
        // Emptying the file needs no room.
        let emptied = self.file.as_ref().map(|file| file.set_len(0));
        if let Some(Ok(())) = emptied {
            self.size = 0;
            if self.history {
                self.write(&Record::History { lines: Vec::new() });
            }
        }
    }

    /// The latest chats of the person. `calls` are no chats, whatever else is known
    /// of them.
    #[must_use]
    pub fn latest(&self, calls: &HashSet<Source>, most: usize) -> Vec<TalkFound> {
        let (mut found, _) = self.talks(None, calls, most);
        found.retain(|found| !found.is_call);
        found
    }

    /// The conversations that fit, and how many there are in all. Chats come before
    /// calls, and the best first. Without a wish, the latest.
    #[must_use]
    pub fn talks(
        &self,
        wanted: Option<&Wanted>,
        calls: &HashSet<Source>,
        most: usize,
    ) -> (Vec<TalkFound>, usize) {
        let mut found: Vec<_> = self
            .talks
            .iter()
            .filter(|(source, talk)| talk.is_shown(source))
            .filter_map(|(source, talk)| {
                let (rank, titled, said) = talk.fits(wanted)?;
                let is_call = talk.kind == Kind::Run || calls.contains(source);
                let order = (is_call, rank, !titled, Reverse(talk.changed));
                Some((order, source, talk, said))
            })
            .collect();
        found.sort_unstable_by(|(one, source, ..), (other, its, ..)| {
            let name = || source.conversation.cmp(&its.conversation);
            one.cmp(other).then_with(name)
        });
        let many = found.len();
        found.truncate(most);
        let found = (found.into_iter())
            .map(|((is_call, rank, _, at), source, talk, said)| TalkFound {
                source: source.clone(),
                is_call,
                folder: talk.folder.clone(),
                title: Excerpt::of(talk.name(), wanted),
                line: said.map_or_else(Excerpt::default, |said| Excerpt::of(&said.text, wanted)),
                at: at.0,
                rank,
            })
            .collect();
        (found, many)
    }

    /// What a person who typed this may want to run, the likeliest first: what
    /// begins so and ran in the same folder, then elsewhere. Commands that
    /// weren't found are left out. Says whether each ran there.
    #[must_use]
    pub fn guesses(&self, begin: &str, folder: &Path, most: usize) -> Vec<(String, bool)> {
        let fits = |ran: &&Ran| {
            ran.line.starts_with(begin)
                && ran.line != begin
                && ran.code != Some(127)
                && !ran.line.contains(char::is_control)
        };
        let is_here = |ran: &&Ran| ran.folder.as_deref() == Some(folder);
        let latest = || self.commands.values().rev().map(|command| &command.ran);
        let here = latest().filter(fits).filter(is_here);
        let elsewhere = latest().filter(fits).filter(|ran| !is_here(ran));
        here.map(|ran| (ran, true))
            .chain(elsewhere.map(|ran| (ran, false)))
            .take(most)
            .map(|(ran, here)| (ran.line.clone(), here))
            .collect()
    }

    /// The commands that fit, the best first. Without a wish, the latest.
    #[must_use]
    pub fn commands(&self, wanted: Option<&Wanted>, most: usize) -> Vec<RanFound> {
        self.commands_counted(wanted, most).0
    }

    /// The same, and how many there are in all.
    #[must_use]
    pub fn commands_counted(&self, wanted: Option<&Wanted>, most: usize) -> (Vec<RanFound>, usize) {
        let latest = self.commands.values().rev();
        let Some(wanted) = wanted else {
            let found = latest.take(most).map(|command| RanFound {
                ran: command.ran.clone(),
                marks: Vec::new(),
                rank: Rank::Exact,
            });
            return (found.collect(), self.commands.len());
        };
        let mut found: Vec<_> = latest
            .filter_map(|command| {
                let rank = wanted.rank(&command.ran.line, &command.folded)?;
                Some((rank, command))
            })
            .collect();
        // Those that fit equally well stay in order.
        found.sort_by_key(|(rank, _)| *rank);
        let many = found.len();
        found.truncate(most);
        let found = (found.into_iter())
            .map(|(rank, command)| RanFound {
                ran: command.ran.clone(),
                marks: wanted.marks(&command.ran.line),
                rank,
            })
            .collect();
        (found, many)
    }

    fn apply(&mut self, record: Record<'_>, size: usize) {
        match record {
            Record::Talk {
                assistant,
                account,
                conversation,
                kind,
                folder,
                title,
                read,
                changed,
                said,
            } => {
                let news = News {
                    kind,
                    source: Source {
                        assistant: assistant.into_owned(),
                        account: account.into_owned(),
                        conversation: conversation.into_owned(),
                    },
                    folder: folder.map(Cow::into_owned),
                    title: title.map(Cow::into_owned),
                    read,
                    changed,
                    said: said
                        .into_iter()
                        .map(|(by_person, at, text)| Said {
                            by_person,
                            at,
                            text: text.into_owned(),
                        })
                        .collect(),
                };
                self.learn(news, size);
            }
            Record::Gone {
                assistant,
                account,
                conversation,
            } => self.unlearn(&Source {
                assistant: assistant.into_owned(),
                account: account.into_owned(),
                conversation: conversation.into_owned(),
            }),
            Record::Ran {
                line,
                folder,
                at,
                code,
                took,
            } => self.remember(Ran {
                line: line.into_owned(),
                folder: folder.map(Cow::into_owned),
                at,
                code,
                took,
            }),
            Record::History { lines } => {
                self.recall(lines.into_iter().map(Cow::into_owned).collect());
            }
        }
    }

    /// Takes over what a record of so many bytes says.
    fn learn(&mut self, news: News, size: usize) {
        if self.talks.contains_key(&news.source) {
            // Of a later record, only the words are needed when all is one.
            let words = news.said.iter().map(|said| said.text.len());
            self.waste += size.saturating_sub(words.sum());
        }
        let talk = self.talks.entry(news.source).or_default();
        talk.kind = news.kind.unwrap_or(talk.kind);
        if let Some(folder) = news.folder.filter(|_| talk.folder.as_os_str().is_empty()) {
            talk.folder = folder;
        }
        if let Some(title) = news.title {
            let folded = fold(&title);
            talk.title = Some((title, folded));
        }
        (talk.read, talk.changed) = (news.read, news.changed);
        talk.said.extend(news.said.into_iter().map(|said| {
            let folded = fold(&said.text);
            (said, folded)
        }));
    }

    fn unlearn(&mut self, source: &Source) {
        if let Some(talk) = self.talks.remove(source) {
            let words = talk.said.iter().map(|(said, _)| said.text.len());
            self.waste += words.sum::<usize>();
        }
    }

    fn remember(&mut self, ran: Ran) {
        self.order += 1;
        let when = (ran.at, self.order);
        if let Some(before) = self.whens.insert(ran.line.clone(), when) {
            self.commands.remove(&before);
            self.waste += ran.line.len();
        }
        let folded = fold(&ran.line);
        self.commands.insert(when, Command { ran, folded });
        if self.commands.len() > MOST_COMMANDS
            && let Some((_, oldest)) = self.commands.pop_first()
        {
            self.whens.remove(&oldest.ran.line);
            self.waste += oldest.ran.line.len();
        }
    }

    fn recall(&mut self, lines: Vec<String>) {
        self.history = true;
        for line in lines {
            // The own runs of this program tell more.
            if self.whens.get(&line).is_none_or(|(at, _)| *at == 0) {
                self.remember(Ran {
                    line,
                    folder: None,
                    at: 0,
                    code: None,
                    took: 0,
                });
            }
        }
    }

    /// Returns how many bytes that took.
    fn write(&mut self, record: &Record<'_>) -> usize {
        // A path that is no text can't be written. It is known until the end.
        let Ok(mut line) = serde_json::to_vec(record) else {
            return 0;
        };
        line.push(b'\n');
        self.append(&line);
        line.len()
    }

    /// Keeps the file for this store alone, unless another program has it.
    fn take(&mut self, file: io::Result<File>) {
        self.file = file.ok().filter(|file| {
            if !cfg!(windows) {
                return file.try_lock().is_ok();
            }
            // Windows lets nobody read what is locked, so there it is a file beside it.
            if self.lock.is_none() {
                let lock = open(&self.path.with_extension("lock")).ok();
                self.lock = lock.filter(|lock| lock.try_lock().is_ok());
            }
            self.lock.is_some()
        });
    }

    fn append(&mut self, bytes: &[u8]) {
        if let Some(file) = &mut self.file {
            self.size += bytes.len();
            if file.write_all(bytes).is_err() {
                // The disk may be full. Half a line is damaged for good.
                self.file = None;
            }
        }
    }

    fn tidy(&mut self) {
        if self.waste > MOST_WASTE && self.waste * 2 > self.size {
            self.rewrite();
        }
    }

    /// Writes the file anew with what is known. Returns whether that worked.
    fn rewrite(&mut self) -> bool {
        self.waste = 0;
        if self.file.is_none() {
            return false;
        }
        let draft = self.path.with_extension("draft");
        let written = self.write_all(&draft).and_then(|file| {
            // Nobody else may take it once it has its name.
            if !cfg!(windows) {
                file.try_lock()?;
            }
            std::fs::rename(&draft, &self.path)?;
            let size = file.metadata()?.len();
            Ok((file, usize::try_from(size).unwrap_or(usize::MAX)))
        });
        let Ok((file, size)) = written else {
            return false;
        };
        self.file = Some(file);
        self.size = size;
        true
    }

    fn write_all(&self, draft: &Path) -> io::Result<File> {
        // One left behind by a crash may be there.
        let _none = std::fs::remove_file(draft).is_err();
        let mut file = BufWriter::new(open(draft)?);
        let mut write = |record: &Record<'_>| -> io::Result<()> {
            if let Ok(line) = serde_json::to_vec(record) {
                file.write_all(&line)?;
                file.write_all(b"\n")?;
            }
            Ok(())
        };
        if self.history {
            let old = self.commands.values().take_while(|old| old.ran.at == 0);
            write(&Record::History {
                lines: old.map(|old| Cow::Borrowed(&*old.ran.line)).collect(),
            })?;
        }
        for command in self.commands.values() {
            if !self.history || command.ran.at != 0 {
                write(&Record::of(&command.ran))?;
            }
        }
        for (source, talk) in &self.talks {
            let title = talk.title.as_ref();
            write(&Record::Talk {
                assistant: Cow::Borrowed(&source.assistant),
                account: Cow::Borrowed(&source.account),
                conversation: Cow::Borrowed(&source.conversation),
                kind: Some(talk.kind).filter(|kind| *kind != Kind::Chat),
                folder: Some(Cow::Borrowed(&talk.folder)),
                title: title.map(|(title, _)| Cow::Borrowed(&**title)),
                read: talk.read,
                changed: talk.changed,
                said: (talk.said.iter())
                    .map(|(said, _)| (said.by_person, said.at, Cow::Borrowed(&*said.text)))
                    .collect(),
            })?;
        }
        file.into_inner().map_err(io::IntoInnerError::into_error)
    }
}

/// Opens a file only its owner can read, to read all of it and add to it.
fn open(file: &Path) -> io::Result<File> {
    if let Some(folder) = file.parent() {
        private::folder(folder)?;
    }
    private::file()
        .read(true)
        .append(true)
        .create(true)
        .open(file)
}

impl<'a> Record<'a> {
    fn of(ran: &'a Ran) -> Self {
        Self::Ran {
            line: Cow::Borrowed(&ran.line),
            folder: ran.folder.as_deref().map(Cow::Borrowed),
            at: ran.at,
            code: ran.code,
            took: ran.took,
        }
    }
}

impl Talk {
    /// Nobody looks for what an AI said to itself.
    fn is_shown(&self, source: &Source) -> bool {
        let asked = || self.said.iter().any(|(said, _)| said.by_person);
        let has_place = || self.kind == Kind::Run || !self.folder.as_os_str().is_empty();
        self.kind != Kind::Helper && has_place() && (is_claude(&source.assistant) || asked())
    }

    /// How well it fits, whether by its title, and the best thing said in it.
    fn fits(&self, wanted: Option<&Wanted>) -> Option<(Rank, bool, Option<&Said>)> {
        let Some(wanted) = wanted else {
            let last = self.said.last()?;
            return Some((Rank::Exact, false, Some(&last.0)));
        };
        let title = self.title.as_ref();
        let title = title.and_then(|(title, folded)| wanted.rank(title, folded));
        let mut best: Option<(Rank, &Said)> = None;
        for (said, folded) in self.said.iter().rev() {
            let rank = wanted.rank(&said.text, folded);
            if let Some(rank) = rank.filter(|rank| best.is_none_or(|(best, _)| *rank < best)) {
                best = Some((rank, said));
                if rank == Rank::Exact {
                    break;
                }
            }
        }
        let rank = title.into_iter().chain(best.map(|(rank, _)| rank)).min()?;
        Some((rank, title == Some(rank), best.map(|(_, said)| said)))
    }

    /// Its title, or the first thing the person said.
    fn name(&self) -> &str {
        let first = || {
            let mut said = self.said.iter().map(|(said, _)| said);
            said.find(|said| said.by_person).map(|said| &*said.text)
        };
        let title = self.title.as_ref().map(|(title, _)| &**title);
        title.or_else(first).unwrap_or_default()
    }
}

impl Excerpt {
    /// The line of a text that fits best, cut when it is long.
    fn of(text: &str, wanted: Option<&Wanted>) -> Self {
        let lines = || text.lines().map(str::trim).filter(|line| !line.is_empty());
        let Some(wanted) = wanted else {
            let text = cut(lines().next().unwrap_or_default(), 0);
            return Self {
                text,
                marks: Vec::new(),
            };
        };
        let mut best = (0, "");
        for line in lines() {
            let count = wanted.count(line);
            if count > best.0 || best.1.is_empty() {
                best = (count, line);
            }
        }
        let first = wanted.marks(best.1).first().map_or(0, |mark| mark.start);
        let text = cut(best.1, first);
        let marks = wanted.marks(&text);
        Self { text, marks }
    }
}

/// Shortens a line, but not where `place` is.
fn cut(line: &str, place: usize) -> String {
    let letters = line.chars().count();
    if letters <= LONGEST_LINE {
        return line.to_owned();
    }
    let before = line[..place].chars().count().saturating_sub(BEFORE);
    let from = before.min(letters - LONGEST_LINE);
    let text: String = line.chars().skip(from).take(LONGEST_LINE).collect();
    // A mark without its letter would stand alone.
    let text = text.trim_start_matches(is_mark);
    let start = if from > 0 { "…" } else { "" };
    let end = if from + LONGEST_LINE < letters {
        "…"
    } else {
        ""
    };
    format!("{start}{text}{end}")
}

#[cfg(test)]
mod tests {

    use tempfile::TempDir;

    use super::*;

    /// Nobody else may open it. On Windows the folder it is in says so.
    fn is_private(path: &Path) -> bool {
        #[cfg(unix)]
        return std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(path).expect("there").permissions(),
        ) & 0o077
            == 0;
        #[cfg(windows)]
        return path.exists();
    }

    fn source(name: &str) -> Source {
        Source {
            assistant: String::new(),
            account: "/home/me/.claude".into(),
            conversation: name.into(),
        }
    }

    fn said(by_person: bool, at: i64, text: &str) -> Said {
        Said {
            by_person,
            at,
            text: text.into(),
        }
    }

    fn news(name: &str, at: i64, said: Vec<Said>) -> News {
        News {
            source: source(name),
            kind: None,
            folder: Some("/home/me/موقعي".into()),
            title: None,
            read: 100,
            changed: at,
            said,
        }
    }

    fn ran(line: &str, at: i64) -> Ran {
        Ran {
            line: line.into(),
            folder: Some("/home/me".into()),
            at,
            code: Some(0),
            took: 1,
        }
    }

    fn talks(store: &Store, typed: &str) -> Vec<TalkFound> {
        store
            .talks(Wanted::new(typed).as_ref(), &HashSet::new(), 10)
            .0
    }

    fn names(store: &Store, typed: &str) -> Vec<String> {
        let found = talks(store, typed).into_iter();
        found.map(|found| found.source.conversation).collect()
    }

    fn lines(store: &Store, typed: &str) -> Vec<String> {
        let found = store.commands(Wanted::new(typed).as_ref(), 10).into_iter();
        found.map(|found| found.ran.line).collect()
    }

    fn empty() -> (TempDir, PathBuf) {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("data/library");
        (folder, file)
    }

    #[test]
    fn what_ran_in_the_same_folder_is_guessed_first() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        let there = |line: &str, at, code| Ran {
            folder: Some("/site".into()),
            code: Some(code),
            ..ran(line, at)
        };
        store.ran(there("make site", 1, 0));
        store.ran(there("make old", 2, 2));
        store.ran(there("makee", 3, 127));
        store.ran(ran("make all", 4));
        store.ran(ran("ls", 5));
        let guess = |begin: &str, most| store.guesses(begin, Path::new("/site"), most);
        let known = [("make old", true), ("make site", true), ("make all", false)];
        let known = known.map(|(line, here)| (line.to_owned(), here));
        assert_eq!(guess("ma", 9), known);
        assert_eq!(guess("make", 2), known[..2]);
        assert_eq!(guess("", 1), known[..1]);
        assert_eq!(guess("make all", 9), []);
        assert_eq!(guess("Make", 9), []);
    }

    #[test]
    fn everything_is_there_the_next_time() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        store.add(news(
            "a",
            5,
            vec![said(true, 4, "أصلح أحمد الملف"), said(false, 5, "تم")],
        ));
        let mut more = news("a", 9, vec![said(false, 9, "وانتهى\nالاختبار بنجاح")]);
        (more.folder, more.title, more.read) = (None, Some("إصلاح".into()), 250);
        store.add(more);
        store.ran(ran("cargo test", 7));
        store.take_history(vec!["ls".into()]);
        for store in [&store, &Store::open(&file)] {
            assert_eq!(store.place(&source("a")), Some((250, 9)));
            assert_eq!(store.place(&source("b")), None);
            assert_eq!(store.sources().count(), 1);
            let found = &talks(store, "الاختبار")[0];
            assert_eq!(found.folder, Path::new("/home/me/موقعي"));
            assert_eq!((&*found.title.text, found.at), ("إصلاح", 9));
            assert_eq!(found.line.text, "الاختبار بنجاح");
            assert_eq!(&found.line.text[found.line.marks[0].clone()], "الاختبار");
            assert_eq!(names(store, "احمد"), ["a"]);
            assert_eq!(lines(store, "cargo"), ["cargo test"]);
            assert!(store.has_history());
        }
        assert!(is_private(&file));
    }

    #[test]
    fn a_damaged_line_costs_only_itself() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        store.ran(ran("one", 1));
        store.ran(ran("two", 2));
        drop(store);
        let text = std::fs::read_to_string(&file).expect("read");
        std::fs::write(&file, format!("nonsense\n{}", &text[..text.len() - 5])).expect("written");
        let mut store = Store::open(&file);
        assert_eq!(lines(&store, ""), ["one"]);
        store.ran(ran("three", 3));
        drop(store);
        assert_eq!(lines(&Store::open(&file), ""), ["three", "one"]);
    }

    #[test]
    fn only_one_program_writes() {
        let (_folder, file) = empty();
        let mut first = Store::open(&file);
        first.ran(ran("first", 1));
        let mut second = Store::open(&file);
        second.ran(ran("second", 2));
        second.clear();
        first.ran(ran("third", 3));
        assert_eq!(lines(&second, ""), [""; 0]);
        drop((first, second));
        assert_eq!(lines(&Store::open(&file), ""), ["third", "first"]);
    }

    #[test]
    fn the_best_comes_first_then_the_newest() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        store.add(news("folded", 9, vec![said(true, 9, "قال احمد")]));
        store.add(news(
            "old",
            3,
            vec![said(true, 3, "قال أحمد"), said(false, 3, "نعم")],
        ));
        store.add(news(
            "new",
            6,
            vec![said(true, 5, "أحمد ١"), said(false, 6, "أحمد ٢")],
        ));
        let mut titled = news("titled", 1, vec![said(true, 1, "x")]);
        titled.title = Some("رسالة أحمد".into());
        store.add(titled);
        assert_eq!(names(&store, "أحمد"), ["titled", "new", "old", "folded"]);
        let found = talks(&store, "أحمد");
        // The newest line of a conversation, and its first message as a title.
        assert_eq!(
            (&*found[1].line.text, &*found[1].title.text),
            ("أحمد ٢", "أحمد ١")
        );
        assert_eq!((&*found[0].line.text, found[0].title.marks.len()), ("", 1));
        assert_eq!(names(&store, ""), ["folded", "new", "old", "titled"]);
        let (found, many) = store.talks(None, &HashSet::new(), 2);
        assert!(found.len() == 2 && many > 2);
        assert_eq!(names(&store, "مفقود"), [""; 0]);
    }

    #[test]
    fn calls_come_behind_all_chats() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        let of = |name: &str, kind, at, by_person| {
            let mut news = news(name, at, vec![said(by_person, at, "the gate")]);
            news.source.assistant = "codex".into();
            news.kind = kind;
            news
        };
        store.add(news("claude", 1, vec![said(true, 1, "about the gates")]));
        store.add(news("called", 8, vec![said(true, 8, "the gate")]));
        store.add(of("chat", Some(Kind::Chat), 2, true));
        let mut run = of("run", Some(Kind::Run), 9, true);
        // Antigravity doesn't tell where a run was.
        run.folder = None;
        store.add(run);
        store.add(of("helper", Some(Kind::Helper), 7, true));
        store.add(of("nobody asked", None, 7, false));
        let calls = HashSet::from([source("called")]);
        drop(store);
        for _ in 0..2 {
            let mut store = Store::open(&file);
            let names = |found: Vec<TalkFound>| -> Vec<(String, bool)> {
                let found = found.into_iter();
                found
                    .map(|one| (one.source.conversation, one.is_call))
                    .collect()
            };
            let chats = [("chat".to_owned(), false), ("claude".to_owned(), false)];
            assert_eq!(names(store.latest(&calls, 10)), chats);
            let wanted = Wanted::new("the gate");
            let (found, many) = store.talks(wanted.as_ref(), &calls, 3);
            let mut all = chats.to_vec();
            all.push(("run".to_owned(), true));
            assert_eq!((names(found), many), (all, 4));
            // All of that is still so after the file is written anew.
            assert!(store.rewrite());
        }
        // The person went on with it.
        let mut store = Store::open(&file);
        let mut more = of("run", Some(Kind::Chat), 10, true);
        more.folder = Some("/home/me".into());
        store.add(more);
        assert_eq!(store.latest(&calls, 1)[0].source.conversation, "run");
    }

    #[test]
    fn a_file_from_before_has_only_claude() {
        let (folder, file) = empty();
        std::fs::create_dir(folder.path().join("data")).expect("a folder");
        let line = r#"{"talk":{"account":"/home/me/.claude","conversation":"a","folder":"/x","title":null,"read":9,"changed":5,"said":[[true,5,"the gate"]]}}"#;
        std::fs::write(&file, format!("{line}\n")).expect("written");
        let store = Store::open(&file);
        assert_eq!(names(&store, "gate"), ["a"]);
        assert_eq!(store.place(&source("a")), Some((9, 5)));
        assert_eq!(store.known_as(&source("a")), Some((Kind::Chat, None)));
    }

    #[test]
    fn a_command_is_shown_once_with_its_last_run() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        store.ran(ran("cargo test", 1));
        store.ran(ran("Cargo bench", 2));
        store.ran(ran("cargo test", 3));
        store.take_history(vec![
            "cargo old".into(),
            "cargo test".into(),
            "cargo last".into(),
        ]);
        for store in [&store, &Store::open(&file)] {
            // Those of the shell have no time and stay behind the others.
            let expected = ["cargo test", "cargo last", "cargo old", "Cargo bench"];
            assert_eq!(lines(store, "cargo"), expected);
            let found = store.commands(Wanted::new("cargo").as_ref(), 1);
            assert_eq!(
                (found[0].ran.at, found[0].marks.first()),
                (3, Some(&(0..5)))
            );
        }
    }

    #[test]
    fn forgets_what_it_should() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        store.add(news("a", 1, vec![said(true, 1, "سر")]));
        store.add(news("b", 2, vec![said(true, 2, "سر")]));
        store.forget(&source("a"));
        assert_eq!(names(&store, "سر"), ["b"]);
        assert_eq!(names(&Store::open(&file), "سر"), ["b"]);
        store.ran(ran("password", 1));
        store.take_history(Vec::new());
        store.clear();
        assert_eq!((names(&store, ""), lines(&store, "")), (vec![], vec![]));
        let text = std::fs::read_to_string(&file).expect("read");
        assert!(!text.contains("password") && !text.contains("سر"), "{text}");
        // Otherwise the cleared commands would come back from the shell.
        assert!(store.has_history());
        store.ran(ran("ls", 2));
        assert_eq!(lines(&Store::open(&file), ""), ["ls"]);
    }

    // On Windows a folder can't be marked so.
    #[cfg(unix)]
    #[test]
    fn it_forgets_also_when_nothing_new_can_be_written() {
        use std::os::unix::fs::PermissionsExt;
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        store.ran(ran("password", 1));
        let folder = file.parent().expect("a folder");
        let allow = |mode| {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode))
                .expect("allowed");
        };
        // No new file can be made there, as on a full disk.
        allow(0o500);
        store.clear();
        allow(0o700);
        assert!(
            !std::fs::read_to_string(&file)
                .expect("read")
                .contains("password")
        );
        store.ran(ran("ls", 2));
        assert_eq!(lines(&Store::open(&file), ""), ["ls"]);
    }

    #[test]
    fn the_file_does_not_grow_without_end() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        let long = "x".repeat(10_000);
        for at in 0..1000 {
            store.ran(ran(&long, at));
        }
        store.ran(ran("ls", 2000));
        let size = std::fs::metadata(&file).expect("there").len();
        assert!(size < 2_000_000, "{size}");
        assert!(is_private(&file));
        drop(store);
        let store = Store::open(&file);
        assert_eq!(store.commands(None, 5).len(), 2);
        assert_eq!(store.commands(None, 5)[1].ran.at, 999);
    }

    #[test]
    fn a_conversation_that_goes_on_all_day_leaves_no_rubbish() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        for at in 0_i64..20_000 {
            store.add(News {
                read: 100 + at.cast_unsigned(),
                ..news("a", at, vec![])
            });
        }
        let size = || std::fs::metadata(&file).expect("there").len();
        assert!(size() < 2_500_000, "{}", size());
        drop(store);
        // What an earlier start left counts, too.
        let mut store = Store::open(&file);
        for at in 20_000..26_000 {
            store.add(news("a", at, vec![]));
        }
        assert!(size() < 2_500_000, "{}", size());
        assert_eq!(store.place(&source("a")), Some((100, 25_999)));
    }

    #[test]
    fn only_the_latest_commands_are_kept() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        for at in 0..25_000 {
            store.ran(ran(&format!("echo {at}"), at));
        }
        assert_eq!(store.commands(None, usize::MAX).len(), 20_000);
        assert_eq!(store.commands(None, 1)[0].ran.line, "echo 24999");
        assert_eq!(store.commands_counted(None, 1).1, 20_000);
        let some = Wanted::new("echo 2499");
        assert_eq!(store.commands_counted(some.as_ref(), 2).1, 12);
        assert_eq!(lines(&store, "4999"), ["echo 24999", "echo 14999"]);
        assert_eq!(Store::open(&file).commands(None, usize::MAX).len(), 20_000);
    }

    #[test]
    fn long_lines_are_cut_around_what_fits() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        let text = format!("{} الهدف هنا {}", "قبل ".repeat(500), "بعد ".repeat(500));
        store.add(news("a", 1, vec![said(true, 1, &text)]));
        let line = &talks(&store, "الهدف")[0].line;
        assert!(
            line.text.chars().count() <= 202,
            "{}",
            line.text.chars().count()
        );
        assert!(line.text.starts_with('…') && line.text.ends_with('…'));
        assert_eq!(&line.text[line.marks[0].clone()], "الهدف");
    }

    #[test]
    #[ignore = "a measurement, for an optimised build"]
    fn searches_fast() {
        let (_folder, file) = empty();
        let mut store = Store::open(&file);
        for number in 0..300 {
            let text = format!(
                "النص رقم {number} عن Astro والملفات. {}",
                "كلام كثير and more. ".repeat(20)
            );
            let said = (0..120).map(|at| said(at % 2 == 0, at, &text)).collect();
            store.add(news(&format!("talk-{number}"), number, said));
        }
        for typed in ["ا", "الملفات", "astro رقم", "مفقود تماما"] {
            let start = std::time::Instant::now();
            let found = talks(&store, typed).len();
            let took = start.elapsed();
            eprintln!("{typed}: {found} in {took:?}");
            assert!(took.as_millis() < 50, "{took:?}");
        }
    }
}
