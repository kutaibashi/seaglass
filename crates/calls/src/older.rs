//! Calls that nobody watched: those from before, and those made while no window
//! was open. One counts only if it is certain who made it.
//!
//! Two signs say so. The question stands in something the chat wrote before, and the
//! program ran in a folder that belongs to the chat. Each counts only if it points to
//! one chat that went on at that time, and they must not say different things.
//! What a person began is never one, whatever it says.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aho_corasick::AhoCorasick;
use assistants::Assistant;
use claude::{lines_in, seconds};
use memchr::memmem;
use serde_json::Value;
use talks::{By, Name, Reader, Typed, all, typed_first, usual_home, who_wrote};

use crate::{Call, State};

/// So much of a question is compared, in letters and digits, at four places.
const PIECE: usize = 60;
/// A shorter question could be anybody's.
const SHORTEST: usize = 40;
/// Clocks and files are not quite even, in seconds.
const ABOUT: i64 = 5;
/// A chat may rest so long while what it started goes on.
const RESTS: i64 = 60 * 60;
/// Who begins later than this before now is looked at once more.
const SETTLED: i64 = 60 * 60;
/// The temporary folders of Claude Code. Behind it stands the user, and then the
/// name of a chat or a number of its own.
const FOLDER: &str = "/tmp/claude-";
/// A number in there belongs to the chat that names it so many times more often
/// than any other.
const CLEARLY: u32 = 10;
/// After so many lines it is asked whether the search goes on.
const LINES: usize = 500;

/// What was found.
#[derive(Debug, Default)]
pub struct Older {
    /// The calls.
    pub calls: Vec<Call>,
    /// Conversations that nobody was found for, and nobody will be.
    pub looked: Vec<Name>,
    /// Settled ones that were deleted.
    pub gone: Vec<Name>,
}

/// What was read of the chats. Most of them never change again, so it is kept for
/// the next search.
#[derive(Debug, Default)]
pub struct Before(HashMap<PathBuf, (Stamp, Looked)>);

type Stamp = (u64, Option<SystemTime>);

/// A conversation that somebody may have called.
struct Open {
    call: Call,
    /// The mark of the temporary folder it ran in.
    folder: Option<String>,
    /// The chats that wrote its question before.
    wrote: BTreeSet<Name>,
}

/// When a chat went on.
struct Span {
    first: i64,
    last: i64,
}

/// Whether a person typed the first message of a conversation that began at some
/// time, as far as its program keeps a list of that.
#[must_use]
pub fn is_typed(name: &Name, began: i64) -> bool {
    let typed = typed_first(name.assistant, &name.home);
    typed.iter().any(|at| is_about(*at, began))
}

/// What a person typed in a conversation, where that is listed. `began` is for one
/// of which only the beginning is known.
#[must_use]
pub fn typed_in<'a>(typed: &'a [Typed], name: &Name, began: Option<i64>) -> Option<&'a Typed> {
    typed.iter().find(|typed| match &typed.conversation {
        Some(id) => *id == name.id,
        None => began.is_some_and(|began| is_about(typed.at, began)),
    })
}

fn is_about(at: i64, other: i64) -> bool {
    (at - other).abs() <= ABOUT
}

