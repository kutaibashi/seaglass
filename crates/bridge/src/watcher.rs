//! Watches which conversations run, what was said last in them, how full they are, and
//! how much of the limits is used. A thread of its own reads and asks, because both
//! take their time.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use assistants::Assistant;
use claude::{
    Asker, Held, Latest, Limit, Room, Shortened, Shortenings, first_message, held, latest, limits,
    usual,
};
use talks::{Name, Reader, titles};

use crate::post::lock;
use crate::whose::{Runs, Whose};

/// How often conversations are looked at.
const OFTEN: Duration = Duration::from_secs(2);
/// How often the limits are asked for while Claude Code runs.
const LIMITS: Duration = Duration::from_secs(5 * 60);
/// An older answer says nothing any more.
const STALE: Duration = Duration::from_secs(30 * 60);
/// When to ask again for the room of a model after no answer came.
const LATER: Duration = Duration::from_secs(60 * 60);

/// What is known now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Known {
    /// The conversations that run in Codex and Antigravity, by process. Nothing
    /// where that is not certain.
    pub(crate) runs: HashMap<u32, Option<Name>>,
    /// How full conversations are, in percent.
    pub(crate) full: HashMap<Name, u8>,
    /// What the person wrote first in each.
    pub(crate) first: HashMap<Name, String>,
    /// What they are called, where their program keeps a list of that.
    pub(crate) titles: HashMap<Name, String>,
    /// What came last in each, and when.
    pub(crate) latest: HashMap<Name, (Latest, SystemTime)>,
    /// The limits of accounts.
    pub(crate) limits: BTreeMap<PathBuf, Vec<Limit>>,
}

/// What is to be watched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Watched {
    /// What runs in the sessions, where nobody tells which conversation that is.
    pub(crate) runs: Vec<Runs>,
    /// The conversations that run now.
    pub(crate) talks: Vec<Name>,
    /// Those that could go on, of which only the last words are shown.
    pub(crate) resting: Vec<Name>,
    /// Claude Code may be asked how much those that run hold and how much is used.
    pub(crate) asks: bool,
}

#[derive(Default)]
struct Wishes {
    watched: Watched,
    /// The person wants to know the limits now.
    fresh: bool,
    changed: bool,
    over: bool,
}

struct Shared {
    wishes: Mutex<Wishes>,
    called: Condvar,
    known: Mutex<Known>,
}

pub(crate) struct Watcher {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Watcher {
    /// Begins with nothing to watch. The room of each model is kept in a file.
    pub(crate) fn start(asker: Option<Asker>, file: PathBuf) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            wishes: Mutex::default(),
            called: Condvar::new(),
            known: Mutex::default(),
        });
        let thread = std::thread::Builder::new().name("watcher".into()).spawn({
            let shared = Arc::clone(&shared);
            move || work(&shared, asker, file)
        })?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Says what is to be watched from now on. Everything else is forgotten.
    pub(crate) fn watch(&self, watched: Watched) {
        let mut wishes = lock(&self.shared.wishes);
        if wishes.watched != watched {
            wishes.watched = watched;
            wishes.changed = true;
            self.shared.called.notify_one();
        }
    }

    /// Asks for the limits again.
    pub(crate) fn refresh(&self) {
        let mut wishes = lock(&self.shared.wishes);
        wishes.fresh = true;
        wishes.changed = true;
        self.shared.called.notify_one();
    }

    pub(crate) fn known(&self) -> Known {
        lock(&self.shared.known).clone()
    }
}

impl Drop for Watcher {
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
    fn is_over(&self) -> bool {
        lock(&self.wishes).over
    }

    /// Waits for something new, or for the time to look again. Gives what to
    /// watch, and whether the limits are wanted now.
    fn next(&self) -> (Watched, bool) {
        let idle = |wishes: &mut Wishes| !wishes.changed && !wishes.over;
        let (mut wishes, _) = (self.called)
            .wait_timeout_while(lock(&self.wishes), OFTEN, idle)
            .unwrap_or_else(PoisonError::into_inner);
        wishes.changed = false;
        let fresh = std::mem::take(&mut wishes.fresh);
        (wishes.watched.clone(), fresh)
    }
}

/// A conversation's file as it was read last.
struct Read {
    file: PathBuf,
    size: u64,
    changed: Option<SystemTime>,
    held: Option<Held>,
    first: Option<String>,
    latest: Latest,
    shortenings: Shortenings,
    /// How full it is, where its record tells.
    full: Option<u8>,
    /// What follows it, for one that runs and is not one of Claude Code.
    reader: Option<Reader>,
    /// It was read for what matters only while it runs.
    whole: bool,
}

