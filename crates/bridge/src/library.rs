//! Finds conversations and commands. A thread of its own reads what the AI programs
//! saved, bit by bit, and answers searches in between.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arabic::letters::is_mark;
use arabic::side::{Hint, Side, side};
use assistants::Assistant;
use calls::typed_in;
use claude::{Saved, accounts};
use find::{Kind, News, Ran, RanFound, Rank, Said, Source, Store, TalkFound, Wanted, fold};
use talks::{By, Name, Part, Piece, goes_on_from, read_from, saved, titles, typed, usual_home};

use crate::ffi::{Fit, Span};
use crate::files::{completed, listed};
use crate::post::{Receiver, Sender, lock, post};

/// How much of a conversation is read before searches get their turn.
const STEP: u64 = 16 * 1024 * 1024;
/// How long a look for new things counts while somebody types a search.
const SOON: Duration = Duration::from_secs(1);
/// How often it looks by itself.
const AGAIN: Duration = Duration::from_secs(60);
/// How often an open search is answered anew while it learns.
const FRESHEN: Duration = Duration::from_millis(500);

/// Antigravity may write whole texts beside the shortened ones so much later, in
/// seconds.
const WHOLE: u64 = 10 * 60;

/// How the search names a conversation.
pub(crate) fn source_of(name: &Name) -> Source {
    Source {
        assistant: match name.assistant {
            Assistant::Claude => String::new(),
            other => other.command().to_owned(),
        },
        account: name.home.clone(),
        conversation: name.id.clone(),
    }
}

/// The one that the search knows so.
pub(crate) fn name_of_source(source: &Source) -> Option<Name> {
    let assistant = match &*source.assistant {
        "" => Assistant::Claude,
        command => Assistant::of_command(command)?,
    };
    Name::new(assistant, source.account.clone(), &source.conversation)
}

/// The answer to a search.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Found {
    /// What was looked for.
    pub(crate) text: String,
    /// The conversations that fit, the best first.
    pub(crate) talks: Vec<TalkFound>,
    /// The commands that fit, the best first.
    pub(crate) commands: Vec<RanFound>,
    /// The files of the project that fit, and where their paths begin.
    pub(crate) files: Vec<FileFound>,
    pub(crate) root: PathBuf,
    /// How many of each there are in all.
    pub(crate) talks_many: usize,
    pub(crate) commands_many: usize,
    pub(crate) files_many: usize,
    /// It has not read everything yet.
    pub(crate) learning: bool,
}

/// A file that fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileFound {
    /// From the top of the project on.
    pub(crate) path: String,
    /// The parts that fit.
    pub(crate) marks: Vec<Range<usize>>,
}

/// What is looked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sought {
    pub(crate) text: String,
    /// So many of each kind.
    pub(crate) most: usize,
    /// Files are looked for in the project it belongs to, if it isn't empty.
    pub(crate) folder: PathBuf,
}

/// What a person may want to type, and where.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Typed {
    pub(crate) session: u32,
    pub(crate) line: String,
    pub(crate) folder: PathBuf,
}

/// One thing they may want.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guess {
    /// All of the command.
    pub(crate) line: String,
    /// What is shown of it.
    pub(crate) shown: String,
    /// It comes from a file, not from what ran before.
    pub(crate) is_file: bool,
}

/// So many of each kind.
const MOST_GUESSES: usize = 4;
/// So many files at least, so that those chosen before are among them.
const FILES: usize = 60;
/// So many of the newest conversations are at hand, open ones among them.
const NEWEST: usize = 60;

/// What the window asks for. Each is done once, the search first.
#[derive(Default)]
struct Wishes {
    search: Option<Sought>,
    /// Nobody looks at answers any more.
    rest: bool,
    guess: Option<Typed>,
    ran: Vec<Ran>,
    learn: bool,
    clear: bool,
    /// The conversations that were called.
    calls: Option<HashSet<Source>>,
    over: bool,
}

struct Shared {
    wishes: Mutex<Wishes>,
    called: Condvar,
    /// The conversations that changed last, the newest first.
    newest: Mutex<Vec<TalkFound>>,
    answers: Sender<Found>,
    guesses: Sender<(Typed, Vec<Guess>)>,
}

/// Everything that was said and run.
pub(crate) struct Library {
    shared: Arc<Shared>,
    found: Receiver<Found>,
    guessed: Receiver<(Typed, Vec<Guess>)>,
    thread: Option<JoinHandle<()>>,
}

