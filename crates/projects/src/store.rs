//! Keeps the layout and the output of sessions on the disk.

use std::collections::{BTreeMap, HashMap};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::layout::{Layout, SessionId};

/// Files of another version are not ours to read.
const VERSION: u32 = 1;
/// Output is kept this long.
const KEPT: Duration = Duration::from_secs(14 * 24 * 60 * 60);
/// The longest that a program takes to let go of what it had from us as it began.
const STARTING: Duration = Duration::from_millis(50);
/// No session shows more old output than this many bytes.
const MOST: u64 = 512 * 1024;

const LAYOUT: &str = "layout.json";
const OUTPUT: &str = "output";
const DRAFTS: &str = "drafts";
const ACCOUNTS: &str = "accounts";
const PICTURES: &str = "pictures";
const DAMAGED: &str = "damaged-";

#[derive(Serialize, Deserialize)]
struct Saved<T> {
    version: u32,
    layout: T,
}

/// The number of an error, which tells the window what to say. 0 when there is
/// none. It is the one that C knows it by, also where the system counts otherwise.
#[must_use]
pub fn number_of(error: &std::io::Error) -> i32 {
    /// For bytes that are no text.
    const NO_TEXT: i32 = if cfg!(windows) { 42 } else { 84 };
    match error.raw_os_error() {
        Some(number) if cfg!(windows) => number_on_windows(number),
        Some(number) => number,
        None if error.kind() == ErrorKind::InvalidData => NO_TEXT,
        None => 0,
    }
}

/// Other numbers of Windows are told from those of C by what is added to them.
fn number_on_windows(number: i32) -> i32 {
    match number {
        // Not found: file, path, disk, network place, wrong name.
        2 | 3 | 15 | 21 | 53 | 67 | 123 | 161 | 267 => 2,
        // Not allowed, in use, or stopped by the guard against viruses.
        5 | 32 | 33 | 225 | 1314 => 13,
        // The disk is full.
        39 | 112 => 28,
        // It can only be read.
        19 => 30,
        // A fault of the disk.
        23 | 1117 => 5,
        // No memory.
        8 | 14 | 1450 | 1455 => 12,
        // Too much is open.
        4 => 24,
        // No program.
        193 | 216 => 8,
        other => other + 100_000,
    }
}

/// Whether changes are saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Saving {
    /// They are.
    #[default]
    Yes,
    /// No: another window of ours saves here already.
    Elsewhere,
    /// No: the folder can't be used. The number is the system's reason, see
    /// [`number_of`].
    Impossible(i32),
}

/// How the opening of a store went.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Opened {
    /// Where damaged data was put aside.
    pub damaged: Option<PathBuf>,
    /// Whether anything is saved from now on.
    pub saving: Saving,
}

/// What there is of a session's output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The output of earlier runs.
    pub before: String,
    /// Where it stands.
    pub older: Vec<PathBuf>,
    /// The file for a new run.
    pub file: PathBuf,
}

/// What belongs to a message that is being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// Its text.
    Text,
    /// The pictures that go with it.
    Pictures,
    /// Notes that are not in it yet.
    Notes,
}

impl Piece {
    /// All there are.
    pub const ALL: [Self; 3] = [Self::Text, Self::Pictures, Self::Notes];

    /// The end of its file's name.
    fn ending(self) -> &'static str {
        match self {
            Self::Text => "txt",
            Self::Pictures => "pictures",
            Self::Notes => "notes",
        }
    }
}

/// The folder where everything is saved. Closing it finishes the last save.
pub struct Store {
    folder: PathBuf,
    saver: Option<Saver>,
    /// Held as long as the store is open.
    _lock: Option<File>,
}