/// Looks for calls among the conversations that are not settled. It reads much, so
/// `goes_on` is asked now and then. If that says no, nothing is found.
pub fn older(
    home: &Path,
    accounts: &[PathBuf],
    now: i64,
    settled: &HashSet<Name>,
    before: &mut Before,
    goes_on: impl Fn() -> bool,
) -> Option<Older> {
    let mut found = Older::default();
    let mut open = Vec::new();
    let mut pieces = Vec::new();
    let mut owners = Vec::new();
    let others = [Assistant::Codex, Assistant::Antigravity]
        .into_iter()
        .filter_map(|one| Some((one, usual_home(one, home)?)));
    let places = others.chain(accounts.iter().map(|one| (Assistant::Claude, one.clone())));
    for (assistant, place) in places {
        let listed = all(assistant, &place);
        let is_here = |name: &&Name| name.assistant == assistant && name.home == place;
        // Without the folder, they may be back tomorrow.
        if place.is_dir() {
            let there: HashSet<&Name> = listed.iter().map(|(name, _)| name).collect();
            let gone = settled.iter().filter(is_here);
            found
                .gone
                .extend(gone.filter(|name| !there.contains(name)).cloned());
        }
        let typed = typed_first(assistant, &place);
        for (name, file) in listed {
            if !goes_on() {
                return None;
            }
            if settled.contains(&name) {
                continue;
            }
            let mut by = By::Unknown;
            if assistant == Assistant::Claude {
                by = begun_by(&file);
            }
            let one = Some(by).filter(|by| *by != By::Person);
            let one = one.and_then(|_| read(name.clone(), file.clone()));
            let (one, question) = match one {
                Some((_, _, By::Person | By::Itself)) => {
                    found.looked.push(name);
                    continue;
                }
                Some((one, question, _))
                    if !question.is_empty()
                        && (assistant != Assistant::Claude || by == By::Program) =>
                {
                    (one, question)
                }
                // A moment after it began, it may not say yet what it is.
                _ => {
                    let about = file.metadata().and_then(|about| about.modified());
                    let rests = about.is_ok_and(|changed| seconds_of(changed) < now - SETTLED);
                    if by == By::Person || rests {
                        found.looked.push(name);
                    }
                    continue;
                }
            };
            let is_typed = |at: &i64| is_about(*at, one.call.began);
            let of_it = pieces_of(&question);
            if typed.iter().any(is_typed) || (of_it.is_empty() && one.folder.is_none()) {
                found.looked.push(name);
                continue;
            }
            for piece in of_it {
                pieces.push(piece);
                owners.push(open.len());
            }
            open.push(one);
        }
    }
    if open.is_empty() {
        return Some(found);
    }
    // A chat that had ended before the first of them began has called none. Only
    // what it says about folders counts.
    let first = open.iter().map(|one| one.call.began).min().unwrap_or(0) - RESTS;
    let by_folder = open.iter().any(|one| one.folder.is_some());
    let wanted = AhoCorasick::new(&pieces).ok()?;
    let mut spans: HashMap<Name, Span> = HashMap::new();
    let mut folders: HashMap<String, HashMap<Name, u32>> = HashMap::new();
    for account in accounts {
        for (chat, file) in chats(account) {
            if !goes_on() {
                return None;
            }
            let Ok(about) = file.metadata() else {
                continue;
            };
            let stamp = (about.len(), about.modified().ok());
            let had_ended = stamp.1.is_some_and(|changed| seconds_of(changed) < first);
            if had_ended && !by_folder {
                continue;
            }
            let is_known = matches!(before.0.get(&file), Some((known, _)) if *known == stamp);
            if !had_ended || !is_known {
                let looked = look_through(&file, &wanted, &goes_on, |piece, at| {
                    let one = &mut open[owners[piece]];
                    if at <= one.call.began + ABOUT && chat != one.call.called {
                        one.wrote.insert(chat.clone());
                    }
                })?;
                before.0.insert(file.clone(), (stamp, looked));
            }
            let Some((_, looked)) = before.0.get(&file) else {
                continue;
            };
            for (mark, times) in &looked.folders {
                let of_mark = folders.entry(mark.clone()).or_default();
                *of_mark.entry(chat.clone()).or_default() += times;
            }
            let span = spans.entry(chat).or_insert(Span {
                first: i64::MAX,
                last: 0,
            });
            span.first = span.first.min(looked.first);
            span.last = span.last.max(looked.last);
        }
    }
    for one in open {
        let went_on = |chat: &Name| {
            let Some(span) = spans.get(chat) else {
                return false;
            };
            (span.first - ABOUT..=span.last.saturating_add(RESTS)).contains(&one.call.began)
        };
        let mut wrote = one.wrote.iter().filter(|chat| went_on(chat));
        let wrote = wrote.next().filter(|_| wrote.next().is_none());
        let folder = one.folder.as_ref().and_then(|mark| owner(mark, &folders));
        let folder = folder.filter(|chat| went_on(chat) && **chat != one.call.called);
        let caller = match (wrote, folder) {
            (Some(one), Some(other)) if one != other => None,
            (one, other) => one.or(other),
        };
        let call = one.call;
        match caller {
            // It may still be at work.
            Some(_) if call.state == State::Failed && call.ended >= now - SETTLED => {}
            Some(caller) => found.calls.push(Call {
                caller: caller.clone(),
                ..call
            }),
            None if call.began < now - SETTLED => found.looked.push(call.called),
            None => {}
        }
    }
    Some(found)
}