fn work(shared: &Shared, file: &Path, home: &Path) {
    let mut reader = Reader {
        store: Store::open(file),
        home: home.to_owned(),
        queue: VecDeque::new(),
        typed: HashMap::new(),
        titles: HashMap::new(),
        calls: HashSet::new(),
        looked: Instant::now(),
        files: None,
    };
    reader.take_history();
    reader.look();
    let mut open: Option<Sought> = None;
    let mut answered = Instant::now();
    // Whether an answer would be another one now, and the newest conversations.
    let mut stale = false;
    let mut moved = true;
    loop {
        // What was read before is told before it waits.
        let wishes = shared.next(moved || !reader.queue.is_empty(), AGAIN);
        if wishes.over {
            return;
        }
        if wishes.clear {
            reader.store.clear();
            reader.queue.clear();
            stale = true;
            moved = true;
        }
        if let Some(calls) = wishes.calls {
            reader.calls = calls;
            moved = true;
            stale = true;
        }
        for ran in wishes.ran {
            reader.store.ran(ran);
            stale = true;
        }
        if let Some(typed) = wishes.guess {
            let guesses = reader.guess(&typed);
            shared.guesses.send((typed, guesses));
        }
        let since = reader.looked.elapsed();
        if since >= AGAIN || wishes.clear || (wishes.learn && since >= SOON) {
            let changed = reader.look();
            stale |= changed;
            moved |= changed;
        }
        if wishes.rest {
            open = None;
            // By the next time, there may be others.
            reader.files = None;
        }
        let asked = wishes.search.is_some();
        open = wishes.search.or(open);
        if !asked && !reader.queue.is_empty() {
            stale |= reader.step();
            // Whoever waits wants to know that this is all.
            stale |= reader.queue.is_empty();
            moved = true;
        }
        if moved && reader.queue.is_empty() {
            let newest = reader.store.latest(&reader.calls, NEWEST);
            *lock(&shared.newest) = newest;
            moved = false;
        }
        let due = reader.queue.is_empty() || answered.elapsed() >= FRESHEN;
        if let Some(sought) = open.as_ref().filter(|_| asked || (stale && due)) {
            if !sought.text.trim().is_empty() {
                reader.list(&sought.folder);
            }
            shared.answers.send(reader.answer(sought));
            answered = Instant::now();
            stale = false;
            // Most often this is known before the first letter comes.
            reader.list(&sought.folder);
        }
    }
}

/// What the thread knows, and what it has still to read.
struct Reader {
    store: Store,
    home: PathBuf,
    queue: VecDeque<(Name, Saved)>,
    /// What the person typed in the programs that list it.
    typed: HashMap<Assistant, Vec<talks::Typed>>,
    titles: HashMap<Source, String>,
    /// The conversations that were called.
    calls: HashSet<Source>,
    /// When it last looked for new things.
    looked: Instant,
    files: Option<Files>,
}

/// The files of a project, each with its path folded.
struct Files {
    folder: PathBuf,
    root: PathBuf,
    paths: Vec<(String, String)>,
}

impl Reader {
    fn take_history(&mut self) {
        if self.store.has_history() {
            return;
        }
        let file = if cfg!(windows) {
            const FILE: &str =
                r"AppData\Roaming\Microsoft\Windows\PowerShell\PSReadLine\ConsoleHost_history.txt";
            FILE
        } else {
            ".bash_history"
        };
        let bytes = std::fs::read(self.home.join(file)).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        let is_time = |line: &str| {
            (line.strip_prefix('#'))
                .is_some_and(|time| !time.is_empty() && time.bytes().all(|b| b.is_ascii_digit()))
        };
        let lines = text.lines().map(str::trim_end).filter(|line| {
            // PowerShell ends a line so that goes on in the next one.
            let is_part = cfg!(windows) && line.ends_with('`');
            !line.is_empty()
                && !is_part
                && !is_time(line)
                && !line.contains(|c: char| c.is_control())
        });
        self.store.take_history(lines.map(str::to_owned).collect());
    }

    /// Looks for conversations that are new, longer or gone. Returns whether
    /// one was forgotten or has another title.
    fn look(&mut self) -> bool {
        self.looked = Instant::now();
        let mut there: HashMap<Source, (Name, Saved)> = HashMap::new();
        let mut take = |name: Name, saved: Saved| {
            let source = source_of(&name);
            // A project that was moved may have left a shorter copy behind.
            let known = there.get(&source).map_or(0, |(_, known)| known.size);
            if saved.size >= known {
                there.insert(source, (name, saved));
            }
        };
        for account in accounts(&self.home) {
            for (name, saved) in saved(Assistant::Claude, &account) {
                take(name, saved);
            }
        }
        self.titles.clear();
        for assistant in [Assistant::Codex, Assistant::Antigravity] {
            let Some(home) = usual_home(assistant, &self.home) else {
                continue;
            };
            self.typed.insert(assistant, typed(assistant, &home));
            for (id, title) in titles(assistant, &home) {
                if let Some(name) = Name::new(assistant, home.clone(), &id) {
                    self.titles.insert(source_of(&name), title);
                }
            }
            for (name, saved) in saved(assistant, &home) {
                if !will_be_whole(&saved) {
                    take(name, saved);
                }
            }
        }
        let is_gone = |source: &&Source| {
            let read = self.store.place(source).map_or(0, |(read, _)| read);
            (there.get(source)).is_none_or(|(_, saved)| saved.size < read)
        };
        let gone: Vec<_> = self.store.sources().filter(is_gone).cloned().collect();
        for source in &gone {
            self.store.forget(source);
        }
        let mut queue: Vec<_> = (there.into_iter())
            .filter(|(source, (_, saved))| {
                let place = self.store.place(source);
                place.is_none_or(|(read, _)| read < saved.size)
            })
            .map(|(_, it)| it)
            .collect();
        queue.sort_unstable_by_key(|(_, saved)| std::cmp::Reverse(saved.changed));
        self.queue = queue.into();
        self.take_titles() || !gone.is_empty()
    }

    /// A title may come after the last words. Returns whether there was one.
    fn take_titles(&mut self) -> bool {
        let is_other = |(source, title): &(&Source, &String)| {
            let known = self.store.known_as(source);
            known.is_some_and(|(_, known)| known != Some(title))
        };
        let others = self.titles.iter().filter(is_other);
        let others: Vec<_> = { others }
            .filter_map(|(source, title)| {
                let (read, changed) = self.store.place(source)?;
                Some(News {
                    source: source.clone(),
                    kind: None,
                    folder: None,
                    title: Some(title.clone()),
                    read,
                    changed,
                    said: Vec::new(),
                })
            })
            .collect();
        let many = others.len();
        for news in others {
            self.store.add(news);
        }
        many > 0
    }