impl Store {
    /// Opens a folder, which is made if it isn't there. This always gives a
    /// layout, if need be an empty one.
    #[must_use]
    pub fn open(folder: &Path, now: SystemTime) -> (Self, Layout, Opened) {
        let mut store = Self {
            folder: folder.to_owned(),
            saver: None,
            _lock: None,
        };
        let mut opened = Opened::default();
        match lock(folder) {
            Ok(Some(lock)) => store._lock = Some(lock),
            Ok(None) => opened.saving = Saving::Elsewhere,
            Err(error) => opened.saving = Saving::Impossible(number_of(&error)),
        }
        let layout = match std::fs::read(folder.join(LAYOUT)) {
            Ok(bytes) => read(&bytes),
            Err(error) if error.kind() == ErrorKind::NotFound => Some(Layout::default()),
            Err(error) => {
                opened.saving = Saving::Impossible(number_of(&error));
                Some(Layout::default())
            }
        };
        let layout = layout.unwrap_or_else(|| {
            if opened.saving == Saving::Yes {
                match set_aside(folder, now) {
                    Ok(place) => opened.damaged = Some(place),
                    // Nothing may be written over it, then.
                    Err(error) => opened.saving = Saving::Impossible(number_of(&error)),
                }
            }
            Layout::default()
        });
        if opened.saving == Saving::Yes {
            match Saver::start() {
                Ok(saver) => store.saver = Some(saver),
                Err(error) => opened.saving = Saving::Impossible(number_of(&error)),
            }
        }
        (store, layout, opened)
    }

    /// Whether this store saves anything.
    #[must_use]
    pub fn saves(&self) -> bool {
        self.saver.is_some()
    }

    /// Saves the layout soon. Of several in a row, the last one counts.
    pub fn save(&self, layout: &Layout) {
        let Some(saver) = &self.saver else { return };
        let saved = Saved {
            version: VERSION,
            layout,
        };
        if let Ok(bytes) = serde_json::to_vec_pretty(&saved) {
            saver.put(self.folder.join(LAYOUT), Some(bytes.into()));
        }
    }