fn seconds_of(time: SystemTime) -> i64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}

/// Reads one conversation, and gives its first question and who began it.
fn read(name: Name, file: PathBuf) -> Option<(Open, String, By)> {
    let mut reader = Reader::open(&name, file.clone());
    reader.look().ok()?;
    let talk = reader.talk();
    let question = talk.question().to_owned();
    let call = Call {
        // Nobody yet.
        caller: name.clone(),
        called: name,
        file,
        folder: talk.folder.clone(),
        began: talk.began,
        ended: talk.last,
        state: if talk.answered {
            State::Answered
        } else {
            State::Failed
        },
    };
    let folder = talk.folder.as_ref().and_then(|folder| {
        let mut marks = Vec::new();
        marks_in(folder.to_str()?, |mark| marks.push(mark.to_owned()));
        marks.pop()
    });
    // Without a question, it is the helper of another conversation.
    let open = Open {
        call,
        folder,
        wrote: BTreeSet::new(),
    };
    Some((open, question, talk.by))
}

/// Who began a conversation of Claude Code. Each message says how it came there,
/// and the first one counts.
fn begun_by(file: &Path) -> By {
    let Ok(file) = File::open(file) else {
        return By::Unknown;
    };
    let mut by = By::Unknown;
    let file = BufReader::with_capacity(64 * 1024, file);
    let _whole = lines_in(file, 0, |line, _| {
        by = who_wrote(line);
        by == By::Unknown
    })
    .is_ok();
    by
}

/// Each file in which a chat of an account wrote, with those of its helpers.
fn chats(account: &Path) -> Vec<(Name, PathBuf)> {
    let list = |folder: PathBuf| std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut files = Vec::new();
    for (chat, file) in all(Assistant::Claude, account) {
        let helpers = file.with_extension("").join("subagents");
        let helpers = list(helpers).map(|helper| helper.path());
        let helpers = helpers.filter(|file| file.extension().is_some_and(|end| end == "jsonl"));
        files.extend(helpers.map(|file| (chat.clone(), file)));
        files.push((chat, file));
    }
    files
}

#[derive(Debug, Default)]
struct Looked {
    first: i64,
    last: i64,
    /// How often each temporary folder was named.
    folders: HashMap<String, u32>,
}