    /// What a conversation is, and where it belongs, by what a part of it tells. Only
    /// its beginning tells who began it.
    fn place_of(&self, name: &Name, part: &Part, first: bool) -> (Option<Kind>, Option<PathBuf>) {
        if name.assistant == Assistant::Claude {
            return (None, part.folder.clone());
        }
        if first && part.by == By::Itself {
            return (Some(Kind::Helper), None);
        }
        let began = part.pieces.iter().find_map(|piece| match piece {
            Piece::Asked(words) => Some(words.at),
            _ => None,
        });
        let typed = self
            .typed
            .get(&name.assistant)
            .map_or(&[][..], Vec::as_slice);
        let typed = typed_in(typed, name, began.filter(|_| first));
        let kind = match typed {
            Some(_) => Some(Kind::Chat),
            None if !first => None,
            None if part.by == By::Person => Some(Kind::Chat),
            None => Some(Kind::Run),
        };
        let folder = typed.and_then(|typed| typed.folder.clone());
        (kind, part.folder.clone().or(folder))
    }

    /// Reads a piece of the next conversation. Returns whether it brought words.
    fn step(&mut self) -> bool {
        let Some((name, saved)) = self.queue.front() else {
            return false;
        };
        let source = source_of(name);
        let mut begin = self.store.place(&source).map_or(0, |(read, _)| read);
        if name.assistant == Assistant::Codex && !goes_on_from(&saved.file, begin) {
            self.store.forget(&source);
            begin = 0;
        }
        let part = read_from(name, &saved.file, begin, STEP).unwrap_or_default();
        if part.read <= begin {
            // Its last line is being written, or it can't be read.
            self.queue.pop_front();
            return false;
        }
        let (kind, folder) = self.place_of(name, &part, begin == 0);
        let known = self.store.known_as(&source);
        let is_helper = kind.or(known.map(|(kind, _)| kind)) == Some(Kind::Helper);
        let said = part.pieces.into_iter().filter_map(|piece| {
            let (by_person, words) = match piece {
                Piece::Asked(words) => (true, words),
                Piece::Said(words) => (false, words),
                Piece::Did(_) => return None,
            };
            (!is_helper).then_some(Said {
                by_person,
                at: words.at,
                text: words.text,
            })
        });
        let news = News {
            kind,
            folder,
            title: part.title.or_else(|| self.titles.get(&source).cloned()),
            read: part.read,
            changed: saved.changed,
            said: said.collect(),
            source,
        };
        let brought = !news.said.is_empty() || news.title.is_some();
        if part.read >= saved.size {
            self.queue.pop_front();
        }
        self.store.add(news);
        brought
    }

    /// What ran here, the files here, and what ran elsewhere.
    fn guess(&self, typed: &Typed) -> Vec<Guess> {
        let known = self
            .store
            .guesses(&typed.line, &typed.folder, 2 * MOST_GUESSES);
        let (mut here, elsewhere): (Vec<_>, Vec<_>) =
            known.into_iter().partition(|(_, here)| *here);
        here.truncate(MOST_GUESSES);
        let ran = |(line, _): (String, bool)| Guess {
            shown: line.clone(),
            line,
            is_file: false,
        };
        let files = completed(&typed.line, &typed.folder, &self.home, MOST_GUESSES);
        let files = files.into_iter().map(|(line, shown)| Guess {
            line,
            shown,
            is_file: true,
        });
        let mut guesses: Vec<Guess> = here.into_iter().map(ran).collect();
        for guess in files.chain(elsewhere.into_iter().map(ran)) {
            if guesses.iter().all(|known| known.line != guess.line) {
                guesses.push(guess);
            }
        }
        guesses.retain(|guess| !term::has_hidden_controls(&guess.line));
        guesses.truncate(2 * MOST_GUESSES);
        guesses
    }

    fn list(&mut self, folder: &Path) {
        let known = self.files.as_ref().map(|files| &*files.folder);
        if folder.as_os_str().is_empty() || known == Some(folder) {
            return;
        }
        let (root, paths) = listed(folder, &self.home);
        self.files = Some(Files {
            folder: folder.to_owned(),
            root,
            paths: (paths.into_iter())
                .map(|path| {
                    let folded = fold(&path);
                    (path, folded)
                })
                .collect(),
        });
    }

    /// Those whose name fits come first, then those with a short path.
    fn files(&self, wanted: &Wanted, most: usize) -> (Vec<FileFound>, usize) {
        let paths = self.files.iter().flat_map(|files| &files.paths);
        let name = |path: &str| path.rfind('/').map_or(0, |at| at + 1);
        let mut found: Vec<_> = paths
            .filter_map(|(path, folded)| {
                let rank = wanted.rank(path, folded)?;
                let named = wanted.rank(&path[name(path)..], &folded[name(folded)..]);
                Some((named.is_none(), rank, path.len(), path))
            })
            .collect();
        found.sort_unstable();
        let many = found.len();
        let found = (found.into_iter().take(most))
            .map(|(.., path)| FileFound {
                marks: wanted.marks(path),
                path: path.clone(),
            })
            .collect();
        (found, many)
    }