    /// Waits until everything is saved.
    pub fn flush(&self) {
        if let Some(saver) = &self.saver {
            let busy = |desk: &mut Desk| !desk.next.is_empty() || !desk.writing.is_empty();
            let _done = saver
                .shared
                .changed
                .wait_while(saver.desk(), busy)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Why the last save went wrong, if it did.
    #[must_use]
    pub fn trouble(&self) -> Option<i32> {
        self.saver.as_ref()?.desk().trouble
    }

    /// What earlier runs of a session printed, and where the next one goes.
    /// `None` when nothing is saved.
    #[must_use]
    pub fn output(&self, id: SessionId, now: SystemTime) -> Option<Kept> {
        self.saver.as_ref()?;
        let folder = self.output_of(id);
        let mut older = parts(&folder);
        // The newest ones that fit together.
        let mut room = MOST;
        let mut fits = true;
        let keep = |part: &PathBuf| {
            let size = std::fs::metadata(part).map_or(0, |about| about.len());
            fits = fits && size <= room && !is_old(part, now);
            room = room.saturating_sub(size);
            fits
        };
        let kept: Vec<bool> = older.iter().rev().map(keep).collect();
        let mut kept = kept.into_iter().rev();
        older.retain(|part| {
            let keep = kept.next().unwrap_or_default();
            if !keep {
                remove(part);
            }
            keep
        });
        let read = |part: &PathBuf| std::fs::read(part).unwrap_or_default();
        let before = older
            .iter()
            .map(|part| String::from_utf8_lossy(&read(part)).into_owned())
            .collect();
        let began = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        let mut number = began.as_millis();
        let name = |number| folder.join(format!("{number:015}.txt"));
        while older.last().is_some_and(|last| *last >= name(number)) {
            // The clock was turned back.
            number += KEPT.as_millis();
        }
        Some(Kept {
            before,
            older,
            file: name(number),
        })
    }

    /// The output that was saved before the file a session writes now.
    #[must_use]
    pub fn older_than(&self, id: SessionId, file: &Path) -> Vec<PathBuf> {
        let mut older = parts(&self.output_of(id));
        older.retain(|part| *part < *file);
        older
    }

    /// Where a session goes on to write, told the file from before. Its folder
    /// may have another name since.
    #[must_use]
    pub fn again(&self, id: SessionId, file: &Path) -> PathBuf {
        self.output_of(id)
            .join(file.file_name().unwrap_or_default())
    }

    /// Saves output again that was deleted with its session.
    pub fn put_output_back(&self, id: SessionId, text: &str, now: SystemTime) {
        let (Some(saver), false) = (&self.saver, text.is_empty()) else {
            return;
        };
        if let Some(kept) = self.output(id, now) {
            saver.put(kept.file, Some(text.as_bytes().into()));
            // It is read again as soon as the session shows.
            self.flush();
        }
    }

    /// Deletes the saved output of a session.
    pub fn forget_output(&self, id: SessionId) {
        if self.saves() {
            remove(&self.output_of(id));
        }
    }

    /// The message that was being written in a session.
    #[must_use]
    pub fn draft(&self, id: SessionId) -> String {
        self.piece(id, Piece::Text)
    }

    /// What belongs to that message.
    #[must_use]
    pub fn piece(&self, id: SessionId, piece: Piece) -> String {
        let file = self.draft_of(id, piece);
        let waiting = self.saver.as_ref().and_then(|saver| {
            let desk = saver.desk();
            let new = desk.next.get(&file).or_else(|| desk.writing.get(&file));
            new.cloned()
        });
        // Nothing there, and nothing readable, are both an empty box.
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        match waiting {
            Some(bytes) => bytes.map(|bytes| text(&bytes)).unwrap_or_default(),
            None => text(&std::fs::read(file).unwrap_or_default()),
        }
    }

    /// Keeps that message. An empty one is deleted.
    pub fn keep_draft(&self, id: SessionId, text: &str) {
        self.keep_piece(id, Piece::Text, text);
    }

    /// Keeps what belongs to it. Nothing is deleted.
    pub fn keep_piece(&self, id: SessionId, piece: Piece, text: &str) {
        if let Some(saver) = &self.saver {
            let bytes = (!text.is_empty()).then(|| text.as_bytes().into());
            saver.put(self.draft_of(id, piece), bytes);
        }
    }

    /// An empty file for a picture, which only the person can read. It is
    /// deleted as late as output is.
    ///
    /// # Errors
    ///
    /// When the disk does not take it.
    pub fn new_picture(&self, now: SystemTime) -> std::io::Result<PathBuf> {
        let folder = self.folder.join(PICTURES);
        private::folder(&folder)?;
        let mut number = now
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        loop {
            let file = folder.join(format!("{number}.png"));
            let mut options = private::file();
            match options.write(true).create_new(true).open(&file) {
                Ok(_) => return Ok(file),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(error),
            }
        }
    }

    /// Writes down which account of Claude Code a session uses, for its shell
    /// to read. Returns the file, if there can be one.
    #[must_use]
    pub fn tell_account(&self, id: SessionId, account: Option<&Path>) -> Option<PathBuf> {
        let file = self.folder.join(ACCOUNTS).join(id.0.to_string());
        let mut text = account.map_or_else(Vec::new, |folder| {
            folder.as_os_str().as_encoded_bytes().into()
        });
        text.push(0);
        // The shell reads it right away, so this can't wait for the saver.
        (self.saves() && replace(&file, &text).is_ok()).then_some(file)
    }

    /// Forgets that again.
    pub fn forget_account(&self, id: SessionId) {
        if self.saves() {
            remove(&self.folder.join(ACCOUNTS).join(id.0.to_string()));
        }
    }

    /// Deletes output that is too old, or of sessions that are gone.
    pub fn tidy(&self, layout: &Layout, now: SystemTime) {
        if !self.saves() {
            return;
        }
        for entry in entries(&self.folder.join(OUTPUT)) {
            let id = entry
                .file_name()
                .and_then(|name| name.to_str()?.parse().ok());
            let known = id.is_some_and(|id| layout.session(SessionId(id)).is_some());
            if !known {
                remove(&entry);
                continue;
            }
            for part in entries(&entry) {
                let is_draft = part.extension().is_none_or(|kind| kind != "txt");
                if is_draft || is_old(&part, now) {
                    remove(&part);
                }
            }
        }
        for picture in entries(&self.folder.join(PICTURES)) {
            if is_old(&picture, now) {
                remove(&picture);
            }
        }
        for draft in entries(&self.folder.join(DRAFTS)) {
            let id = draft.file_stem().and_then(|name| name.to_str());
            let id = id.and_then(|name| name.parse().ok());
            let known = id.is_some_and(|id| layout.session(SessionId(id)).is_some());
            let ending = draft.extension().and_then(|kind| kind.to_str());
            let ours = Piece::ALL
                .iter()
                .any(|piece| ending == Some(piece.ending()));
            if !known || !ours {
                remove(&draft);
            }
        }
        for told in entries(&self.folder.join(ACCOUNTS)) {
            let id = told.file_name().and_then(|name| name.to_str());
            let id = id.and_then(|name| name.parse().ok());
            if id.is_none_or(|id| layout.session(SessionId(id)).is_none()) {
                remove(&told);
            }
        }
        for entry in entries(&self.folder) {
            let name = entry.file_name().unwrap_or_default().to_string_lossy();
            if name.starts_with(DAMAGED) && is_old(&entry, now) {
                remove(&entry.join(OUTPUT));
            }
        }
    }

    fn output_of(&self, id: SessionId) -> PathBuf {
        self.folder.join(OUTPUT).join(id.0.to_string())
    }

    fn draft_of(&self, id: SessionId, piece: Piece) -> PathBuf {
        let name = format!("{}.{}", id.0, piece.ending());
        self.folder.join(DRAFTS).join(name)
    }
}

/// Whether another program has the saved files of this folder open now.
#[must_use]
pub fn is_open(folder: &Path) -> bool {
    let lock = File::open(folder.join("lock"));
    lock.is_ok_and(|lock| matches!(taken(&lock), Err(TryLockError::WouldBlock)))
}

/// Takes the lock. A program that is being started holds it too, for some
/// milliseconds, until it has begun. So another one counts only if it stays.
fn taken(lock: &File) -> Result<(), TryLockError> {
    let begin = Instant::now();
    loop {
        match lock.try_lock() {
            Err(TryLockError::WouldBlock) if begin.elapsed() < STARTING => {
                std::thread::sleep(Duration::from_millis(2));
            }
            taken => return taken,
        }
    }
}

/// The lock on a folder, or `None` when another program holds it.
fn lock(folder: &Path) -> std::io::Result<Option<File>> {
    private::folder(folder)?;
    // It may be from a time when it wasn't.
    #[cfg(unix)]
    std::fs::set_permissions(folder, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    let lock = private_file().open(folder.join("lock"))?;
    match taken(&lock) {
        Ok(()) => Ok(Some(lock)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn private_file() -> OpenOptions {
    let mut options = private::file();
    options.write(true).create(true).truncate(true);
    options
}

fn read(bytes: &[u8]) -> Option<Layout> {
    let version: Saved<serde::de::IgnoredAny> = serde_json::from_slice(bytes).ok()?;
    if version.version != VERSION {
        return None;
    }
    let saved: Saved<Layout> = serde_json::from_slice(bytes).ok()?;
    let mut layout = saved.layout;
    layout.repair();
    Some(layout)
}

/// Moves what can't be read to a place of its own, with the output and the
/// drafts that belong to it: numbers of sessions begin anew.
fn set_aside(folder: &Path, now: SystemTime) -> std::io::Result<PathBuf> {
    let now = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let place = (now.as_secs()..)
        .map(|number| folder.join(format!("{DAMAGED}{number}")))
        .find(|place| !place.exists())
        .unwrap_or_else(|| folder.join(DAMAGED));
    private::folder(&place)?;
    for belongings in [OUTPUT, DRAFTS] {
        let there = folder.join(belongings);
        if there.exists() {
            std::fs::rename(there, place.join(belongings))?;
        }
    }
    std::fs::rename(folder.join(LAYOUT), place.join(LAYOUT))?;
    Ok(place)
}

fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path())
}

/// The files of a session's runs, the oldest first.
fn parts(folder: &Path) -> Vec<PathBuf> {
    let is_part = |file: &PathBuf| file.extension().is_some_and(|kind| kind == "txt");
    let mut parts: Vec<_> = entries(folder).filter(is_part).collect();
    parts.sort();
    parts
}

fn is_old(file: &Path, now: SystemTime) -> bool {
    let changed = std::fs::metadata(file).and_then(|about| about.modified());
    changed.is_ok_and(|changed| now.duration_since(changed).is_ok_and(|age| age > KEPT))
}

/// Deletes a file or a folder of ours. What can't be deleted now is tried again
/// at the next start.
fn remove(path: &Path) {
    let _left = if path.is_dir() {
        std::fs::remove_dir_all(path).is_err()
    } else {
        std::fs::remove_file(path).is_err()
    };
}

/// Writes on a thread of its own, so that a slow disk never holds up the window.
struct Saver {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    desk: Mutex<Desk>,
    changed: Condvar,
}

/// The new content of files. Those with none are deleted.
type News = BTreeMap<PathBuf, Option<Arc<[u8]>>>;

#[derive(Default)]
struct Desk {
    next: News,
    /// What is on its way to the disk at this moment.
    writing: News,
    over: bool,
    trouble: Option<i32>,
}

impl Saver {
    fn start() -> std::io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let theirs = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("saver".to_owned())
            .spawn(move || theirs.work())?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.shared.desk()
    }

    fn put(&self, file: PathBuf, content: Option<Arc<[u8]>>) {
        self.desk().next.insert(file, content);
        self.shared.changed.notify_all();
    }
}

impl Shared {
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        let mut written = HashMap::new();
        loop {
            let mut desk = self
                .changed
                .wait_while(self.desk(), |desk| desk.next.is_empty() && !desk.over)
                .unwrap_or_else(PoisonError::into_inner);
            let next = std::mem::take(&mut desk.next);
            if next.is_empty() {
                return;
            }
            desk.writing.clone_from(&next);
            drop(desk);
            let mut trouble = None;
            for (file, content) in next {
                let Some(bytes) = content else {
                    written.remove(&file);
                    remove(&file);
                    continue;
                };
                if written.get(&file) == Some(&bytes) {
                    continue;
                }
                match replace(&file, &bytes) {
                    Ok(()) => drop(written.insert(file, bytes)),
                    Err(error) => trouble = Some(number_of(&error)),
                }
            }
            let mut desk = self.desk();
            desk.writing.clear();
            desk.trouble = trouble;
            drop(desk);
            self.changed.notify_all();
        }
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.desk().over = true;
        self.shared.changed.notify_all();
        if let Some(thread) = self.thread.take() {
            // It only ends early if it broke, and then there is nothing to save.
            let _broken = thread.join().is_err();
        }
    }
}

/// Puts a whole new file in the place of the old one, also if the computer
/// stops in between.
fn replace(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        private::folder(folder)?;
    }
    let draft = file.with_extension("draft");
    let mut new = private_file().open(&draft)?;
    new.write_all(bytes)?;
    new.sync_all()?;
    std::fs::rename(&draft, file)
}

#[cfg(test)]
mod tests {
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

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    struct Disk {
        folder: tempfile::TempDir,
        now: SystemTime,
    }

