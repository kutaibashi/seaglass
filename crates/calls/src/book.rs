//! The calls that are known, kept in one small file of our own. It says who called
//! whom and when, and nothing of what they said.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use assistants::Assistant;
use serde::{Deserialize, Serialize};
use talks::{Name, there};

/// How a call stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Nothing more is known than that it began.
    Runs,
    /// It has its answer.
    Answered,
    /// It ended without one.
    Failed,
}

/// A call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// The conversation that called.
    pub caller: Name,
    /// The one that was called.
    pub called: Name,
    /// The file of the one that was called.
    pub file: PathBuf,
    /// Where it was started, if that is known.
    pub folder: Option<PathBuf>,
    /// When it began, in seconds since 1970.
    pub began: i64,
    /// When the last of it was written.
    pub ended: i64,
    /// How it stands.
    pub state: State,
}

/// How often a chat called one program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    /// Which one.
    pub assistant: Assistant,
    /// All calls.
    pub all: u32,
    /// Those that run now.
    pub running: u32,
    /// Those that ended without an answer.
    pub failed: u32,
}

/// All calls that are known.
#[derive(Debug)]
pub struct Book {
    file: PathBuf,
    calls: Vec<Call>,
    /// Conversations that nobody could be found for.
    looked: HashSet<Name>,
    /// Since when the person asks in one that was called, and since when a chat
    /// does so again.
    turns: HashMap<Name, Vec<Turn>>,
    /// Something is in it that is not in the file.
    changed: bool,
}

/// A time in seconds since 1970, and whether the person asks from then on.
type Turn = (i64, bool);

/// A conversation as it stands in the file: the command of its program, the
/// folder of that, and its name.
type Written = (String, String, String);

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Line {
    Call {
        by: Written,
        to: Written,
        file: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folder: Option<String>,
        began: i64,
        ended: i64,
        state: State,
    },
    /// So many names, all of one program.
    Looked(String, String, Vec<String>),
    Turns(Written, Vec<Turn>),
}

fn write_name(name: &Name) -> Option<Written> {
    let home = name.home.to_str()?.to_owned();
    Some((name.assistant.command().to_owned(), home, name.id.clone()))
}

fn read_name((command, home, id): &Written) -> Option<Name> {
    Name::new(Assistant::of_command(command)?, home.into(), id)
}

impl Line {
    fn of(call: &Call) -> Option<Self> {
        let folder = call.folder.as_ref().and_then(|folder| folder.to_str());
        Some(Self::Call {
            by: write_name(&call.caller)?,
            to: write_name(&call.called)?,
            file: call.file.to_str()?.to_owned(),
            folder: folder.map(str::to_owned),
            began: call.began,
            ended: call.ended,
            state: call.state,
        })
    }
}

impl Book {
    /// Opens it. Without the file, or with a damaged one, less is known.
    #[must_use]
    pub fn open(file: PathBuf) -> Self {
        let text = std::fs::read(&file).unwrap_or_default();
        let mut book = Self {
            file,
            calls: Vec::new(),
            looked: HashSet::new(),
            turns: HashMap::new(),
            changed: false,
        };
        for line in text.split(|byte| *byte == b'\n') {
            match serde_json::from_slice(line) {
                Ok(Line::Call {
                    by,
                    to,
                    file,
                    folder,
                    began,
                    ended,
                    state,
                }) => {
                    if let (Some(caller), Some(called)) = (read_name(&by), read_name(&to)) {
                        book.calls.push(Call {
                            caller,
                            called,
                            file: file.into(),
                            folder: folder.map(Into::into),
                            began,
                            ended,
                            state,
                        });
                    }
                }
                Ok(Line::Looked(command, home, ids)) => {
                    let names = ids
                        .into_iter()
                        .map(|id| (command.clone(), home.clone(), id));
                    let names = names.filter_map(|name| read_name(&name));
                    book.looked.extend(names);
                }
                Ok(Line::Turns(name, turns)) => {
                    if let Some(name) = read_name(&name) {
                        book.turns.insert(name, turns);
                    }
                }
                Err(_) => {}
            }
        }
        book
    }

    /// Adds a call. Tells whether it is new: a chat that goes on with one it
    /// began has not called again.
    pub fn add(&mut self, call: Call) -> bool {
        let is_same = |one: &Call| one.called == call.called && one.caller == call.caller;
        if call.caller == call.called || self.calls.iter().any(is_same) {
            return false;
        }
        self.calls.push(call);
        self.changed = true;
        true
    }