fn work(shared: &Shared, asker: Option<Asker>, file: PathBuf) {
    let mut read: HashMap<Name, Read> = HashMap::new();
    let mut whose = Whose::default();
    let mut rooms = Rooms::open(file, asker.as_ref().map(|asker| asker.program.as_path()));
    let mut asked: HashMap<PathBuf, (Instant, Instant)> = HashMap::new();
    let goes_on = || !shared.is_over();
    loop {
        let (watched, fresh) = shared.next();
        if shared.is_over() {
            return;
        }
        let Watched {
            runs,
            mut talks,
            resting,
            asks,
        } = watched;
        let found = whose.look(&runs, processes::open_files, Instant::now());
        // The window hears of them only now.
        talks.extend(found.values().flatten().cloned());
        talks.sort_unstable();
        talks.dedup();
        let resting: Vec<_> = { resting.into_iter() }
            .filter(|talk| !talks.contains(talk))
            .collect();
        read.retain(|talk, _| talks.contains(talk) || resting.contains(talk));
        for talk in &talks {
            look(&mut read, talk, true);
        }
        for talk in &resting {
            look(&mut read, talk, false);
        }
        for (talk, read) in &read {
            rooms.remember(&talk.home, &read.shortenings.last);
        }
        let full = |rooms: &Rooms| {
            let share = |(talk, read): (&Name, &Read)| {
                if let Some(full) = read.full {
                    return Some((talk.clone(), full));
                }
                let held = read.held.as_ref()?;
                let room = rooms.of(&talk.home, &held.model);
                // Its own past counts first, then that of the others.
                let own = usual(&read.shortenings.last, &held.model);
                let usual = own.or_else(|| rooms.usual(&talk.home, &held.model));
                Some((talk.clone(), Room::share_of(room, usual, held.tokens)?))
            };
            read.iter().filter_map(share).collect()
        };
        let first = |(talk, read): (&Name, &Read)| Some((talk.clone(), read.first.clone()?));
        let last = |(talk, read): (&Name, &Read)| {
            let at = read.changed.unwrap_or(SystemTime::UNIX_EPOCH);
            (talk.clone(), (read.latest.clone(), at))
        };
        let titled = titles_of(read.keys());
        {
            let mut known = lock(&shared.known);
            known.runs = found;
            known.titles = titled;
            known.full = full(&rooms);
            known.first = read.iter().filter_map(first).collect();
            known.latest = read.iter().map(last).collect();
        }
        let Some(asker) = asker.as_ref().filter(|_| asks) else {
            continue;
        };
        talks.retain(|talk| talk.assistant == Assistant::Claude);
        for (talk, read) in read.iter().filter(|(talk, _)| talks.contains(talk)) {
            if let Some(held) = &read.held {
                rooms.learn(asker, &talk.home, &held.model, goes_on);
                lock(&shared.known).full = full(&rooms);
            }
        }
        for account in talks.iter().map(|talk| &talk.home) {
            let last = asked.get(account).copied();
            if last.is_some_and(|(asked, _)| asked.elapsed() < LIMITS && !fresh) {
                continue;
            }
            let answer = asker.ask(account, &["/usage"], goes_on);
            let found = limits(&answer.unwrap_or_default());
            let now = Instant::now();
            let mut known = lock(&shared.known);
            if !found.is_empty() {
                known.limits.insert(account.clone(), found);
                asked.insert(account.clone(), (now, now));
                continue;
            }
            // Perhaps there is no network at this moment.
            let answered = last.map_or(now, |(_, answered)| answered);
            asked.insert(account.clone(), (now, answered));
            if answered.elapsed() > STALE {
                known.limits.remove(account);
            }
        }
    }
}

/// What conversations are called, as far as their programs list that.
fn titles_of<'a>(talks: impl Iterator<Item = &'a Name>) -> HashMap<Name, String> {
    let mut lists: HashMap<(Assistant, &Path), HashMap<String, String>> = HashMap::new();
    let mut found = HashMap::new();
    for talk in talks {
        let list = lists.entry((talk.assistant, &talk.home));
        let list = list.or_insert_with(|| titles(talk.assistant, &talk.home));
        if let Some(title) = list.get(&talk.id) {
            found.insert(talk.clone(), title.clone());
        }
    }
    found
}

/// Reads how much a conversation holds, if its file has changed. The whole file is
/// read only for one that runs.
fn look(read: &mut HashMap<Name, Read>, talk: &Name, runs: bool) {
    let file = match read.get(talk) {
        Some(known) => known.file.clone(),
        None => match talk.file() {
            Some(file) => file,
            // Before its first message, it has none.
            None => return,
        },
    };
    let Ok(facts) = std::fs::metadata(&file) else {
        read.remove(talk);
        return;
    };
    let (size, changed) = (facts.len(), facts.modified().ok());
    let same =
        |known: &Read| known.size == size && known.changed == changed && (known.whole || !runs);
    if read.get(talk).is_some_and(same) {
        return;
    }
    if talk.assistant != Assistant::Claude {
        let reader = read.get_mut(talk).and_then(|known| known.reader.take());
        let mut reader = reader.unwrap_or_else(|| Reader::open(talk, file.clone()));
        if reader.look().is_err() {
            return;
        }
        let said = reader.talk();
        let first = Some(said.question()).filter(|first| !first.is_empty());
        let new = Read {
            size,
            changed,
            held: None,
            first: first.map(str::to_owned),
            latest: said.latest(),
            shortenings: Shortenings::default(),
            full: said.full,
            file,
            // The whole conversation stands in there.
            reader: runs.then_some(reader),
            whole: runs,
        };
        read.insert(talk.clone(), new);
        return;
    }
    let held = held(&file).ok().flatten();
    // It never changes.
    let first = read.get_mut(talk).and_then(|known| known.first.take());
    let first = first.or_else(|| first_message(&file).ok().flatten());
    let latest = latest(&file).unwrap_or_default();
    let before = read.get_mut(talk);
    let mut shortenings = before.map_or_else(Shortenings::default, |known| {
        std::mem::take(&mut known.shortenings)
    });
    // Without them, there is still what Claude Code says.
    let _unknown = runs && shortenings.look(&file).is_err();
    let new = Read {
        file,
        size,
        changed,
        held,
        first,
        latest,
        shortenings,
        full: None,
        reader: None,
        whole: runs,
    };
    read.insert(talk.clone(), new);
}