    fn answer(&self, sought: &Sought) -> Found {
        let Sought { text, most, .. } = sought;
        let wanted = Wanted::new(text);
        let mut found = Found {
            text: text.clone(),
            learning: !self.queue.is_empty(),
            ..Found::default()
        };
        // Signs that nothing can be found by find nothing.
        if wanted.is_some() || text.trim().is_empty() {
            let wanted = wanted.as_ref();
            (found.talks, found.talks_many) = self.store.talks(wanted, &self.calls, *most);
            (found.commands, found.commands_many) = self.store.commands_counted(wanted, *most);
        }
        if let (Some(wanted), Some(files)) = (&wanted, &self.files)
            && files.folder == sought.folder
        {
            (found.files, found.files_many) = self.files(wanted, (*most).max(FILES));
            found.root.clone_from(&files.root);
        }
        found
    }
}

/// Of some conversations there are only shortened texts at first.
fn will_be_whole(saved: &Saved) -> bool {
    let is_short = saved.file.ends_with("transcript.jsonl");
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_secs());
    let changed = u64::try_from(saved.changed).unwrap_or_default();
    is_short && now.saturating_sub(changed) < WHOLE
}

impl Shared {
    /// Takes the wishes. Without any, it waits, unless there is work.
    fn next(&self, work: bool, longest: Duration) -> Wishes {
        let wishes = lock(&self.wishes);
        let idle = |wishes: &mut Wishes| !work && !wishes.any();
        let (mut wishes, _) = (self.called)
            .wait_timeout_while(wishes, longest, idle)
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *wishes)
    }
}

impl Wishes {
    fn any(&self) -> bool {
        self.search.is_some()
            || self.rest
            || self.guess.is_some()
            || !self.ran.is_empty()
            || self.learn
            || self.clear
            || self.calls.is_some()
            || self.over
    }
}

impl Library {
    /// Opens the file it keeps, and begins to learn what is new in the home of
    /// a person.
    pub(crate) fn open(file: &Path, home: &Path) -> std::io::Result<Self> {
        let (answers, found) = post()?;
        let (guesses, guessed) = post()?;
        let shared = Arc::new(Shared {
            wishes: Mutex::default(),
            called: Condvar::new(),
            newest: Mutex::default(),
            answers,
            guesses,
        });
        let thread = std::thread::Builder::new().name("library".into()).spawn({
            let (shared, file, home) = (Arc::clone(&shared), file.to_owned(), home.to_owned());
            move || work(&shared, &file, &home)
        })?;
        Ok(Self {
            shared,
            found,
            guessed,
            thread: Some(thread),
        })
    }

    fn ask(&self, wish: impl FnOnce(&mut Wishes)) {
        wish(&mut lock(&self.shared.wishes));
        self.shared.called.notify_one();
    }

    /// Looks for something. A newer search takes the place of an older one, and
    /// is answered again while more is learned, until [`Library::rest`].
    pub(crate) fn search(&self, sought: Sought) {
        self.ask(|wishes| {
            wishes.search = Some(sought);
            wishes.rest = false;
            // What was said a moment ago counts, too.
            wishes.learn = true;
        });
    }

    /// Nobody looks at the answers any more.
    pub(crate) fn rest(&self) {
        self.ask(|wishes| {
            wishes.search = None;
            wishes.rest = true;
        });
    }

    /// Asks what a person may want who typed this. Only the newest is answered.
    pub(crate) fn guess(&self, typed: Typed) {
        self.ask(|wishes| wishes.guess = Some(typed));
    }

    /// Readable when there are guesses to take.
    pub(crate) fn guess_wake(&self) -> i32 {
        self.guessed.wake()
    }

    pub(crate) fn take_guesses(&mut self) -> Option<(Typed, Vec<Guess>)> {
        self.guessed.take()
    }

    pub(crate) fn ran(&self, ran: Ran) {
        self.ask(|wishes| wishes.ran.push(ran));
    }

    /// Forgets everything. Conversations that are still on the disk are learned
    /// again.
    pub(crate) fn clear(&self) {
        self.ask(|wishes| wishes.clear = true);
    }

    /// Says which were called. They are not among the newest, and a search finds
    /// them behind the chats.
    pub(crate) fn know_calls(&self, calls: HashSet<Source>) {
        self.ask(|wishes| wishes.calls = Some(calls));
    }

    /// The conversations that changed last, the newest first. Nothing until all
    /// have been read.
    pub(crate) fn newest(&self) -> Vec<TalkFound> {
        lock(&self.shared.newest).clone()
    }

    /// Readable when there is an answer to take.
    pub(crate) fn wake(&self) -> i32 {
        self.found.wake()
    }

    /// The newest answer.
    pub(crate) fn take_found(&mut self) -> Option<Found> {
        self.found.take()
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        self.ask(|wishes| wishes.over = true);
        if let Some(thread) = self.thread.take() {
            // It has nothing to say when it broke.
            let _broke = thread.join().is_err();
        }
    }
}

/// Whether a text fits a search. Without one, everything does.
pub(crate) fn fit(wanted: &str, text: &str) -> Fit {
    let folded = find::fold(text);
    let wanted = match Wanted::new(wanted) {
        Some(wanted) => wanted,
        None => {
            return Fit {
                fits: true,
                exact: true,
                spans: spans(text, &[]),
            };
        }
    };
    let rank = wanted.rank(text, &folded);
    Fit {
        fits: rank.is_some(),
        exact: rank == Some(Rank::Exact),
        spans: spans(text, &wanted.marks(text)),
    }
}

/// Whether a text begins on the right, by the rule of the terminal.
pub(crate) fn starts_right(text: &str) -> bool {
    side(text, Hint::default()) == Side::Right
}