    impl Disk {
        fn new() -> Self {
            Self {
                folder: tempfile::tempdir().expect("a folder"),
                now: SystemTime::now(),
            }
        }

        fn path(&self) -> PathBuf {
            self.folder.path().join("data")
        }

        fn open(&self) -> (Store, Layout, Opened) {
            Store::open(&self.path(), self.now)
        }

        /// Leaves output of a session, printed some days ago.
        fn print(&self, id: SessionId, text: &str, days: u32) -> PathBuf {
            let folder = self.path().join("output").join(id.0.to_string());
            std::fs::create_dir_all(&folder).expect("a folder");
            let then = self.now - DAY * days;
            let since = then.duration_since(UNIX_EPOCH).expect("after 1970");
            let file = folder.join(format!("{:015}.txt", since.as_millis()));
            std::fs::write(&file, text).expect("written");
            let handle = File::options().write(true).open(&file).expect("there");
            handle.set_modified(then).expect("set");
            file
        }
    }

    fn some_layout() -> Layout {
        let mut layout = Layout::default();
        layout.add_project(Path::new("/w/موقعي"));
        let one = layout.open(Path::new("/w/موقعي/src"), None, None);
        layout.open(Path::new("/"), None, Some(one));
        layout.rename(one, "الخادم");
        layout.window.text_size = Some(14.5);
        layout
    }