/// How the lines about shortened conversations begin in the file.
const MOMENT: &str = "shortened\t";

/// How much each model can hold, for each account. Asked once for each version
/// of Claude Code.
struct Rooms {
    file: PathBuf,
    /// The version these are from: the program behind its link.
    version: String,
    known: BTreeMap<(String, String), Room>,
    /// When conversations of each account were shortened. This stays true for
    /// another version.
    shortened: BTreeMap<String, Vec<Shortened>>,
    failed: HashMap<(String, String), Instant>,
}

impl Rooms {
    fn open(file: PathBuf, program: Option<&Path>) -> Self {
        let version = program.and_then(|program| std::fs::canonicalize(program).ok());
        let version = version.map_or_else(String::new, |path| path.to_string_lossy().into_owned());
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut lines = text.lines();
        let same = lines.next() == Some(&version);
        let (moments, lines): (Vec<_>, Vec<_>) = lines.partition(|line| line.starts_with(MOMENT));
        let mut shortened: BTreeMap<String, Vec<Shortened>> = BTreeMap::new();
        for line in moments {
            let mut parts = line.split('\t').skip(1);
            let mut next = || parts.next();
            if let (Some(account), Some(model), Some(at), Some(tokens)) =
                (next(), next(), next(), next())
                && let (Ok(at), Ok(tokens)) = (at.parse(), tokens.parse())
            {
                let model = model.to_owned();
                let known = shortened.entry(account.to_owned()).or_default();
                known.push(Shortened { at, model, tokens });
            }
        }
        let known = lines.into_iter().filter(|_| same).filter_map(|line| {
            let mut parts = line.split('\t');
            let mut next = || parts.next().map(str::to_owned);
            let name = (next()?, next()?);
            let tokens = next()?.parse().ok()?;
            let spare = next()?.parse().ok()?;
            Some((name, Room { tokens, spare }))
        });
        Self {
            known: known.collect(),
            shortened,
            file,
            version,
            failed: HashMap::new(),
        }
    }

    fn name(account: &Path, model: &str) -> (String, String) {
        (account.to_string_lossy().into_owned(), model.to_owned())
    }

    fn of(&self, account: &Path, model: &str) -> Option<&Room> {
        self.known.get(&Self::name(account, model))
    }

    fn usual(&self, account: &Path, model: &str) -> Option<u64> {
        let known = self.shortened.get(&*account.to_string_lossy())?;
        usual(known, model)
    }

    /// Learns from what happened in one conversation.
    fn remember(&mut self, account: &Path, last: &[Shortened]) {
        if last.is_empty() {
            return;
        }
        let account = account.to_string_lossy().into_owned();
        let known = self.shortened.entry(account).or_default();
        let before = known.clone();
        for moment in last {
            claude::remember(known, moment.clone());
        }
        if *known != before {
            self.save();
        }
    }

    fn learn(&mut self, asker: &Asker, account: &Path, model: &str, goes_on: impl Fn() -> bool) {
        let name = Self::name(account, model);
        let waits = self.failed.get(&name);
        if self.known.contains_key(&name) || waits.is_some_and(|at| at.elapsed() < LATER) {
            return;
        }
        let answer = asker.ask(account, &["/context", "--model", model], goes_on);
        let Some(room) = answer.as_deref().and_then(Room::read) else {
            self.failed.insert(name, Instant::now());
            return;
        };
        self.known.insert(name, room);
        self.save();
    }

    fn save(&self) {
        let mut text = format!("{}\n", self.version);
        for ((account, model), room) in &self.known {
            text += &format!("{account}\t{model}\t{}\t{}\n", room.tokens, room.spare);
        }
        for (account, known) in &self.shortened {
            for Shortened { at, model, tokens } in known {
                text += &format!("{MOMENT}{account}\t{model}\t{at}\t{tokens}\n");
            }
        }
        // Without the file, it is asked again the next time.
        let _asked_again = std::fs::write(&self.file, text).is_err();
    }
}