/// Cuts a text where it fits. Whole words are marked, because a colour that
/// changes inside an Arabic word would tear its letters apart. Signs that act
/// on other text are left out.
pub(crate) fn spans(text: &str, marks: &[Range<usize>]) -> Vec<Span> {
    let in_word = |letter: char| letter.is_alphanumeric() || is_mark(letter) || letter == 'ـ';
    let mut spans: Vec<Span> = Vec::new();
    let mut add = |piece: &str, marked: bool| {
        let hidden =
            |letter: &char| letter.is_control() || term::has_hidden_controls(&letter.to_string());
        let piece = piece.chars().filter(|letter| !hidden(letter));
        match spans.last_mut().filter(|last| last.marked == marked) {
            Some(last) => last.text.extend(piece),
            None => spans.push(Span {
                text: piece.collect(),
                marked,
            }),
        }
    };
    let mut done = 0;
    for mark in marks {
        let before = text[..mark.start].trim_end_matches(in_word).len();
        let after = &text[mark.end..];
        let end = mark.end + after.len() - after.trim_start_matches(in_word).len();
        // A mark may begin with a sign that belongs to no word.
        let begin = if text[mark.start..].starts_with(in_word) {
            before
        } else {
            mark.start
        };
        let begin = begin.max(done);
        if begin > done {
            add(&text[done..begin], false);
        }
        if end > begin {
            add(&text[begin..end], true);
        }
        done = done.max(end);
    }
    if done < text.len() {
        add(&text[done..], false);
    }
    spans.retain(|span| !span.text.is_empty());
    spans
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use tempfile::TempDir;

    use super::*;

    /// Only against waiting forever: a slow disk needs its time.
    const LIMIT: Duration = Duration::from_secs(60);
    const ONE: &str = "3f2b8c1e-0000-4000-8000-000000000001";
    const TWO: &str = "3f2b8c1e-0000-4000-8000-000000000002";

    struct Room {
        folder: TempDir,
        library: Library,
    }

    fn line(who: &str, text: &str) -> String {
        format!(
            r#"{{"type":"{who}","timestamp":"2026-12-29T01:00:00.000Z","cwd":"/home/me/موقعي","message":{{"content":[{{"type":"text","text":"{text}"}}]}}}}"#
        ) + "\n"
    }

    fn talk(home: &Path, account: &str, name: &str, text: &str) -> PathBuf {
        let folder = home.join(account).join("projects/x");
        std::fs::create_dir_all(&folder).expect("made");
        let file = folder.join(format!("{name}.jsonl"));
        let mut known = std::fs::read_to_string(&file).unwrap_or_default();
        known.push_str(text);
        std::fs::write(&file, known).expect("written");
        file
    }

    impl Room {
        fn new(prepare: impl FnOnce(&Path)) -> Self {
            let folder = tempfile::tempdir().expect("a folder");
            prepare(folder.path());
            let library = Self::library(&folder);
            Self { folder, library }
        }

        fn library(folder: &TempDir) -> Library {
            Library::open(&folder.path().join("data/library"), folder.path()).expect("it opens")
        }

        fn again(self) -> Self {
            let Self { folder, library } = self;
            drop(library);
            let library = Self::library(&folder);
            Self { folder, library }
        }

        /// Waits until the answer is as wanted.
        fn until(&mut self, text: &str, done: impl Fn(&Found) -> bool) -> Found {
            let begin = Instant::now();
            let sought = || Sought {
                text: text.to_owned(),
                most: 5,
                folder: self.folder.path().join("site"),
            };
            self.library.search(sought());
            loop {
                if let Some(found) = self.library.take_found().filter(|found| found.text == text) {
                    if done(&found) {
                        return found;
                    }
                    if !found.learning {
                        self.library.search(sought());
                    }
                }
                assert!(begin.elapsed() < LIMIT, "never came: {text}");
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        fn talks(&mut self, text: &str) -> Vec<String> {
            let found = self.until(text, |found| !found.learning).talks.into_iter();
            found.map(|found| found.source.conversation).collect()
        }
    }

    #[test]
    fn conversations_of_all_accounts_are_found() {
        let mut room = Room::new(|home| {
            talk(home, ".claude", ONE, &line("user", "أصلح أحمد الموقع"));
            talk(
                home,
                ".claude-work",
                TWO,
                &line("assistant", "قال احمد نعم"),
            );
        });
        let found = room.until("أحمد", |found| found.talks.len() == 2);
        let first = &found.talks[0];
        assert_eq!(first.source.conversation, ONE);
        assert_eq!(first.source.account, room.folder.path().join(".claude"));
        assert_eq!(first.folder, Path::new("/home/me/موقعي"));
        assert_eq!(first.title.text, "أصلح أحمد الموقع");
        assert_eq!(found.talks[1].source.conversation, TWO);
    }

    #[test]
    fn the_files_of_the_project_are_found_by_name_first() {
        let mut room = Room::new(|home| {
            let folder = home.join("site/header");
            std::fs::create_dir_all(&folder).expect("made");
            for file in ["header/a.css", "الرأس.md", "my header.css", "b.css"] {
                std::fs::write(home.join("site").join(file), "").expect("written");
            }
        });
        room.until("", |found| found.files.is_empty());
        let found = room.until("header", |found| found.files.len() == 2);
        let paths: Vec<_> = found.files.iter().map(|file| &*file.path).collect();
        assert_eq!(paths, ["my header.css", "header/a.css"]);
        assert_eq!(found.files[0].marks.first(), Some(&(3..9)));
        assert_eq!(found.root, room.folder.path().join("site"));
        assert_eq!(room.until("css", |_| true).files_many, 3);
        let found = room.until("الراس", |found| found.files.len() == 1);
        assert_eq!((found.talks_many, found.commands_many), (0, 0));
    }

    #[test]
    fn the_newest_conversations_are_at_hand_without_a_search() {
        let mut room = Room::new(|home| {
            talk(home, ".claude", ONE, &line("user", "first"));
        });
        let names = |room: &Room| -> Vec<String> {
            let newest = room.library.newest().into_iter();
            newest.map(|talk| talk.source.conversation).collect()
        };
        let until = |room: &Room, wanted: &[&str]| {
            let begin = Instant::now();
            while names(room) != wanted {
                assert!(begin.elapsed() < LIMIT, "{:?}", names(room));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        until(&room, &[ONE]);
        let home = room.folder.path().to_owned();
        let file = talk(&home, ".claude", TWO, &line("user", "second"));
        let later = std::time::SystemTime::now() + Duration::from_secs(60);
        let opened = std::fs::File::options().append(true).open(&file);
        opened
            .and_then(|file| file.set_modified(later))
            .expect("later");
        room.until("second", |found| found.talks.len() == 1);
        until(&room, &[TWO, ONE]);
        std::fs::remove_file(&file).expect("removed");
        room.until("second", |found| found.talks.is_empty());
        until(&room, &[ONE]);
    }

    #[test]
    fn what_was_read_before_is_at_hand_at_once() {
        let mut room = Room::new(|home| {
            talk(home, ".claude", ONE, &line("user", "first"));
        });
        assert_eq!(room.talks("first"), [ONE]);
        // Nothing is new now, and nobody asks for anything.
        let room = room.again();
        let begin = Instant::now();
        while room.library.newest().is_empty() {
            assert!(begin.elapsed() < AGAIN / 6, "it waits for something new");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn many_that_are_left_out_push_nobody_away() {
        let id = |number: usize| format!("{number:08}-0000-4000-8000-123456789abc");
        let room = Room::new(|home| {
            talk(home, ".claude", ONE, &line("user", "first"));
            for number in 0..NEWEST + 5 {
                talk(home, ".claude", &id(number), &line("user", "called"));
            }
        });
        let others = (0..NEWEST + 5).map(|number| Source {
            assistant: String::new(),
            account: room.folder.path().join(".claude"),
            conversation: id(number),
        });
        room.library.know_calls(others.collect());
        let begin = Instant::now();
        let newest = loop {
            let newest = room.library.newest();
            if newest.len() == 1 {
                break newest;
            }
            assert!(begin.elapsed() < LIMIT, "never came: {}", newest.len());
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(newest[0].source.conversation, ONE);
    }

    /// A conversation with Codex that was begun from somewhere.
    fn codex(home: &Path, name: &str, from: (&str, &str), text: &str) -> PathBuf {
        let folder = home.join(".codex/sessions/2027/01/01");
        std::fs::create_dir_all(&folder).expect("made");
        let file = folder.join(format!("rollout-2027-01-01T10-00-00-{name}.jsonl"));
        let line = |kind: &str, payload: &str| {
            format!(
                r#"{{"timestamp":"2027-01-01T10:00:00.000Z","type":"{kind}","payload":{payload}}}"#
            ) + "\n"
        };
        let (source, originator) = from;
        let begin =
            format!(r#"{{"cwd":"/home/me/موقعي","source":{source},"originator":"{originator}"}}"#);
        let said = line("session_meta", &begin) + &line("event_msg", &spoken(text));
        std::fs::write(&file, said).expect("written");
        file
    }

    fn spoken(text: &str) -> String {
        format!(
            r#"{{"type":"item_completed","item":{{"type":"UserMessage","content":[{{"type":"text","text":"{text}"}}]}}}}"#
        )
    }

    fn agy(home: &Path, name: &str, text: &str) -> PathBuf {
        let folder = home
            .join(".gemini/antigravity-cli/brain")
            .join(name)
            .join(".system_generated/logs");
        std::fs::create_dir_all(&folder).expect("made");
        let file = folder.join("transcript_full.jsonl");
        let line = format!(
            r#"{{"type":"USER_INPUT","status":"DONE","created_at":"2027-01-01T10:00:00Z","content":"{text}"}}"#
        );
        std::fs::write(&file, line + "\n").expect("written");
        file
    }

    impl Room {
        /// The newest, once they are as wanted.
        fn newest(&self, wanted: &[&str]) -> Vec<TalkFound> {
            let begin = Instant::now();
            loop {
                let newest = self.library.newest();
                let names = newest.iter().map(|talk| &*talk.source.conversation);
                let names: Vec<_> = names.collect();
                if names == wanted {
                    return newest;
                }
                assert!(begin.elapsed() < LIMIT, "{names:?}");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    #[test]
    fn chats_with_the_others_are_found_and_their_runs_behind_them() {
        const RUN: &str = "3f2b8c1e-0000-4000-8000-000000000003";
        const HELPER: &str = "3f2b8c1e-0000-4000-8000-000000000004";
        let mut room = Room::new(|home| {
            codex(home, ONE, (r#""vscode""#, "codex-tui"), "Mend the gate");
            codex(home, RUN, (r#""exec""#, "codex_exec"), "the gate");
            let helper = (r#"{"subagent":{}}"#, "codex-tui");
            codex(home, HELPER, helper, "the gate");
        });
        let found = room.until("the gate", |found| {
            !found.learning && found.talks.len() == 2
        });
        let found: Vec<_> = { found.talks.iter() }
            .map(|talk| (&*talk.source.conversation, talk.is_call))
            .collect();
        assert_eq!(found, [(ONE, false), (RUN, true)]);
        let chat = &room.newest(&[ONE])[0];
        assert_eq!(chat.source.assistant, "codex");
        assert_eq!(chat.folder, Path::new("/home/me/موقعي"));
        assert_eq!(chat.title.text, "Mend the gate");
        // The title comes later than the words.
        let home = room.folder.path().to_owned();
        let index = format!(r#"{{"id":"{ONE}","thread_name":"The garden gate"}}"#);
        std::fs::write(home.join(".codex/session_index.jsonl"), index).expect("written");
        room.until("garden", |found| found.talks.len() == 1);
        assert_eq!(room.newest(&[ONE])[0].title.text, "The garden gate");
        // The person goes on with the run.
        let typed = format!(r#"{{"session_id":"{RUN}","ts":5,"text":"x"}}"#);
        std::fs::write(home.join(".codex/history.jsonl"), typed).expect("written");
        let file = home.join(format!(
            ".codex/sessions/2027/01/01/rollout-2027-01-01T10-00-00-{RUN}.jsonl"
        ));
        let mut known = std::fs::read_to_string(&file).expect("read");
        known += &format!(
            "{{\"timestamp\":\"2027-01-01T11:00:00Z\",\"type\":\"event_msg\",\"payload\":{}}}\n",
            spoken("And the fence?")
        );
        std::fs::write(&file, known).expect("written");
        let found = room.until("the fence", |found| found.talks.len() == 1);
        assert!(!found.talks[0].is_call);
    }

    #[test]
    fn what_was_typed_in_antigravity_is_a_chat() {
        let mut room = Room::new(|home| {
            agy(home, ONE, "Mend the gate");
            agy(home, TWO, "the gate");
            let typed = [
                // One that a command was asked doesn't stand there.
                r#"{"display":"x","timestamp":5000,"workspace":"/other"}"#.to_owned(),
                format!(
                    r#"{{"display":"x","timestamp":6000,"workspace":"/garden","conversationId":"{ONE}"}}"#
                ),
            ];
            let history = home.join(".gemini/antigravity-cli/history.jsonl");
            std::fs::write(history, typed.join("\n")).expect("written");
        });
        let found = room.until("the gate", |found| {
            !found.learning && found.talks.len() == 2
        });
        assert!(!found.talks[0].is_call && found.talks[1].is_call);
        assert_eq!(found.talks[0].folder, Path::new("/garden"));
        assert_eq!(found.talks[1].folder, Path::new(""));
        assert_eq!(room.newest(&[ONE])[0].source.assistant, "agy");
    }

    #[test]
    fn what_is_packed_later_stands_there_once() {
        let mut room = Room::new(|home| {
            codex(home, ONE, (r#""vscode""#, "codex-tui"), "Mend the gate");
        });
        assert_eq!(room.talks("gate"), [ONE]);
        let plain = (room.folder.path()).join(format!(
            ".codex/sessions/2027/01/01/rollout-2027-01-01T10-00-00-{ONE}.jsonl"
        ));
        let text = std::fs::read(&plain).expect("read");
        let level = ruzstd::encoding::CompressionLevel::Fastest;
        let packed = ruzstd::encoding::compress_to_vec(&*text, level);
        std::fs::write(plain.with_extension("jsonl.zst"), &packed).expect("written");
        std::fs::remove_file(&plain).expect("removed");
        let mut room = room.again();
        room.newest(&[ONE]);
        assert_eq!(room.talks("gate"), [ONE]);
        // Codex unpacks it to go on, and it is longer then.
        std::fs::write(&plain, &text).expect("written");
        std::fs::remove_file(plain.with_extension("jsonl.zst")).expect("removed");
        let mut room = room.again();
        room.newest(&[ONE]);
        assert_eq!(room.talks("gate"), [ONE]);
    }

    #[test]
    fn what_is_added_changed_and_removed_is_noticed() {
        let mut room = Room::new(|home| {
            talk(home, ".claude", ONE, &line("user", "first"));
        });
        assert_eq!(room.talks("first"), [ONE]);
        let home = room.folder.path().to_owned();
        let file = talk(&home, ".claude", ONE, &line("assistant", "second"));
        room.until("second", |found| found.talks.len() == 1);
        assert_eq!(room.talks("first"), [ONE]);
        // Shorter than before, so it is another one.
        std::fs::write(&file, line("user", "third")).expect("written");
        room.until("third", |found| found.talks.len() == 1);
        assert_eq!(room.talks("first"), [""; 0]);
        std::fs::remove_file(&file).expect("removed");
        room.until("third", |found| found.talks.is_empty());
        let mut room = room.again();
        assert_eq!(room.talks("third"), [""; 0]);
    }

    #[test]
    fn what_was_read_is_not_read_again() {
        let mut room = Room::new(|home| {
            talk(home, ".claude", ONE, &line("user", "first"));
        });
        assert_eq!(room.talks("first"), [ONE]);
        // The same length, so only another look at the beginning would tell.
        let file = (room.folder.path()).join(format!(".claude/projects/x/{ONE}.jsonl"));
        std::fs::write(&file, line("user", "other") + &line("user", "added")).expect("written");
        let mut room = room.again();
        assert_eq!(room.talks("added"), [ONE]);
        assert_eq!(room.talks("first"), [ONE]);
        assert_eq!(room.talks("other"), [""; 0]);
    }

    #[test]
    fn the_history_of_the_shell_is_taken_in_once() {
        let history = "#1735430000\nls -la\ncargo test\n\u{1}bad\ncargo test\n";
        let mut room = Room::new(|home| {
            std::fs::write(home.join(".bash_history"), history).expect("written");
        });
        let lines = |found: &Found| -> Vec<String> {
            found
                .commands
                .iter()
                .map(|one| one.ran.line.clone())
                .collect()
        };
        let found = room.until("", |found| !found.commands.is_empty());
        assert_eq!(lines(&found), ["cargo test", "ls -la"]);
        room.library.ran(Ran {
            line: "make".into(),
            folder: Some("/x".into()),
            at: 5,
            code: Some(2),
            took: 3,
        });
        room.until("", |found| lines(found) == ["make", "cargo test", "ls -la"]);
        std::fs::write(room.folder.path().join(".bash_history"), "new\n").expect("written");
        let mut room = room.again();
        room.until("", |found| lines(found).len() == 3);
        room.library.clear();
        room.until("", |found| found.commands.is_empty());
        let mut room = room.again();
        assert!(room.until("", |found| !found.learning).commands.is_empty());
    }

    #[test]
    fn a_long_conversation_keeps_nobody_waiting() {
        let noise = format!("{{\"type\":\"x\",\"y\":\"{}\"}}\n", "z".repeat(1_000_000));
        let mut room = Room::new(|home| {
            let file = talk(home, ".claude", ONE, &line("user", "begin"));
            let mut file = std::fs::OpenOptions::new()
                .append(true)
                .open(file)
                .expect("opened");
            for _ in 0..400 {
                file.write_all(noise.as_bytes()).expect("written");
            }
            file.write_all(line("user", "the end").as_bytes())
                .expect("written");
        });
        let begin = Instant::now();
        room.until("begin", |_| true);
        assert!(
            begin.elapsed() < Duration::from_millis(500),
            "{:?}",
            begin.elapsed()
        );
        let begin = Instant::now();
        let room = room.again();
        assert!(
            begin.elapsed() < Duration::from_millis(500),
            "{:?}",
            begin.elapsed()
        );
        let mut room = room;
        assert_eq!(room.talks("the end"), [ONE]);
    }

    #[test]
    fn whole_words_are_marked() {
        let marked = |wanted: &str, text: &str| -> String {
            let spans = fit(wanted, text).spans.into_iter();
            let one = |span: Span| {
                if span.marked {
                    format!("[{}]", span.text)
                } else {
                    span.text
                }
            };
            spans.map(one).collect()
        };
        assert_eq!(
            marked("ملف", "افتح الملفات من هنا"),
            "افتح [الملفات] من هنا"
        );
        assert_eq!(marked("test", "cargo test-all"), "cargo [test]-all");
        assert_eq!(marked("a nana", "banana split"), "[banana] split");
        assert_eq!(marked("--", "ls --all"), "ls [--all]");
        assert_eq!(marked("", "a\u{202e}b"), "ab");
        assert_eq!(marked("x", "abc"), "abc");
        assert!(!fit("x", "abc").fits);
        assert!(fit("احمد", "أحمد").fits && !fit("احمد", "أحمد").exact);
    }

    #[test]
    fn answers_come_by_themselves_only_while_somebody_looks() {
        let mut room = Room::new(|_| {});
        room.until("later", |found| !found.learning);
        room.library.rest();
        std::thread::sleep(Duration::from_millis(50));
        let _last = room.library.take_found();
        room.library.ran(Ran {
            line: "later".into(),
            folder: None,
            at: 1,
            code: None,
            took: 0,
        });
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(room.library.take_found(), None);
    }

    /// Prints times and sizes, never what was said.
    #[test]
    #[ignore = "a measurement of the person's own conversations, for an optimised build"]
    fn learns_a_real_home() {
        let store = tempfile::tempdir().expect("a folder");
        let file = store.path().join("library.db");
        let home = std::env::home_dir().expect("a home");
        let memory = || {
            let status = std::fs::read_to_string("/proc/self/status").expect("read");
            let of = |name: &str| {
                let line = status.lines().find(|line| line.starts_with(name));
                line.expect("there").replace('\t', " ")
            };
            format!("{}, {}", of("VmRSS"), of("VmHWM"))
        };
        let mut library = Library::open(&file, &home).expect("it opens");
        let sought = |text: &str| Sought {
            text: text.to_owned(),
            most: 20,
            folder: PathBuf::new(),
        };
        let mut find = |text: &str| {
            let begin = std::time::Instant::now();
            library.search(sought(text));
            let mut first = None;
            loop {
                if let Some(found) = library.take_found().filter(|found| found.text == text) {
                    let first = *first.get_or_insert(begin.elapsed());
                    if !found.learning {
                        let (talks, commands) = (found.talks.len(), found.commands.len());
                        return (first, begin.elapsed(), talks, commands);
                    }
                }
                std::thread::sleep(Duration::from_micros(200));
            }
        };
        eprintln!("(first answer, all learned, conversations, commands)");
        eprintln!("learning: {:?}", find("الملف"));
        let size = std::fs::metadata(&file).expect("kept").len();
        eprintln!("{}; the store holds {} MB", memory(), size / 1_000_000);
        for text in ["ا", "الملفات", "test", "astro page", "مفقود تماما"] {
            eprintln!("{text}: {:?}", find(text));
        }
        drop(library);
        let begin = std::time::Instant::now();
        let mut library = Library::open(&file, &home).expect("it opens");
        library.search(sought("الملف"));
        while library.take_found().is_none_or(|found| found.learning) {
            std::thread::sleep(Duration::from_micros(200));
        }
        eprintln!("opened again and learned the news: {:?}", begin.elapsed());
    }
}