    #[test]
    fn what_is_saved_comes_back() {
        let disk = Disk::new();
        let (store, layout, opened) = disk.open();
        assert_eq!((layout, opened), (Layout::default(), Opened::default()));
        store.save(&Layout::default());
        store.save(&some_layout());
        drop(store);
        let (_store, layout, opened) = disk.open();
        assert_eq!((layout, opened), (some_layout(), Opened::default()));
    }

    #[test]
    fn drafts_come_back_until_their_session_goes() {
        let disk = Disk::new();
        let (store, ..) = disk.open();
        let layout = some_layout();
        let one = layout.sessions().next().expect("two").id;
        let gone = SessionId(77);
        assert_eq!(store.draft(one), "");
        store.keep_draft(one, "رسالة");
        store.keep_draft(one, "رسالة طويلة\n\nلم تكتمل ");
        store.keep_draft(gone, "old");
        // Also before the disk has it.
        assert_eq!(store.draft(one), "رسالة طويلة\n\nلم تكتمل ");
        store.save(&layout);
        drop(store);
        let file = disk.path().join(format!("drafts/{}.txt", one.0));
        assert!(is_private(&file));

        let (store, read, _) = disk.open();
        assert_eq!(read, layout);
        store.tidy(&read, disk.now + DAY * 100);
        assert_eq!(store.draft(one), "رسالة طويلة\n\nلم تكتمل ");
        assert_eq!(store.draft(gone), "");
        store.keep_draft(one, "");
        assert_eq!(store.draft(one), "");
        store.flush();
        assert!(!file.exists());
        store.keep_draft(one, "again");
        store.flush();
        store.forget_output(one);
        store.flush();
        assert_eq!(store.draft(one), "again");
    }

