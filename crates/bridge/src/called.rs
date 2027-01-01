//! Reads the calls of a chat and the conversations behind them, on a thread of its
//! own. Who called whom stands in the file that `calling` keeps.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Instant, SystemTime};

use assistants::Assistant;
use calls::{Book, Call, State};
use claude::messages;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use talks::{Did, Name, Piece, Reader, Talk, Words};

use crate::desk::plain;
use crate::ffi::{
    CallData, CallName, CallState, CalledData, CountData, GroupData, PieceData, PieceKind,
    WordsKind,
};
use crate::post::{Receiver, Sender, post};
use crate::rows::deed_kind;

/// What was asked, on one line.
const LONGEST_TITLE: usize = 160;
/// The beginning of an answer, or what the person wrote.
const LONGEST_LINE: usize = 240;
/// A command or the name of a file.
const LONGEST_DETAIL: usize = 400;
/// Where code begins and ends in a line that isn't ready yet. These two are no
/// letters in any text, and `plain` leaves them.
const CODE: [char; 2] = ['\u{fdd0}', '\u{fdd1}'];
/// Of one text in a conversation, in letters. A page shows less.
const LONGEST_TEXT: usize = 200_000;

#[derive(Clone, PartialEq, Eq)]
enum What {
    /// All calls of a chat.
    List(Name),
    /// One conversation that was called.
    Talk(Name),
}

struct Wish {
    turn: u32,
    /// Nothing when there can be no such conversation.
    what: Option<What>,
}

/// Reads what the window asks for, as long as it is there.
pub(crate) struct Called {
    wishes: mpsc::Sender<Wish>,
    answers: Receiver<CalledData>,
}

/// `data` is the folder where the desk saves.
pub(crate) fn open_called(data: &str) -> std::io::Result<Box<Called>> {
    let (sender, answers) = post()?;
    let (wishes, wished) = mpsc::channel();
    let file = Path::new(data).join("calls");
    std::thread::Builder::new()
        .name("called".into())
        .spawn(move || work(&wished, &sender, file))?;
    Ok(Box::new(Called { wishes, answers }))
}

impl Called {
    /// Asks for the calls of a chat of Claude Code. Nothing comes back when the
    /// last answer still holds.
    pub(crate) fn list(&self, turn: u32, account: &str, conversation: &str) {
        let name = Name::new(Assistant::Claude, account.into(), conversation);
        self.wish(turn, name.map(What::List));
    }

    /// The same for one conversation that was called.
    pub(crate) fn read(&self, turn: u32, name: &CallName) {
        self.wish(turn, name_of(name).map(What::Talk));
    }

    fn wish(&self, turn: u32, what: Option<What>) {
        // Without its thread, nothing is ever read.
        let _broke = self.wishes.send(Wish { turn, what }).is_err();
    }

    pub(crate) fn wake_fd(&self) -> i32 {
        self.answers.wake()
    }

    pub(crate) fn take(&mut self) -> CalledData {
        self.answers.take().unwrap_or_default()
    }
}

/// The conversation that the window means.
pub(crate) fn name_of(name: &CallName) -> Option<Name> {
    let assistant = Assistant::of_command(&name.assistant)?;
    Name::new(assistant, PathBuf::from(&name.home), &name.id)
}

fn data_of(name: &Name) -> CallName {
    CallName {
        assistant: name.assistant.command().to_owned(),
        home: name.home.to_string_lossy().into_owned(),
        id: name.id.clone(),
    }
}

/// A file as it was at one moment.
type Stamp = Option<(u64, Option<SystemTime>)>;

fn stamp(file: &Path) -> Stamp {
    let facts = std::fs::metadata(file).ok()?;
    Some((facts.len(), facts.modified().ok()))
}

/// What a chat was told, and where.
#[derive(Default)]
struct Messages {
    of: Option<Name>,
    stamp: Stamp,
    groups: Vec<GroupData>,
    rests_until: Option<Instant>,
}

/// What stands in the list about a call that is over.
struct Kept {
    state: State,
    ended: i64,
    /// How often somebody else went on with it.
    turns: usize,
    call: CallData,
}

struct Work {
    file: PathBuf,
    stamp: Stamp,
    book: Book,
    messages: Messages,
    /// Those that grow, and the one that is open.
    readers: HashMap<Name, Reader>,
    kept: HashMap<Name, Kept>,
}