/// Looks for pieces of questions in what a chat did, and tells when. Nothing when
/// the search does not go on.
fn look_through(
    file: &Path,
    wanted: &AhoCorasick,
    goes_on: impl Fn() -> bool,
    mut found: impl FnMut(usize, i64),
) -> Option<Looked> {
    let mut looked = Looked {
        first: i64::MAX,
        ..Looked::default()
    };
    let Ok(file) = File::open(file) else {
        return Some(looked);
    };
    let file = BufReader::with_capacity(256 * 1024, file);
    let mut letters = String::new();
    let (mut lines, mut is_over) = (0, false);
    // What could be read counts.
    let _whole = lines_in(file, 0, |line, _| {
        lines += 1;
        if lines % LINES == 0 && !goes_on() {
            is_over = true;
            return false;
        }
        let has = |word: &str| memmem::find(line, word.as_bytes()).is_some();
        if !has(r#""type":"assistant""#) {
            return true;
        }
        let Some(at) = time_of(line) else {
            return true;
        };
        looked.first = looked.first.min(at);
        looked.last = looked.last.max(at);
        if !has(r#""tool_use""#) {
            return true;
        }
        let line: Value = serde_json::from_slice(line).unwrap_or_default();
        for block in line["message"]["content"].as_array().into_iter().flatten() {
            if block["type"] != "tool_use" {
                continue;
            }
            letters.clear();
            each_text(&block["input"], &mut |text| {
                only_letters(text, &mut letters);
                marks_in(text, |mark| {
                    *looked.folders.entry(mark.to_owned()).or_default() += 1;
                });
            });
            for piece in wanted.find_overlapping_iter(&letters) {
                found(piece.pattern().as_usize(), at);
            }
        }
        true
    })
    .is_ok();
    (!is_over).then_some(looked)
}

/// The time of a line, without reading all of it.
fn time_of(line: &[u8]) -> Option<i64> {
    const SIGN: &[u8] = br#""timestamp":""#;
    // One that stands in a text has a stroke before its quotes.
    let at = memmem::rfind(line, SIGN)? + SIGN.len();
    let time = line.get(at..)?;
    let time = &time[..memchr::memchr(b'"', time)?];
    seconds(std::str::from_utf8(time).ok()?)
}

fn each_text(value: &Value, take: &mut impl FnMut(&str)) {
    match value {
        Value::String(text) => take(text),
        Value::Array(all) => all.iter().for_each(|one| each_text(one, take)),
        Value::Object(all) => all.values().for_each(|one| each_text(one, take)),
        _ => {}
    }
}

/// Spaces, quotes and strokes are written differently in a command, in a script
/// and in the question itself.
fn only_letters(text: &str, into: &mut String) {
    into.extend(text.chars().filter(|letter| letter.is_alphanumeric()));
}

/// Four places of a question, each once.
fn pieces_of(question: &str) -> Vec<String> {
    let mut letters = String::new();
    only_letters(question, &mut letters);
    let letters: Vec<char> = letters.chars().collect();
    if letters.len() < SHORTEST {
        return Vec::new();
    }
    let last = letters.len().saturating_sub(PIECE);
    let places = BTreeSet::from([0, last / 3, last / 2, last]);
    let piece = |place: usize| letters.iter().skip(place).take(PIECE).collect();
    places.into_iter().map(piece).collect()
}

/// Every temporary folder of Claude Code that a text names, by what tells it from
/// others: the name of a chat, or a number.
fn marks_in(text: &str, mut take: impl FnMut(&str)) {
    for (at, _) in text.match_indices(FOLDER) {
        let mut parts = text[at + FOLDER.len()..]
            .split(['/', ' ', '"', '\'', '\n'])
            .skip(1);
        let (Some(first), Some(second)) = (parts.next(), parts.next()) else {
            continue;
        };
        let is_number = second.len() >= 6 && second.bytes().all(|byte| byte.is_ascii_digit());
        let is_chat =
            second.len() == 36 && second.bytes().filter(|byte| *byte == b'-').count() == 4;
        if (first == "s" && is_number) || is_chat {
            take(second);
        }
    }
}

/// The chat that a temporary folder belongs to.
fn owner<'a>(mark: &str, folders: &'a HashMap<String, HashMap<Name, u32>>) -> Option<&'a Name> {
    let named = folders.get(mark)?;
    if let Some(chat) = named.keys().find(|chat| chat.id == mark) {
        return Some(chat);
    }
    let (chat, most) = named.iter().max_by_key(|(_, times)| **times)?;
    let others = named.iter().filter(|(other, _)| *other != chat);
    let next = others.map(|(_, times)| *times).max().unwrap_or(0);
    (*most >= next.saturating_mul(CLEARLY)).then_some(chat)
}

#[cfg(test)]
mod tests;