    #[test]
    fn pictures_and_notes_belong_to_the_draft() {
        let disk = Disk::new();
        let (store, ..) = disk.open();
        let layout = some_layout();
        let one = layout.sessions().next().expect("two").id;
        let gone = SessionId(77);
        store.keep_piece(one, Piece::Pictures, "/a.png\n/b.png");
        store.keep_piece(one, Piece::Notes, "a note");
        store.keep_piece(gone, Piece::Notes, "of nobody");
        assert_eq!(store.draft(one), "");
        store.save(&layout);
        store.flush();
        store.tidy(&layout, disk.now);
        assert_eq!(store.piece(one, Piece::Pictures), "/a.png\n/b.png");
        assert_eq!(store.piece(one, Piece::Notes), "a note");
        assert_eq!(store.piece(gone, Piece::Notes), "");
    }

    #[test]
    fn a_new_picture_is_only_for_the_person_and_goes_after_two_weeks() {
        let disk = Disk::new();
        let (store, layout, _) = disk.open();
        let now = SystemTime::now();
        let one = store.new_picture(now).expect("a place");
        std::fs::write(&one, "a picture").expect("written");
        let two = store.new_picture(now).expect("another");
        assert_ne!(one, two);
        assert_eq!(one.extension().and_then(|kind| kind.to_str()), Some("png"));
        let folder = one.parent().expect("a folder");
        assert!(is_private(folder) && is_private(&one));
        store.tidy(&layout, now + DAY * 13);
        assert!(one.exists());
        store.tidy(&layout, now + DAY * 15);
        assert!(!one.exists());
    }

    #[test]
    fn a_draft_is_there_while_it_is_saved() {
        let disk = Disk::new();
        let (store, ..) = disk.open();
        for time in 0..300 {
            let text = format!("draft {time}");
            store.keep_draft(SessionId(1), &text);
            let until = std::time::Instant::now() + Duration::from_micros(time % 40 * 10);
            while std::time::Instant::now() < until {
                assert_eq!(store.draft(SessionId(1)), text);
            }
        }
    }

    #[test]
    fn drafts_are_put_aside_with_damaged_data() {
        let disk = Disk::new();
        let (store, ..) = disk.open();
        store.keep_draft(SessionId(1), "not of the next one");
        drop(store);
        std::fs::write(disk.path().join("layout.json"), "{").expect("written");
        let (store, _, opened) = disk.open();
        let place = opened.damaged.expect("put aside");
        assert_eq!(store.draft(SessionId(1)), "");
        let aside = std::fs::read_to_string(place.join("drafts/1.txt"));
        assert_eq!(aside.expect("there"), "not of the next one");
    }

    #[test]
    fn a_flush_waits_for_the_disk() {
        let disk = Disk::new();
        let (store, ..) = disk.open();
        store.save(&some_layout());
        store.flush();
        let bytes = std::fs::read(disk.path().join("layout.json")).expect("saved");
        assert_eq!(read(&bytes), Some(some_layout()));
        assert_eq!(store.trouble(), None);
    }

