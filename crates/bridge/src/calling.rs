//! Watches which chat calls which AI. A thread of its own looks at programs and
//! reads what they write down, because both take their time. A second one looks
//! once an hour for calls that nobody watched.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use calls::{Before, Book, Call, Count, Lookout, Older, Seen, State, older};
use talks::{By, Name, Piece, Reader, Talk};

use crate::post::lock;

/// How often programs are looked at while an AI runs.
const OFTEN: Duration = Duration::from_secs(2);
/// How often calls are looked for that nobody watched.
const SELDOM: Duration = Duration::from_secs(60 * 60);
/// So soon after its program began, in seconds, a question is that of the chat
/// which started it. Later ones may be anybody's if it stays.
const AT_ONCE: i64 = 60;
/// That search rests so long after each file, because nobody waits for it.
const A_BREATH: Duration = Duration::from_millis(1);

/// What is known now.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Calls {
    /// How often each chat called each program.
    pub(crate) counts: HashMap<Name, Vec<Count>>,
    /// The conversations that were called.
    pub(crate) called: HashSet<Name>,
}

#[derive(Default)]
struct Wishes {
    /// The person wants to see calls.
    on: bool,
    /// An AI runs in a session.
    runs: bool,
    changed: bool,
    over: bool,
}

struct Shared {
    wishes: Mutex<Wishes>,
    called: Condvar,
    known: Mutex<Arc<Calls>>,
}

pub(crate) struct Calling {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Calling {
    /// Begins with nothing to watch. What is found is kept in `file`.
    pub(crate) fn start(home: PathBuf, file: PathBuf) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            wishes: Mutex::default(),
            called: Condvar::new(),
            known: Mutex::default(),
        });
        let thread = std::thread::Builder::new().name("calling".into()).spawn({
            let shared = Arc::clone(&shared);
            move || work(&shared, &home, &file)
        })?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Says whether the person wants to see calls, and whether an AI runs now.
    pub(crate) fn watch(&self, on: bool, runs: bool) {
        let mut wishes = lock(&self.shared.wishes);
        if (wishes.on, wishes.runs) != (on, runs) {
            (wishes.on, wishes.runs) = (on, runs);
            wishes.changed = true;
            self.shared.called.notify_one();
        }
    }

    pub(crate) fn known(&self) -> Arc<Calls> {
        Arc::clone(&lock(&self.shared.known))
    }
}

impl Drop for Calling {
    fn drop(&mut self) {
        lock(&self.shared.wishes).over = true;
        self.shared.called.notify_one();
        if let Some(thread) = self.thread.take() {
            // It has nothing to say when it broke.
            let _broke = thread.join().is_err();
        }
    }
}

impl Shared {
    /// Waits for something new, or for the time to look again. Tells whether calls
    /// are wanted and whether an AI runs, or nothing when it is over.
    fn next(&self) -> Option<(bool, bool)> {
        let idle = |wishes: &mut Wishes| !wishes.changed && !wishes.over;
        let (mut wishes, _) = (self.called)
            .wait_timeout_while(lock(&self.wishes), OFTEN, idle)
            .unwrap_or_else(PoisonError::into_inner);
        wishes.changed = false;
        (!wishes.over).then_some((wishes.on, wishes.runs))
    }

    fn tell(&self, calls: Calls) {
        let mut known = lock(&self.known);
        if **known != calls {
            *known = Arc::new(calls);
        }
    }
}

fn work(shared: &Shared, home: &Path, file: &Path) {
    let mut watch: Option<Watch> = None;
    while let Some((on, runs)) = shared.next() {
        if !on {
            watch = None;
            shared.tell(Calls::default());
            continue;
        }
        let watch = watch.get_or_insert_with(|| Watch::new(home, file));
        watch.search();
        if runs || watch.has_running() {
            watch.look();
        }
        shared.tell(Calls {
            counts: watch.book.counts(),
            called: (watch.book.calls().iter())
                .map(|call| call.called.clone())
                .collect(),
        });
        // The next time it is tried again. Until then, it is known here.
        let _later = watch.book.save().is_err();
    }
}

/// A call whose conversation is read while it grows.
struct Followed {
    reader: Reader,
    /// No program had it the last time. Once may be a moment in which its
    /// program could not be read.
    missed: bool,
}

struct Watch {
    home: PathBuf,
    book: Book,
    lookout: Lookout,
    followed: HashMap<Name, Followed>,
    search: Option<Search>,
    searched: Option<Instant>,
    /// What the last search has read.
    before: Before,
}

impl Watch {
    fn new(home: &Path, file: &Path) -> Self {
        Self {
            home: home.to_owned(),
            book: Book::open(file.to_owned()),
            lookout: Lookout::new(home.to_owned()),
            followed: HashMap::new(),
            search: None,
            searched: None,
            before: Before::default(),
        }
    }

    fn has_running(&self) -> bool {
        let mut calls = self.book.calls().iter();
        calls.any(|call| call.state == State::Runs)
    }

    /// Takes what was found of older calls, and looks for them when it is time.
    fn search(&mut self) {
        if let Some(search) = self.search.take_if(|search| search.is_done()) {
            let (before, found) = search.finish().unwrap_or_default();
            self.before = before;
            let found = found.unwrap_or_default();
            for call in found.calls {
                // Somebody was seen calling it since.
                if !self.book.is_settled(&call.called) {
                    self.book.add(call);
                }
            }
            self.book.looked(found.looked);
            self.book.forget(&found.gone);
        }
        let is_time = self.searched.is_none_or(|last| last.elapsed() > SELDOM);
        if is_time && self.search.is_none() {
            self.searched = Some(Instant::now());
            self.book.forget_gone();
            let before = std::mem::take(&mut self.before);
            self.search = Search::start(self.home.clone(), self.book.settled(), before).ok();
        }
    }

