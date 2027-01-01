//! Calls that nobody watched: those from before, and those made while no window
//! was open. One counts only if it is certain who made it.
//!
//! Two signs say so. The question stands in something the chat wrote before, and the
//! program ran in a folder that belongs to the chat. Each counts only if it points to
//! one chat that went on at that time, and they must not say different things.

use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use aho_corasick::AhoCorasick;
use assistants::Assistant;
use claude::{lines_in, seconds};
use memchr::memmem;
use serde_json::Value;
use talks::{Name, Reader, all, usual_home};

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

/// What was found.
#[derive(Debug, Default)]
pub struct Older {
    /// The calls.
    pub calls: Vec<Call>,
    /// Conversations that nobody was found for, and nobody will be.
    pub looked: Vec<Name>,
}

/// A conversation that somebody may have called.
struct Open {
    call: Option<Call>,
    name: Name,
    began: i64,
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

/// Looks for calls among the conversations that are not settled. It reads much, so
/// `goes_on` is asked now and then. If that says no, nothing is found.
pub fn older(
    home: &Path,
    accounts: &[PathBuf],
    now: i64,
    is_settled: impl Fn(&Name) -> bool,
    goes_on: impl Fn() -> bool,
) -> Option<Older> {
    let mut open = Vec::new();
    let mut pieces = Vec::new();
    let mut owners = Vec::new();
    let others = [Assistant::Codex, Assistant::Antigravity]
        .into_iter()
        .filter_map(|one| Some((one, usual_home(one, home)?)));
    let places = others.chain(accounts.iter().map(|one| (Assistant::Claude, one.clone())));
    for (assistant, place) in places {
        for (name, file) in all(assistant, &place) {
            if !goes_on() {
                return None;
            }
            if is_settled(&name) || (assistant == Assistant::Claude && !is_by_a_program(&file)) {
                continue;
            }
            let Some((one, question)) = read(name, file) else {
                continue;
            };
            for piece in pieces_of(&question) {
                pieces.push(piece);
                owners.push(open.len());
            }
            open.push(one);
        }
    }
    if open.is_empty() {
        return Some(Older::default());
    }
    let wanted = AhoCorasick::new(&pieces).ok()?;
    let mut spans: HashMap<Name, Span> = HashMap::new();
    let mut folders: HashMap<String, HashMap<Name, u32>> = HashMap::new();
    for account in accounts {
        for (chat, file) in chats(account) {
            if !goes_on() {
                return None;
            }
            let looked = look_through(&file, &wanted, |piece, at| {
                let one = &mut open[owners[piece]];
                if at <= one.began + ABOUT && chat != one.name {
                    one.wrote.insert(chat.clone());
                }
            });
            for (mark, times) in looked.folders {
                let of_mark = folders.entry(mark).or_default();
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
    let mut found = Older::default();
    for one in open {
        let went_on = |chat: &Name| {
            let Some(span) = spans.get(chat) else {
                return false;
            };
            (span.first - ABOUT..=span.last.saturating_add(RESTS)).contains(&one.began)
        };
        let mut wrote = one.wrote.iter().filter(|chat| went_on(chat));
        let wrote = wrote.next().filter(|_| wrote.next().is_none());
        let folder = one.folder.as_ref().and_then(|mark| owner(mark, &folders));
        let folder = folder.filter(|chat| went_on(chat) && **chat != one.name);
        let caller = match (wrote, folder) {
            (Some(one), Some(other)) if one != other => None,
            (one, other) => one.or(other),
        };
        match (caller, one.call) {
            // It may still be at work.
            (Some(_), Some(call)) if call.state == State::Failed && call.ended >= now - SETTLED => {
            }
            (Some(caller), Some(call)) => found.calls.push(Call {
                caller: caller.clone(),
                ..call
            }),
            _ if one.began < now - SETTLED => found.looked.push(one.name),
            _ => {}
        }
    }
    Some(found)
}

/// Reads one conversation, and gives its first question.
fn read(name: Name, file: PathBuf) -> Option<(Open, String)> {
    let mut reader = Reader::open(&name, file.clone());
    reader.look().ok()?;
    let talk = reader.talk();
    let question = talk.question().to_owned();
    let call = Call {
        // Nobody yet.
        caller: name.clone(),
        called: name.clone(),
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
    let call = (!question.is_empty()).then_some(call);
    let open = Open {
        began: talk.began,
        name,
        call,
        folder,
        wrote: BTreeSet::new(),
    };
    Some((open, question))
}

/// Whether a conversation of Claude Code was begun by a program and not by a
/// person.
fn is_by_a_program(file: &Path) -> bool {
    /// It stands in each message.
    const MOST: u64 = 64 * 1024;
    let mut begin = Vec::new();
    let read = File::open(file).and_then(|file| file.take(MOST).read_to_end(&mut begin));
    read.is_ok() && memmem::find(&begin, br#""entrypoint":"sdk-cli""#).is_some()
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

#[derive(Default)]
struct Looked {
    first: i64,
    last: i64,
    /// How often each temporary folder was named.
    folders: HashMap<String, u32>,
}

/// Looks for pieces of questions in what a chat did, and tells when.
fn look_through(file: &Path, wanted: &AhoCorasick, mut found: impl FnMut(usize, i64)) -> Looked {
    let mut looked = Looked {
        first: i64::MAX,
        ..Looked::default()
    };
    let Ok(file) = File::open(file) else {
        return looked;
    };
    let file = BufReader::with_capacity(256 * 1024, file);
    let mut letters = String::new();
    // What could be read counts.
    let _whole = lines_in(file, 0, |line, _| {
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
    looked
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