    #[test]
    fn damaged_data_is_put_aside_with_its_output() {
        let whole = serde_json::to_string(&Saved {
            version: 1,
            layout: some_layout(),
        })
        .expect("written");
        let newer = whole.replace("\"version\":1", "\"version\":2");
        for text in ["", &whole[..whole.len() / 2], "nonsense", "[]", &newer] {
            let disk = Disk::new();
            disk.print(SessionId(2), "old", 1);
            std::fs::write(disk.path().join("layout.json"), text).expect("written");
            let (store, layout, opened) = disk.open();
            assert_eq!(layout, Layout::default(), "{text}");
            assert_eq!(opened.saving, Saving::Yes);
            let place = opened.damaged.expect("put aside");
            let kept = std::fs::read_to_string(place.join("layout.json")).expect("there");
            assert_eq!(kept, text);
            assert!(place.join("output/2").exists());
            assert!(!disk.path().join("output").exists());
            store.save(&some_layout());
            drop(store);
            assert_eq!(disk.open().1, some_layout());
        }
    }

    #[test]
    fn a_second_window_saves_nothing() {
        let disk = Disk::new();
        let (first, ..) = disk.open();
        first.save(&some_layout());
        first.flush();
        let (second, layout, opened) = disk.open();
        assert_eq!(layout, some_layout());
        assert_eq!(opened.saving, Saving::Elsewhere);
        second.save(&Layout::default());
        second.flush();
        assert_eq!(second.output(SessionId(2), disk.now), None);
        let output = disk.print(SessionId(77), "x", 1);
        second.tidy(&layout, disk.now);
        assert!(output.exists());
        drop((first, second));
        assert_eq!(disk.open().1, some_layout());
    }

    #[test]
    fn only_the_person_can_read_it() {
        let disk = Disk::new();
        std::fs::create_dir(disk.path()).expect("a folder");
        #[cfg(unix)]
        std::fs::set_permissions(
            disk.path(),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .expect("set");
        let (store, ..) = disk.open();
        store.save(&some_layout());
        store.flush();
        assert!(is_private(&disk.path()));
        assert!(is_private(&disk.path().join("layout.json")));
    }

    #[test]
    fn a_folder_that_cannot_be_used_still_opens() {
        let disk = Disk::new();
        std::fs::write(disk.path(), "a file, not a folder").expect("written");
        let (store, layout, opened) = disk.open();
        assert_eq!(layout, Layout::default());
        assert!(matches!(opened.saving, Saving::Impossible(_)));
        store.save(&some_layout());
        store.flush();
        assert_eq!(store.output(SessionId(1), disk.now), None);
    }

    #[test]
    fn output_of_earlier_runs_is_joined_in_order() {
        let disk = Disk::new();
        let (store, ..) = disk.open();
        let id = SessionId(4);
        let too_old = disk.print(id, "too old\n", 15);
        let first = disk.print(id, "أول\n", 13);
        let second = disk.print(id, "second\n", 1);
        let kept = store.output(id, disk.now).expect("kept");
        assert_eq!(kept.before, "أول\nsecond\n");
        assert_eq!(kept.older, [first.clone(), second.clone()]);
        assert_eq!(store.older_than(id, &kept.file), kept.older);
        assert_eq!(store.older_than(id, &second), [first]);
        assert!(kept.file > second && !kept.file.exists());
        assert!(!too_old.exists());
        // Also with a clock that was turned back.
        let earlier = store.output(id, disk.now - DAY * 3).expect("kept");
        assert!(earlier.file > second);
        store.forget_output(id);
        assert_eq!(store.output(id, disk.now).expect("kept").before, "");
    }

    #[test]
    fn old_output_does_not_grow_without_end() {
        let disk = Disk::new();
        let (store, ..) = disk.open();
        let id = SessionId(4);
        let large = "x".repeat(300 * 1024);
        let first = disk.print(id, &large, 3);
        let small = disk.print(id, "small", 2);
        let second = disk.print(id, &large, 1);
        let kept = store.output(id, disk.now).expect("kept");
        assert_eq!(kept.older, [small, second]);
        assert!(!first.exists());
    }

    #[test]
    fn output_of_sessions_that_are_gone_is_deleted() {
        let disk = Disk::new();
        let (store, ..) = disk.open();
        let layout = some_layout();
        let known = layout.focused().expect("one");
        let stays = disk.print(known, "stays", 2);
        let old = disk.print(known, "old", 20);
        let gone = disk.print(SessionId(99), "gone", 1);
        store.tidy(&layout, disk.now);
        assert!(stays.exists() && !old.exists() && !gone.exists());
    }
}