    /// Notes how a conversation that was called stands now. Tells whether that is
    /// new.
    pub fn stands(&mut self, called: &Name, state: State, ended: i64) -> bool {
        let mut changed = false;
        for call in self.calls.iter_mut().filter(|call| call.called == *called) {
            if (call.state, call.ended) != (state, ended) {
                // How far one has come that still runs is not worth a file.
                self.changed |= call.state != state;
                (call.state, call.ended) = (state, ended);
                changed = true;
            }
        }
        changed
    }

    /// Every call, the oldest first as they became known.
    #[must_use]
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    /// Who called a conversation first.
    #[must_use]
    pub fn caller_of(&self, called: &Name) -> Option<&Name> {
        let mut calls = self.calls.iter().filter(|call| call.called == *called);
        calls.next().map(|call| &call.caller)
    }

    /// Whether nothing more has to be found out about a conversation.
    #[must_use]
    pub fn is_settled(&self, called: &Name) -> bool {
        self.looked.contains(called) || self.caller_of(called).is_some()
    }

    /// All of which that is true.
    #[must_use]
    pub fn settled(&self) -> HashSet<Name> {
        let called = self.calls.iter().map(|call| &call.called);
        called.chain(&self.looked).cloned().collect()
    }

    /// Notes that nobody was found who called them.
    pub fn looked(&mut self, names: impl IntoIterator<Item = Name>) {
        for name in names {
            self.changed |= self.looked.insert(name);
        }
    }

    /// Forgets that nobody was found for these, because they were deleted.
    pub fn forget(&mut self, names: &[Name]) {
        for name in names {
            self.changed |= self.looked.remove(name);
        }
    }

    /// Notes who goes on with a conversation that was called, the person or a chat,
    /// and since when. Of several, that is the one who took it up last.
    pub fn goes_on(&mut self, called: &Name, since: i64, person: bool, now: i64) {
        let Some(call) = self.calls.iter().find(|call| call.called == *called) else {
            return;
        };
        let turns = self.turns.get(called);
        let last = turns.and_then(|turns| turns.last()).copied();
        let (before, was_person) = last.unwrap_or((call.began, false));
        if person != was_person {
            // Who had it all the time goes on with it now that the other one is
            // gone.
            let since = if since > before { since } else { now };
            let turns = self.turns.entry(called.clone()).or_default();
            turns.push((since, person));
            self.changed = true;
        }
    }

    /// How often that has changed.
    #[must_use]
    pub fn turns(&self, called: &Name) -> usize {
        self.turns.get(called).map_or(0, Vec::len)
    }

    /// Whether the person asked what was asked in a conversation at some time. The
    /// first questions are always those of the chat.
    #[must_use]
    pub fn is_persons(&self, called: &Name, at: i64) -> bool {
        let turns = self.turns.get(called).into_iter().flatten().rev();
        let mut turns = turns.skip_while(|(since, _)| *since > at);
        turns.next().is_some_and(|(_, person)| *person)
    }

    /// How often each chat called each program.
    #[must_use]
    pub fn counts(&self) -> HashMap<Name, Vec<Count>> {
        let mut counts: HashMap<&Name, BTreeMap<Assistant, Count>> = HashMap::new();
        for call in &self.calls {
            let assistant = call.called.assistant;
            let of_chat = counts.entry(&call.caller).or_default();
            let count = of_chat.entry(assistant).or_insert(Count {
                assistant,
                all: 0,
                running: 0,
                failed: 0,
            });
            count.all += 1;
            count.running += u32::from(call.state == State::Runs);
            count.failed += u32::from(call.state == State::Failed);
        }
        let counts = counts.into_iter();
        counts
            .map(|(name, counts)| (name.clone(), counts.into_values().collect()))
            .collect()
    }

    /// Forgets calls whose conversation was deleted. Tells whether there were any.
    /// A program whose folder is not there may be back tomorrow.
    pub fn forget_gone(&mut self) -> bool {
        let before = self.calls.len();
        let mut moved = false;
        self.calls.retain_mut(|call| {
            let Some(file) = there(&call.file).or_else(|| call.called.file()) else {
                return !call.called.home.is_dir();
            };
            if file != call.file {
                call.file = file;
                moved = true;
            }
            true
        });
        let gone = self.calls.len() != before;
        if gone {
            let called: HashSet<&Name> = self.calls.iter().map(|call| &call.called).collect();
            self.turns.retain(|name, _| called.contains(name));
        }
        self.changed |= gone || moved;
        gone
    }