fn work(wished: &mpsc::Receiver<Wish>, answers: &Sender<CalledData>, file: PathBuf) {
    let mut work = Work {
        stamp: stamp(&file),
        book: Book::open(file.clone()),
        file,
        messages: Messages::default(),
        readers: HashMap::new(),
        kept: HashMap::new(),
    };
    let mut last = CalledData::default();
    while let Ok(wish) = wished.recv() {
        // Only the newest wish counts.
        let wish = wished.try_iter().last().unwrap_or(wish);
        let mut answer = wish.what.map_or_else(CalledData::default, |what| {
            work.look_at_the_book();
            match what {
                What::List(chat) => work.list(&chat),
                What::Talk(name) => work.talk(&name),
            }
        });
        answer.fresh = true;
        answer.turn = wish.turn;
        if answer != last {
            last.clone_from(&answer);
            answers.send(answer);
        }
    }
}

impl Work {
    fn look_at_the_book(&mut self) {
        let now = stamp(&self.file);
        if now != self.stamp {
            self.book = Book::open(self.file.clone());
            self.stamp = now;
        }
    }

    fn list(&mut self, chat: &Name) -> CalledData {
        let calls = self.calls_of(chat);
        let growing = |name: &Name| {
            let mut calls = calls.iter();
            calls.any(|call| call.called == *name && call.state == State::Runs)
        };
        self.readers.retain(|name, _| growing(name));
        self.look_at_the_chat(chat);
        let mut calls: Vec<_> = calls.iter().map(|call| self.call(call)).collect();
        for call in &mut calls {
            let groups = &self.messages.groups;
            // The newest stands first.
            let group = groups.iter().find(|group| group.at <= call.began);
            call.group = group.map_or(0, |group| group.place);
        }
        let used = |group: &&GroupData| calls.iter().any(|call| call.group == group.place);
        CalledData {
            known: true,
            groups: self.messages.groups.iter().filter(used).cloned().collect(),
            counts: counts(&calls),
            calls,
            ..CalledData::default()
        }
    }

    /// The calls that a conversation made, the newest first.
    fn calls_of(&self, caller: &Name) -> Vec<Call> {
        let calls = self.book.calls().iter();
        let mut calls: Vec<_> = calls
            .filter(|call| call.caller == *caller)
            .cloned()
            .collect();
        calls.sort_by_key(|call| std::cmp::Reverse(call.began));
        calls
    }

    /// Reads what the person wrote, unless nothing is new. While the chat works, a
    /// long one must not be read all the time.
    fn look_at_the_chat(&mut self, chat: &Name) {
        let is_same = self.messages.of.as_ref() == Some(chat);
        let rests = self.messages.rests_until;
        if is_same && rests.is_some_and(|until| Instant::now() < until) {
            return;
        }
        let Some(file) = chat.file() else {
            self.messages = Messages::default();
            return;
        };
        let now = stamp(&file);
        if is_same && now == self.messages.stamp {
            return;
        }
        let begin = Instant::now();
        let said = messages(&file).unwrap_or_default().into_iter().rev();
        let groups = said.map(|message| GroupData {
            place: message.place,
            at: message.at,
            question: plain(&message.text, LONGEST_LINE),
        });
        self.messages = Messages {
            of: Some(chat.clone()),
            stamp: now,
            groups: groups.collect(),
            rests_until: Some(Instant::now() + begin.elapsed() * 9),
        };
    }

    /// Reads what is new in a conversation that was called.
    fn follow(&mut self, call: &Call) -> &Talk {
        let reader = self.readers.entry(call.called.clone());
        let reader = reader.or_insert_with(|| Reader::open(&call.called, call.file.clone()));
        // What was known of it stays.
        let _gone = reader.look().is_err();
        reader.talk()
    }

    /// A call as the list shows it.
    fn call(&mut self, call: &Call) -> CallData {
        let kept = self.kept.get(&call.called);
        let turns = self.book.turns(&call.called);
        let now = (call.state, call.ended, turns);
        let kept = kept.filter(|kept| (kept.state, kept.ended, kept.turns) == now);
        if let Some(kept) = kept {
            return CallData {
                began: call.began,
                ..kept.call.clone()
            };
        }
        let talk = self.follow(call).clone();
        let data = told(call, &of_chat(&self.book, &call.called, call.ended, talk));
        if call.state != State::Runs {
            self.readers.remove(&call.called);
            let kept = Kept {
                state: call.state,
                ended: call.ended,
                turns,
                call: data.clone(),
            };
            self.kept.insert(call.called.clone(), kept);
        }
        data
    }