    /// Looks at what runs, and how far it has come.
    fn look(&mut self) {
        let look = self.lookout.look(|name| self.book.caller_of(name).cloned());
        let now = now();
        let mut held = HashSet::new();
        for other in look.others {
            if other.person {
                self.book.goes_on(&other.name, other.started, true);
            }
            if other.certain && !self.book.is_settled(&other.name) {
                // What it says must not make a call of it later.
                self.book.looked([other.name]);
            }
        }
        for one in look.calls {
            let talk = self.follow(&one.called, &one.file);
            let (asked, is_call) = (last_question(talk), is_call(talk, &one));
            held.insert(one.called.clone());
            if !is_call {
                continue;
            }
            self.book.goes_on(&one.called, one.started, false);
            self.book.add(Call {
                caller: one.caller,
                called: one.called,
                file: one.file,
                folder: one.folder,
                began: asked.map_or(now, |at| at.min(now)),
                ended: now,
                state: State::Runs,
            });
        }
        let runs = |call: &&Call| call.state == State::Runs && !held.contains(&call.called);
        let others = self.book.calls().iter().filter(runs);
        let others: HashMap<Name, PathBuf> = others
            .map(|call| (call.called.clone(), call.file.clone()))
            .collect();
        for (name, file) in &others {
            self.follow(name, file);
        }
        self.followed
            .retain(|name, _| held.contains(name) || others.contains_key(name));
        for (name, followed) in &mut self.followed {
            let talk = followed.reader.talk();
            let is_held = held.contains(name);
            let was_missed = std::mem::replace(&mut followed.missed, !is_held);
            let state = if talk.answered {
                State::Answered
            } else if is_held || !was_missed {
                State::Runs
            } else {
                State::Failed
            };
            let last = if talk.last > 0 { talk.last } else { now };
            self.book.stands(name, state, last);
        }
    }

    /// Reads what is new in a conversation.
    fn follow(&mut self, name: &Name, file: &Path) -> &Talk {
        let followed = self.followed.entry(name.clone());
        let followed = followed.or_insert_with(|| Followed {
            reader: Reader::open(name, file.to_owned()),
            missed: false,
        });
        // What was known of it stays.
        let _gone = followed.reader.look().is_err();
        followed.reader.talk()
    }
}

/// When something was asked, the newest first.
fn questions(talk: &Talk) -> impl Iterator<Item = i64> {
    talk.pieces.iter().rev().filter_map(|piece| match piece {
        Piece::Asked(words) => Some(words.at),
        _ => None,
    })
}

/// When it was asked what it works on now.
fn last_question(talk: &Talk) -> Option<i64> {
    questions(talk).next().filter(|at| *at > 0)
}

/// Whether a conversation that a program holds is a call of the one that started
/// it. Helpers are none: they have no question, or say what they are.
fn is_call(talk: &Talk, one: &Seen) -> bool {
    let at_once = one.started - 1..=one.started + AT_ONCE;
    talk.by != By::Itself
        && !talk.question().is_empty()
        && (!one.serves || questions(talk).any(|at| at_once.contains(&at)))
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// The search for calls that nobody watched, on its way.
struct Search {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<(Before, Option<Older>)>>,
}

impl Search {
    fn start(home: PathBuf, settled: HashSet<Name>, mut before: Before) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new()
            .name("older calls".into())
            .spawn({
                let stop = Arc::clone(&stop);
                move || {
                    let accounts = claude::accounts(&home);
                    let goes_on = || {
                        std::thread::sleep(A_BREATH);
                        !stop.load(Ordering::Relaxed)
                    };
                    let found = older(&home, &accounts, now(), &settled, &mut before, goes_on);
                    (before, found)
                }
            })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }

    fn is_done(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    fn finish(mut self) -> Option<(Before, Option<Older>)> {
        self.thread.take()?.join().ok()
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _broke = thread.join().is_err();
        }
    }
}

#[cfg(test)]
mod tests {
    use assistants::Assistant;
    use talks::Words;

    use super::*;

    const STARTED: i64 = 1_798_797_600;

    /// A program that is asked at these times, in seconds after it began.
    fn counts(serves: bool, by: By, asked: &[i64]) -> bool {
        let named = |assistant, id| Name::new(assistant, "/home/me/x".into(), id).expect("a name");
        let one = Seen {
            process: 1,
            caller: named(Assistant::Claude, "3f2b8c1e-0000-4000-8000-123456789abc"),
            called: named(Assistant::Codex, "0199c001-0000-7000-8000-000000000001"),
            file: PathBuf::new(),
            folder: None,
            started: STARTED,
            serves,
        };
        let asked = asked.iter().map(|after| {
            Piece::Asked(Words {
                at: STARTED + after,
                text: "Which one?".to_owned(),
            })
        });
        let talk = Talk {
            by,
            pieces: asked.collect(),
            ..Talk::default()
        };
        is_call(&talk, &one)
    }

    #[test]
    fn what_a_server_is_asked_later_may_be_from_anybody() {
        // It begins for the chat, and then works for others.
        assert!(counts(true, By::Unknown, &[2]));
        assert!(!counts(true, By::Unknown, &[AT_ONCE + 1]));
        // An older conversation is asked again.
        assert!(counts(true, By::Program, &[-900, 1]));
        assert!(!counts(true, By::Program, &[-900]));
        // One that was only started for this stands below its chat.
        assert!(counts(false, By::Program, &[AT_ONCE * 9]));
    }

    #[test]
    fn helpers_of_a_called_program_are_no_calls() {
        assert!(!counts(false, By::Unknown, &[]));
        assert!(!counts(false, By::Itself, &[2]));
    }
}