    /// Writes what is new, whole or not at all.
    ///
    /// # Errors
    ///
    /// When it can't be written. The next time it is tried again.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.changed {
            return Ok(());
        }
        let mut text = Vec::new();
        let mut put = |line: &Line| -> io::Result<()> {
            serde_json::to_writer(&mut text, line)?;
            text.push(b'\n');
            Ok(())
        };
        for line in self.calls.iter().filter_map(Line::of) {
            put(&line)?;
        }
        let turns: BTreeMap<&Name, &Vec<Turn>> = self.turns.iter().collect();
        for (name, turns) in turns {
            if let Some(name) = write_name(name) {
                put(&Line::Turns(name, turns.clone()))?;
            }
        }
        let mut looked: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
        for name in &self.looked {
            if let Some(home) = name.home.to_str() {
                let program = (name.assistant.command(), home);
                looked.entry(program).or_default().push(name.id.clone());
            }
        }
        for ((command, home), mut ids) in looked {
            ids.sort_unstable();
            put(&Line::Looked(command.to_owned(), home.to_owned(), ids))?;
        }
        write(&self.file, &text)?;
        self.changed = false;
        Ok(())
    }
}

fn write(file: &Path, text: &[u8]) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        private::folder(folder)?;
    }
    let new = file.with_extension("new");
    let mut opened = private::file()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&new)?;
    opened.write_all(text)?;
    opened.sync_all()?;
    drop(opened);
    std::fs::rename(new, file)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn id(number: u32) -> String {
        format!("{number:08}-0000-4000-8000-123456789abc")
    }

    struct Room {
        home: TempDir,
    }

    impl Room {
        fn new() -> Self {
            let home = tempfile::tempdir().expect("a folder");
            Self { home }
        }

        fn book(&self) -> Book {
            Book::open(self.home.path().join("seaglass/calls"))
        }

        fn name(&self, assistant: Assistant, number: u32) -> Name {
            let home = talks::usual_home(assistant, self.home.path()).expect("a folder");
            Name::new(assistant, home, &id(number)).expect("a name")
        }

        /// A call of chat `by`, with a conversation that is really there.
        fn call(&self, by: u32, to: u32) -> Call {
            let called = self.name(Assistant::Codex, to);
            let folder = called.home.join("sessions/2027/01/01");
            std::fs::create_dir_all(&folder).expect("made");
            let file = folder.join(format!("rollout-2027-01-01T00-00-00-{}.jsonl", id(to)));
            std::fs::write(&file, "").expect("written");
            Call {
                caller: self.name(Assistant::Claude, by),
                called,
                file,
                folder: Some("/home/me/موقعي".into()),
                began: 1_798_797_600,
                ended: 1_798_797_600,
                state: State::Runs,
            }
        }
    }

    #[test]
    fn calls_are_counted_for_their_chat_and_kept() {
        let room = Room::new();
        let mut book = room.book();
        assert!(
            book.add(room.call(1, 2)) && book.add(room.call(1, 3)) && book.add(room.call(4, 5))
        );
        // The chat goes on with the same conversation.
        assert!(!book.add(room.call(1, 2)));
        // Another one does.
        assert!(book.add(room.call(4, 2)));
        assert!(book.stands(
            &room.name(Assistant::Codex, 2),
            State::Answered,
            1_798_797_700
        ));
        assert!(!book.stands(
            &room.name(Assistant::Codex, 2),
            State::Answered,
            1_798_797_700
        ));
        assert!(book.stands(
            &room.name(Assistant::Codex, 5),
            State::Failed,
            1_798_797_700
        ));
        let counts = |book: &Book, chat| {
            let counts = book.counts().remove(&room.name(Assistant::Claude, chat));
            let counts = counts.unwrap_or_default().into_iter();
            counts
                .map(|one| (one.assistant, one.all, one.running, one.failed))
                .collect::<Vec<_>>()
        };
        assert_eq!(counts(&book, 1), [(Assistant::Codex, 2, 1, 0)]);
        assert_eq!(counts(&book, 4), [(Assistant::Codex, 2, 0, 1)]);
        assert_eq!(counts(&book, 7), []);
        assert_eq!(
            book.caller_of(&room.name(Assistant::Codex, 2)),
            Some(&room.name(Assistant::Claude, 1))
        );
        book.looked([room.name(Assistant::Antigravity, 9)]);
        book.save().expect("saved");
        let again = room.book();
        assert_eq!(again.calls(), book.calls());
        assert!(again.is_settled(&room.name(Assistant::Antigravity, 9)));
        assert!(again.is_settled(&room.name(Assistant::Codex, 5)));
        assert!(!again.is_settled(&room.name(Assistant::Codex, 9)));
    }

    #[test]
    fn who_goes_on_with_a_call_is_known() {
        let room = Room::new();
        let mut book = room.book();
        let (one, other) = (room.call(1, 2), room.call(1, 3));
        let name = one.called.clone();
        let began = one.began;
        let goes_on = |book: &mut Book, since: i64, person, now: i64| {
            book.goes_on(&name, began + since, person, began + now);
        };
        // Nobody had called this one.
        goes_on(&mut book, 100, true, 100);
        assert!(!book.is_persons(&name, began + 200));
        book.add(one.clone());
        book.add(other);
        // The chat is there from the beginning.
        goes_on(&mut book, -2, false, 1);
        goes_on(&mut book, 100, true, 102);
        goes_on(&mut book, 100, true, 104);
        goes_on(&mut book, 200, false, 202);
        // The program of the person was open all the time.
        goes_on(&mut book, 100, true, 300);
        goes_on(&mut book, 100, true, 302);
        let asked = |book: &Book| {
            [0, 99, 100, 199, 200, 299, 300, 400].map(|at| book.is_persons(&name, began + at))
        };
        let wanted = [false, false, true, true, false, false, true, true];
        assert_eq!(asked(&book), wanted);
        book.save().expect("saved");
        let mut again = room.book();
        assert_eq!((asked(&again), again.turns(&name)), (wanted, 3));
        std::fs::remove_file(&one.file).expect("gone");
        again.forget_gone();
        assert!(again.turns.is_empty());
        let gone = room.name(Assistant::Codex, 9);
        again.looked([gone.clone()]);
        again.forget(std::slice::from_ref(&gone));
        assert!(!again.is_settled(&gone));
    }

    #[test]
    fn a_program_from_before_the_call_did_not_ask_its_question() {
        let room = Room::new();
        let mut book = room.book();
        let one = room.call(1, 2);
        let (name, began) = (one.called.clone(), one.began);
        book.add(one);
        // The person turned to it in a program that had been open for long.
        book.goes_on(&name, began - 900, true, began + 50);
        let asked = [0, 49, 50].map(|at| book.is_persons(&name, began + at));
        assert_eq!(asked, [false, false, true]);
    }

    #[test]
    fn a_conversation_that_was_deleted_is_no_call_any_more() {
        let room = Room::new();
        let mut book = room.book();
        let (gone, packed) = (room.call(1, 2), room.call(1, 3));
        book.add(gone.clone());
        book.add(packed.clone());
        assert!(!book.forget_gone());
        std::fs::remove_file(&gone.file).expect("gone");
        let other = PathBuf::from(format!("{}.zst", packed.file.display()));
        std::fs::rename(&packed.file, &other).expect("packed");
        assert!(book.forget_gone());
        assert_eq!(book.calls().len(), 1);
        assert_eq!(book.calls()[0].file, other);
        // A disk that is away for a while takes nothing with it.
        std::fs::remove_dir_all(room.home.path().join(".codex")).expect("gone");
        assert!(!book.forget_gone());
        assert_eq!(book.calls().len(), 1);
    }

    #[test]
    fn a_damaged_line_loses_only_itself() {
        let room = Room::new();
        let mut book = room.book();
        book.add(room.call(1, 2));
        book.add(room.call(1, 3));
        book.save().expect("saved");
        let file = room.home.path().join("seaglass/calls");
        let text = std::fs::read_to_string(&file).expect("read");
        let (first, rest) = text.split_once('\n').expect("two lines");
        let bad = rest.replace(&id(3), "a; rm -rf x");
        let text = format!("{}\n{first}\n{bad}\u{0}\n[]\n", &first[..30]);
        std::fs::write(&file, text).expect("written");
        assert_eq!(room.book().calls(), &book.calls()[..1]);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_person_can_read_it_and_nothing_is_written_for_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let room = Room::new();
        let file = room.home.path().join("seaglass/calls");
        let mut book = room.book();
        book.save().expect("nothing to save");
        assert!(!file.exists());
        book.add(room.call(1, 2));
        book.save().expect("saved");
        let mode = file.metadata().expect("there").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