    fn talk(&mut self, name: &Name) -> CalledData {
        let mut calls = self.book.calls().iter();
        let Some(call) = calls.find(|call| call.called == *name).cloned() else {
            return CalledData::default();
        };
        let own = self.calls_of(name);
        self.readers.retain(|reader, _| reader == name);
        let talk = self.follow(&call).clone();
        let calls: Vec<_> = own.iter().map(|call| self.call(call)).collect();
        let mut pieces = pieces(&talk, &calls);
        let mut is_own = false;
        for piece in &mut pieces {
            if piece.kind == PieceKind::Asked {
                is_own = self.book.is_persons(name, piece.at);
            }
            piece.own = is_own;
        }
        // What it said last before it broke off is no answer.
        let last = pieces.iter_mut().rev().find(|piece| !piece.own);
        if let Some(last) = last.filter(|last| last.kind == PieceKind::Answer)
            && call.state == State::Failed
        {
            last.kind = PieceKind::Said;
        }
        let folder = call.folder.as_ref().or(talk.folder.as_ref()).cloned();
        CalledData {
            known: true,
            pieces,
            own: is_own,
            call: told(&call, &of_chat(&self.book, name, call.ended, talk)),
            caller: call.caller.assistant.command().to_owned(),
            caller_name: call.caller.assistant.name().to_owned(),
            folder_is_there: folder.as_ref().is_some_and(|folder| folder.is_dir()),
            folder: folder.map_or_else(String::new, |folder| folder.to_string_lossy().into()),
            calls,
            ..CalledData::default()
        }
    }
}

/// What belongs to a call itself, which ended at some time. The person may have gone
/// on with it.
pub(crate) fn of_chat(book: &Book, called: &Name, ended: i64, mut talk: Talk) -> Talk {
    let mut is_persons = false;
    let before = talk.pieces.len();
    talk.pieces.retain(|piece| {
        if let Piece::Asked(words) = piece {
            is_persons = book.is_persons(called, words.at);
        }
        !is_persons
    });
    if talk.pieces.len() != before {
        talk.trouble.clear();
        if is_persons {
            talk.answered = matches!(talk.pieces.last(), Some(Piece::Said(_)));
            talk.last = talk.pieces.last().map_or(ended, |piece| match piece {
                Piece::Asked(words) | Piece::Said(words) => words.at,
                Piece::Did(did) => did.at,
            });
        }
    }
    talk
}

/// How often each AI was called, always in the same order.
fn counts(calls: &[CallData]) -> Vec<CountData> {
    let mut counts = BTreeMap::new();
    for call in calls {
        let assistant = Assistant::of_command(&call.name.assistant);
        let count = counts.entry(assistant).or_insert_with(|| CountData {
            assistant: call.name.assistant.clone(),
            name: call.assistant_name.clone(),
            all: 0,
            running: 0,
            failed: 0,
        });
        count.all += 1;
        count.running += u32::from(call.state == CallState::Runs);
        count.failed += u32::from(call.state == CallState::Failed);
    }
    counts.into_values().collect()
}

/// What there is to say about a call, apart from its group.
fn told(call: &Call, talk: &Talk) -> CallData {
    // It may have ended since the book was written.
    let state = match call.state {
        State::Runs if talk.answered => State::Answered,
        state => state,
    };
    let asked = talk.pieces.iter().rev().find_map(|piece| match piece {
        Piece::Asked(words) => Some(words.at),
        _ => None,
    });
    let (step_kind, step) = match talk.pieces.last() {
        _ if state != State::Runs => (WordsKind::Nothing, String::new()),
        Some(Piece::Did(did)) => {
            let about = if did.purpose.is_empty() {
                &did.about
            } else {
                &did.purpose
            };
            let said = !did.purpose.is_empty();
            let kind = if said {
                WordsKind::Said
            } else {
                deed_kind(did.deed)
            };
            (kind, plain(about, LONGEST_LINE))
        }
        Some(Piece::Said(words)) => (WordsKind::Said, beginning(&words.text)),
        _ => (WordsKind::Nothing, String::new()),
    };
    let text = match state {
        State::Answered => beginning(talk.answer()),
        State::Failed => plain(&talk.trouble, LONGEST_LINE),
        State::Runs => String::new(),
    };
    CallData {
        name: data_of(&call.called),
        assistant_name: call.called.assistant.name().to_owned(),
        title: title(talk.question()),
        state: match state {
            State::Runs => CallState::Runs,
            State::Answered => CallState::Answered,
            State::Failed => CallState::Failed,
        },
        step_kind,
        step,
        text,
        began: call.began,
        asked: asked.filter(|at| *at > 0).unwrap_or(call.began),
        ended: if talk.last > 0 { talk.last } else { call.ended },
        group: 0,
    }
}

/// A conversation as the panel shows it, from top to bottom. `calls` are those it
/// made itself, the newest first.
fn pieces(talk: &Talk, calls: &[CallData]) -> Vec<PieceData> {
    let mut shown: Vec<PieceData> = Vec::new();
    let mut waiting: Vec<(usize, &CallData)> = calls.iter().enumerate().collect();
    let mut put_calls = |shown: &mut Vec<PieceData>, until: i64| {
        while let Some((place, call)) = waiting.pop_if(|(_, call)| call.began < until) {
            shown.push(PieceData {
                kind: PieceKind::Call,
                at: call.began,
                call: u32::try_from(place).unwrap_or(0),
                ..PieceData::default()
            });
        }
    };
    for (place, piece) in talk.pieces.iter().enumerate() {
        match piece {
            Piece::Asked(words) | Piece::Said(words) => {
                if words.at > 0 {
                    put_calls(&mut shown, words.at);
                }
                let kind = match piece {
                    Piece::Asked(_) => PieceKind::Asked,
                    _ if is_answer(talk, place) => PieceKind::Answer,
                    _ => PieceKind::Said,
                };
                shown.push(text(kind, words));
            }
            Piece::Did(did) => {
                if did.at > 0 {
                    put_calls(&mut shown, did.at);
                }
                add_step(&mut shown, did);
            }
        }
    }
    put_calls(&mut shown, i64::MAX);
    shown
}

/// Whether nothing was said after it before the next question, and nothing more
/// will be.
fn is_answer(talk: &Talk, place: usize) -> bool {
    match talk.pieces.get(place + 1) {
        Some(piece) => matches!(piece, Piece::Asked(_)),
        None => talk.answered,
    }
}

fn text(kind: PieceKind, words: &Words) -> PieceData {
    PieceData {
        kind,
        at: words.at,
        text: words.text.chars().take(LONGEST_TEXT).collect(),
        ..PieceData::default()
    }
}

/// Neighbours of one kind are one line.
fn add_step(shown: &mut Vec<PieceData>, did: &Did) {
    let deed = deed_kind(did.deed);
    let detail = plain(&did.about, LONGEST_DETAIL);
    if let Some(last) = shown.last_mut()
        && last.kind == PieceKind::Steps
        && last.deed == deed
    {
        last.details.push(detail);
        last.failed += u32::from(did.failed);
        return;
    }
    shown.push(PieceData {
        kind: PieceKind::Steps,
        at: did.at,
        deed,
        details: vec![detail],
        failed: did.failed.into(),
        ..PieceData::default()
    });
}

/// What was asked, in one sentence.
fn title(question: &str) -> String {
    let text = first_words(question);
    let ends = |(at, sign): (usize, char)| {
        let after = &text[at + sign.len_utf8()..];
        let is_end = matches!(sign, '.' | '!' | '?' | '؟' | ':') && after.starts_with(' ');
        is_end.then_some(at..at + sign.len_utf8())
    };
    let end = text.char_indices().find_map(ends);
    let first = match end {
        Some(Range { start, .. }) if text[start..].starts_with(['.', ':']) => &text[..start],
        Some(Range { end, .. }) => &text[..end],
        None => text.strip_suffix(['.', ':']).unwrap_or(&text),
    };
    with_code_apart(&plain(first, LONGEST_TITLE))
}

fn beginning(text: &str) -> String {
    with_code_apart(&first_words(text))
}

/// Code keeps its own direction among Arabic words, as on a page.
fn with_code_apart(line: &str) -> String {
    line.replace(CODE[0], "\u{2068}")
        .replace(CODE[1], "\u{2069}")
}

/// The first paragraph without the signs of Markdown, or a heading if there is
/// nothing else.
fn first_words(text: &str) -> String {
    let mut heading = String::new();
    let mut words = String::new();
    let mut in_heading = false;
    // Code says little without the rest.
    let mut in_code = false;
    for event in Parser::new_ext(text, Options::empty()) {
        match event {
            Event::Start(Tag::Heading { .. }) => in_heading = true,
            Event::End(TagEnd::Heading(_)) => in_heading = false,
            Event::Start(Tag::CodeBlock(_)) => in_code = true,
            Event::End(TagEnd::CodeBlock) => in_code = false,
            Event::Text(part) if !in_code => {
                let into = if in_heading { &mut heading } else { &mut words };
                into.push_str(&part);
            }
            Event::Code(part) => {
                let into = if in_heading { &mut heading } else { &mut words };
                into.extend([CODE[0]].into_iter().chain(part.chars()).chain([CODE[1]]));
            }
            // Programs often put a question between signs like those of a page.
            Event::Html(part) | Event::InlineHtml(part) => words.push_str(&without_tags(&part)),
            Event::SoftBreak | Event::HardBreak if !in_heading => words.push(' '),
            Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::HtmlBlock)
                if !words.trim().is_empty() =>
            {
                break;
            }
            _ => {}
        }
    }
    let found = if words.trim().is_empty() {
        heading
    } else {
        words
    };
    plain(&found, LONGEST_LINE)
}

fn without_tags(text: &str) -> String {
    let mut inside = false;
    let keep = |sign: &char| {
        let was_inside = inside;
        inside = match sign {
            '<' => true,
            '>' => false,
            _ => inside,
        };
        !was_inside && !inside
    };
    text.chars().filter(keep).collect()
}

#[cfg(test)]
mod tests;
