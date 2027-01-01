//! One program in one terminal.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::BufReader;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use assistants::Assistant;
use ghostty_vt::screen::{CellSemanticContent, GridRef, TrackedGridRef};
use ghostty_vt::style::RgbColor;
use ghostty_vt::terminal::{
    ClipboardLocation, ColorScheme, Mode, Point, PointCoordinate, PointSpace, ScrollViewport,
};
use ghostty_vt::{Event, Terminal, TerminalOptions, snapshot};

use grid::{Report, Screen, Typed};
use turned::{Memory, Turned};

use crate::bell::Bell;
use crate::caret::keys_to;
use crate::commands::{everything, go_to_command, last_output, take_last_output};
use crate::copied::{Copied, Origin, is_hidden_control};
use crate::door::Stream;
use crate::glance::{Glance, branch_of, last_lines, said_last, served_in};
use crate::inbox::{Inbox, Next};
use crate::keep::{Keep, Keeper};
use crate::keys::{KeyPress, encode};
use crate::link::{self, Lasting};
use crate::links::{Link, begins_at, link_behind, link_in};
use crate::listings::{Listings, cursor, row_of, track};
use crate::messages::Message;
use crate::mouse::{
    At, Mouse, MouseButton, MouseEvent, MouseKind, is_full_screen, point, selected_text,
};
use crate::outline::{Section, outline};
use crate::paste::{PasteCheck, Reason, check, paste};
use crate::pty::{
    Device, Front, Listener, assistant_below, folder_in_front, hides_typing, name_in_front,
    process_in_front, run,
};
use crate::ran::Commands;
use crate::screen::ScreenReader;
use crate::search::{Matches, Search, count};
use crate::shell::{Program, Run, Shell, folder_in, is_listing};
use crate::signals::{STATUS_ANSWER, Scanner, Signal};
use crate::status::Records;
use crate::tidy::{tables, tidy};
use crate::wire::Frame;

/// More finished commands are not kept for a window that never takes them.
const MOST_RUNS: usize = 1000;
/// The grey of the sixteen colours.
const GREY: usize = 8;
/// How long a program may keep a half-drawn frame back.
const LONGEST_HOLD: Duration = Duration::from_secs(1);
/// How long to wait for the last output after the program itself has ended.
const LAST_WORDS: Duration = Duration::from_millis(200);

/// What to run, and where.
#[derive(Clone, Debug)]
pub struct SessionOptions {
    /// The program and its arguments.
    pub program: Vec<OsString>,
    /// The folder it starts in.
    pub folder: PathBuf,
    /// Width in cells.
    pub cols: u16,
    /// Height in cells.
    pub rows: u16,
    /// Output of an earlier time, shown dimmed above.
    pub before: String,
    /// Where to keep the output, if anywhere.
    pub keep: Option<Keep>,
    /// What the program finds set besides the usual, or not set at all.
    pub variables: Vec<(OsString, Option<OsString>)>,
    /// About how many lines that went by can still be seen.
    pub lines: u32,
}

/// How many lines a session keeps when nobody chose.
pub const USUAL_LINES: u32 = 14_000;

/// What so many lines take in the engine, in bytes. Lines differ, so this is
/// what usual ones take.
pub(crate) fn room_for(lines: u32) -> usize {
    usize::try_from(lines)
        .unwrap_or(usize::MAX)
        .saturating_mul(715)
}

/// Why a session could not start.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// No program was named.
    #[error("no program to run")]
    Empty,
    /// The folder does not exist.
    #[error("the folder {} is not there", .0.display())]
    Folder(PathBuf),
    /// The system gave no terminal device.
    #[error("the system gave no terminal")]
    Device(#[source] std::io::Error),
    /// The program could not be started.
    #[error("{program} could not start: {why}")]
    Start {
        /// The program's name.
        program: String,
        /// The system's reason.
        #[source]
        why: std::io::Error,
    },
    /// It goes on, but was started by a version that speaks another language.
    #[error("the session runs in another version")]
    OtherVersion,
}

/// How a session ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The program ended with this code.
    Exited(i32),
    /// The session itself broke, for this reason.
    Failed(String),
}

/// Something the window asks of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Send these bytes to the program.
    Input(Vec<u8>),
    /// A key went down or up.
    Key(KeyPress),
    /// The window came to the front, or left it.
    Focus(bool),
    /// The mouse did something.
    Mouse(MouseEvent),
    /// The wheel turned by some lines; up is negative. The event says where.
    Wheel(i32, MouseEvent),
    /// Copy what is selected. With nothing selected, the key that asked for it
    /// goes to the program.
    Copy(KeyPress),
    /// Copy what is selected, and select nothing any more. With nothing selected,
    /// the key goes to the program, which Ctrl+C stops.
    CopyOrKey(KeyPress),
    /// Copy and mark what the last command printed. Where there is nothing, an
    /// empty text says so.
    CopyOutput,
    /// Give all of the text that can be scrolled to.
    TakeEverything,
    /// Hand over what the last command printed, if it failed. See
    /// [`Session::take_failure`].
    TakeFailure,
    /// Hand over the output by commands. See [`Session::take_outline`].
    TakeOutline,
    /// Go some commands further down the output. Up is negative.
    GoToCommand(i32),
    /// Show the output from this row on, counted from its beginning.
    ScrollTo(u32),
    /// Paste a text, unless it needs a second look.
    Paste(String),
    /// The same for a text that would run something which can't be read in it. At
    /// a prompt it is always shown first.
    PasteUnseen(String),
    /// Paste a text the person has looked at.
    PasteAnyway(String),
    /// The program turns right-to-left text around itself, as Claude Code does on
    /// Windows. After it, what it left on the screen is still put right.
    TurnsText(bool),
    /// An AI writes here. What is copied of it is tidied, see [`crate::tidy`].
    TidyCopies(bool),
    /// Find the link at a place. It will be opened if `open` is set.
    FindLink {
        /// The place.
        at: At,
        /// The person clicked it.
        open: bool,
    },
    /// Draw with these colours, and tell programs that ask.
    Colours(Box<Colours>),
    /// The pane has a new size.
    Resize {
        /// Width in cells.
        cols: u16,
        /// Height in cells.
        rows: u16,
        /// Width and height of a cell in pixels.
        cell_px: (u32, u32),
    },
    /// Look for a text in all of the output, and mark it. Without a step, the
    /// last place is the current one; -1 goes to the one above, 1 below.
    Find {
        /// What to look for.
        text: String,
        /// The text is a pattern.
        pattern: bool,
        /// How many places to go on.
        step: i32,
    },
    /// Say how often a text is in the output, and show nothing of it.
    Count {
        /// What to look for.
        text: String,
        /// The text is a pattern.
        pattern: bool,
        /// Comes back with the answer.
        turn: u32,
    },
    /// Look what the session is about. See [`Session::glance`].
    Glance,
    /// Find every link in sight. See [`Session::take_hints`].
    FindHints,
    /// Mark nothing any more.
    EndFind,
    /// Keep the output here from now on, or nowhere.
    Keep(Option<Keep>),
    /// Let about so many lines that went by be seen from now on.
    KeepLines(u32),
    /// Whether the command stays above its output when it leaves at the top.
    KeepOnTop(bool),
    /// Whether each screen says what is being typed at the prompt.
    FollowTyping(bool),
    /// End the program and the session.
    Close,
    /// End only the session, and let the program go on without it. One that
    /// can't is ended, too.
    Leave,
}

/// The colours of a terminal, as red, green and blue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colours {
    /// Of letters without a colour of their own.
    pub text: [u8; 3],
    /// Behind them.
    pub ground: [u8; 3],
    /// Of the cursor.
    pub cursor: [u8; 3],
    /// The sixteen that programs call by number.
    pub sixteen: [[u8; 3]; 16],
    /// Light letters on a dark ground.
    pub night: bool,
}

/// A paste that waits for the person's word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Why.
    pub reason: Reason,
    /// The text, readable.
    pub shown: String,
    /// The text itself.
    pub text: String,
}

/// What the person wants with a button that no program takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The middle one: what was selected last, here.
    Paste,
    /// The right one: a menu.
    Menu {
        /// What the pointer is at.
        link: Option<Link>,
        /// Something is selected.
        selected: bool,
    },
}

/// A link in sight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// Where it begins.
    pub at: At,
    /// Where it leads.
    pub link: Link,
}

/// The answer to [`Command::FindLink`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// What is there.
    pub link: Option<Link>,
    /// The person clicked it.
    pub open: bool,
}

/// The screen down to the cursor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// The rows, the last one up to the cursor.
    pub rows: Vec<String>,
    /// The rest of the cursor's row, without dimmed letters.
    pub after: String,
    /// That rest is grey, as some programs draw a hint.
    pub greyed: bool,
    /// Whether the program shows the cursor.
    pub cursor: bool,
    /// What stands at the prompt, if [`Command::FollowTyping`] is on.
    pub typed: Option<Typed>,
}

impl Shown {
    /// `grey` is the grey of the sixteen colours.
    fn new(screen: &Screen, grey: Option<[u8; 3]>) -> Self {
        let Some(cursor) = screen.cursor else {
            return Self::default();
        };
        let (row, cell) = (usize::from(cursor.row), usize::from(cursor.cell));
        let mut rows: Vec<_> = screen
            .lines
            .iter()
            .take(row + 1)
            .map(|line| line.text.clone())
            .collect();
        let (mut after, mut greyed) = (String::new(), false);
        if let (Some(line), Some(text)) = (screen.lines.get(row), rows.last_mut()) {
            text.truncate(line.bytes_of(cell).start);
            let clear = (cell..line.cells.len()).filter(|cell| !line.look_of(*cell).dim);
            let mut letters = clear
                .clone()
                .filter(|cell| !line.text_of(*cell).trim().is_empty())
                .peekable();
            greyed = grey.is_some()
                && letters.peek().is_some()
                && letters.all(|cell| line.look_of(cell).fg == grey);
            after.extend(clear.map(|cell| line.text_of(cell)));
        }
        Self {
            rows,
            after,
            greyed,
            cursor: cursor.visible,
            typed: screen.typed.clone(),
        }
    }
}

enum Request {
    Command(Command),
    /// Someone waits to hear what the screen shows now, at its end perhaps.
    Look(SyncSender<Shown>, bool),
    ScreenTaken,
    ProgramSilent,
    ProgramEnded(i32),
    KeeperLost,
}

/// What the session's thread leaves for the window.
#[derive(Default)]
struct News {
    screen: Option<Screen>,
    ending: Option<Ending>,
    copied: Option<Copied>,
    question: Option<Question>,
    link: Option<Found>,
    asked: Option<Asked>,
    /// What the person selected with the mouse just now.
    chosen: Option<String>,
    shell: Shell,
    /// What is looked for was found so often.
    matches: Option<Matches>,
    counted: Option<(u32, u32)>,
    outline: Option<Vec<Section>>,
    failure: Option<String>,
    hints: Option<Vec<Hint>>,
    glance: Glance,
    message: Option<Message>,
    /// The commands that ended and were not taken yet.
    runs: Vec<Run>,
    /// Since when one runs.
    running_since: Option<Instant>,
    status: Option<Report>,
    worked: Option<SystemTime>,
    title: String,
    /// Everything that happened before is on the screen.
    back: bool,
    /// The bell has rung.
    awake: bool,
}

struct Shared {
    inbox: Inbox<Request>,
    news: Mutex<News>,
    /// The session's thread is through with its work.
    gone: (Mutex<bool>, Condvar),
    bell: Bell,
}

impl Shared {
    fn new() -> Result<Arc<Self>, SessionError> {
        let bell = Bell::new().map_err(SessionError::Device)?;
        Ok(Arc::new(Self {
            inbox: Inbox::new(),
            news: Mutex::default(),
            gone: (Mutex::new(false), Condvar::new()),
            bell,
        }))
    }

    fn news(&self) -> MutexGuard<'_, News> {
        self.news.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, change: impl FnOnce(&mut News)) {
        let mut news = self.news();
        change(&mut news);
        self.ring(&mut news);
    }

    fn ring(&self, news: &mut News) {
        if !news.awake {
            news.awake = self.bell.ring();
        }
    }

    /// Offers a new screen. Whoever has not taken the last one knows already
    /// that there is one, so a session out of sight never wakes the window.
    fn show(&self, screen: Screen) {
        let mut news = self.news();
        if news.screen.replace(screen).is_none() {
            self.ring(&mut news);
        }
    }

    fn copied(&self, text: String, origin: Origin) {
        self.tell(|news| news.copied = Some(Copied { text, origin }));
    }

    fn end(&self, ending: Ending) {
        self.tell(|news| {
            news.ending.get_or_insert(ending);
        });
    }
}

impl Listener for Shared {
    fn printed(&self, bytes: &[u8]) -> bool {
        self.inbox.output(bytes)
    }

    fn silent(&self) {
        self.inbox.request(Request::ProgramSilent);
    }

    fn ended(&self, code: i32) {
        self.inbox.request(Request::ProgramEnded(code));
    }

    fn lost(&self) {
        self.inbox.request(Request::KeeperLost);
    }
}

/// A program running in a terminal of its own. Dropping it ends the program.
pub struct Session {
    shared: Arc<Shared>,
    front: Front,
    leader: u32,
    lasts: bool,
    given_text: AtomicBool,
}

impl Session {
    /// Starts a program.
    ///
    /// # Errors
    ///
    /// When the folder is missing, or the system can't start the program.
    pub fn start(options: SessionOptions) -> Result<Self, SessionError> {
        let shared = Shared::new()?;
        let device = Device::start(&options, Arc::clone(&shared))?;
        Self::with(options, shared, device, None)
    }

    /// Starts a program that goes on when this window is gone.
    ///
    /// # Errors
    ///
    /// Like [`Session::start`], and when the program can't be kept.
    pub fn start_lasting(options: SessionOptions, lasting: &Lasting) -> Result<Self, SessionError> {
        let link = link::start(&options, lasting)?;
        Self::linked(options, link)
    }

    /// Shows a session that went on without a window. Its output is kept where
    /// `keep` says from now on.
    ///
    /// # Errors
    ///
    /// When the system has nothing left for it.
    pub fn resume(
        found: link::Found,
        keep: Option<Keep>,
        lines: u32,
    ) -> Result<Self, SessionError> {
        // The size and the rest come from the keeper.
        let options = SessionOptions {
            program: Vec::new(),
            folder: PathBuf::new(),
            cols: 80,
            rows: 24,
            before: String::new(),
            keep,
            variables: Vec::new(),
            lines,
        };
        Self::linked(options, found.link)
    }

    fn linked(options: SessionOptions, link: link::Link) -> Result<Self, SessionError> {
        let shared = Shared::new()?;
        let device = Device::of(link.stream, link.pty, link.hello.leader, link.hello.secret)
            .map_err(SessionError::Device)?;
        Self::with(options, shared, device, Some(link.from))
    }

    fn with(
        options: SessionOptions,
        shared: Arc<Shared>,
        device: Device,
        keeper: Option<BufReader<Stream>>,
    ) -> Result<Self, SessionError> {
        shared.news().back = keeper.is_none();
        let session = Self {
            shared: Arc::clone(&shared),
            front: device.front(),
            leader: device.leader(),
            lasts: device.lasts(),
            given_text: AtomicBool::new(false),
        };
        std::thread::Builder::new()
            .name("term-engine".to_owned())
            .spawn(move || {
                let _guard = FaultGuard {
                    shared: &shared,
                    device: &device,
                };
                match Engine::new(&options, &device, &shared) {
                    Ok(mut engine) => {
                        let caught_up = match keeper {
                            Some(keeper) => engine.catch_up(keeper),
                            None => Ok(()),
                        };
                        if let Err(error) = caught_up.and_then(|()| engine.run()) {
                            shared.end(Ending::Failed(format!(
                                "the terminal engine failed: {error}"
                            )));
                        }
                    }
                    Err(error) => {
                        shared.end(Ending::Failed(format!(
                            "the terminal engine did not start: {error}"
                        )));
                    }
                }
            })
            .map_err(SessionError::Device)?;
        Ok(session)
    }

    /// What the person wants with the middle or right button, once.
    #[must_use]
    pub fn take_asked(&self) -> Option<Asked> {
        self.shared.news().asked.take()
    }

    /// What the person has selected with the mouse, once.
    #[must_use]
    pub fn take_chosen(&self) -> Option<String> {
        self.shared.news().chosen.take()
    }

    /// Asks for something. Requests are carried out in order.
    pub fn send(&self, command: Command) {
        if matches!(
            command,
            Command::Input(_)
                | Command::Paste(_)
                | Command::PasteUnseen(_)
                | Command::PasteAnyway(_)
        ) {
            self.given_text.store(true, Ordering::Relaxed);
        }
        self.shared.inbox.request(Request::Command(command));
    }

    /// Whether it was ever sent a text, other than by single keys.
    #[must_use]
    pub fn was_given_text(&self) -> bool {
        self.given_text.load(Ordering::Relaxed)
    }

    /// Rings when there is news of any kind, until [`Session::hush`].
    #[must_use]
    pub fn wake(&self) -> &Bell {
        &self.shared.bell
    }

    /// Lets [`Session::wake`] rest until the next news. Look at the news after
    /// this, not before. A screen that waits then wakes nobody again.
    pub fn hush(&self) {
        let mut news = self.shared.news();
        if news.awake {
            // It has rung, so this never waits.
            news.awake = !self.shared.bell.hush();
        }
    }

    /// The newest screen, if it was not taken yet. Also asks for the next one.
    #[must_use]
    pub fn take_screen(&self) -> Option<Screen> {
        let screen = self.shared.news().screen.take()?;
        self.shared.inbox.request(Request::ScreenTaken);
        Some(screen)
    }

    /// Ends the session and waits until its output is kept, but not forever.
    /// Returns whether it is.
    pub fn finish(&self, longest: Duration) -> bool {
        self.stop(Command::Close, longest)
    }

    /// The same, but the program goes on, if it can. See [`Session::lasts`].
    pub fn leave(&self, longest: Duration) -> bool {
        self.stop(Command::Leave, longest)
    }

    /// Whether the program goes on when the window leaves it.
    #[must_use]
    pub fn lasts(&self) -> bool {
        self.lasts
    }

    /// Whether everything that happened before is on the screen. Before that,
    /// what the session says of itself is from another time.
    #[must_use]
    pub fn is_back(&self) -> bool {
        self.shared.news().back
    }

    fn stop(&self, how: Command, longest: Duration) -> bool {
        self.send(how);
        let (gone, told) = &self.shared.gone;
        let gone = gone.lock().unwrap_or_else(PoisonError::into_inner);
        *told
            .wait_timeout_while(gone, longest, |gone| !*gone)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }

    /// What the screen shows at this moment. `None` when the session is too
    /// busy to say so in time, or the program is just drawing it.
    #[must_use]
    pub fn look(&self, longest: Duration) -> Option<Shown> {
        self.ask(longest, false)
    }

    /// The same, but goes back to the end first, where the program writes.
    #[must_use]
    pub fn look_at_the_end(&self, longest: Duration) -> Option<Shown> {
        self.ask(longest, true)
    }

    fn ask(&self, longest: Duration, at_the_end: bool) -> Option<Shown> {
        let (answer, wait) = sync_channel(1);
        let request = Request::Look(answer, at_the_end);
        self.shared.inbox.request(request);
        wait.recv_timeout(longest).ok()
    }

    /// Something new for the clipboard.
    #[must_use]
    pub fn take_copied(&self) -> Option<Copied> {
        self.shared.news().copied.take()
    }

    /// The last message of a program for the person, once.
    #[must_use]
    pub fn take_message(&self) -> Option<Message> {
        self.shared.news().message.take()
    }

    /// What the last [`Command::Glance`] found.
    #[must_use]
    pub fn glance(&self) -> Glance {
        self.shared.news().glance.clone()
    }

    /// What came of [`Command::FindHints`], once: from the top, each link once
    /// where it stands.
    #[must_use]
    pub fn take_hints(&self) -> Option<Vec<Hint>> {
        self.shared.news().hints.take()
    }

    /// What came of [`Command::TakeFailure`], once: the end of what was printed.
    /// Empty when the last command has not failed.
    #[must_use]
    pub fn take_failure(&self) -> Option<String> {
        self.shared.news().failure.take()
    }

    /// What came of [`Command::TakeOutline`], once.
    #[must_use]
    pub fn take_outline(&self) -> Option<Vec<Section>> {
        self.shared.news().outline.take()
    }

    /// A paste to ask about.
    #[must_use]
    pub fn take_question(&self) -> Option<Question> {
        self.shared.news().question.take()
    }

    /// The commands that ended since the last call.
    #[must_use]
    pub fn take_runs(&self) -> Vec<Run> {
        std::mem::take(&mut self.shared.news().runs)
    }

    /// The link that was asked for.
    #[must_use]
    pub fn take_link(&self) -> Option<Found> {
        self.shared.news().link.take()
    }

    /// What came of [`Command::Find`]. `None` when nothing is looked for.
    #[must_use]
    pub fn matches(&self) -> Option<Matches> {
        self.shared.news().matches
    }

    /// The turn of the last [`Command::Count`], and what came of it.
    #[must_use]
    pub fn counted(&self) -> Option<(u32, u32)> {
        self.shared.news().counted
    }

    /// What the shell is doing.
    #[must_use]
    pub fn shell(&self) -> Shell {
        self.shared.news().shell.clone()
    }

    /// What the program last said about its work, whether a screen shows it or not.
    #[must_use]
    pub fn status(&self) -> Option<Report> {
        self.shared.news().status.clone()
    }

    /// When the program last said that it begins to work. Nothing when that was
    /// before this window came.
    #[must_use]
    pub fn worked(&self) -> Option<SystemTime> {
        self.shared.news().worked
    }

    /// What the program calls itself, on one line. Never trust or run it.
    #[must_use]
    pub fn title(&self) -> String {
        self.shared.news().title.clone()
    }

    /// Tells the shell that the file with its account of Claude Code has
    /// changed. It takes effect at once, or when the running command ends.
    pub fn account_changed(&self) {
        if self.ending().is_none() {
            Device::nudge(self.leader);
        }
    }

    /// The program that has the keyboard now. Claude Code is also found when a
    /// script in front has started it.
    #[must_use]
    pub fn foreground(&self) -> Option<Program> {
        // Where the system doesn't know who has the keyboard, the shell does.
        let waits = cfg!(windows) && self.shared.news().shell.at_prompt;
        let shell = || waits.then_some(self.leader);
        self.program(shell().or_else(|| process_in_front(&self.front))?)
    }

    /// How long the command has been running that runs now.
    #[must_use]
    pub fn runs_for(&self) -> Duration {
        let since = self.shared.news().running_since;
        since.map_or(Duration::ZERO, |since| since.elapsed())
    }

    /// The program reads a line that it doesn't show, as for a password.
    #[must_use]
    pub fn hides_typing(&self) -> bool {
        hides_typing(&self.front)
    }

    /// Everything that closing the session would stop, but for the program it
    /// was started with. One for each group that works together.
    #[must_use]
    pub fn programs(&self) -> Vec<Program> {
        processes::in_terminal_of(self.leader)
            .into_iter()
            .filter_map(|process| self.program(process))
            .collect()
    }

    /// Whether a process runs in here.
    #[must_use]
    pub fn holds(&self, process: u32) -> bool {
        self.leader > 1 && (process == self.leader || processes::is_below(process, self.leader))
    }

    fn program(&self, process: u32) -> Option<Program> {
        let name = processes::name(process)?;
        let found = Assistant::of_process(process).map(|assistant| (assistant, process));
        let found = found.or_else(|| {
            // What the shell started is not the shell.
            (process != self.leader).then(|| assistant_below(process, 2))?
        });
        Some(match found {
            Some((assistant, process)) => Program {
                name: assistant.command().to_owned(),
                assistant: Some(assistant),
                process,
            },
            None => Program {
                name,
                assistant: None,
                process,
            },
        })
    }

    /// How the session ended, once it has.
    #[must_use]
    pub fn ending(&self) -> Option<Ending> {
        self.shared.news().ending.clone()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.send(Command::Close);
    }
}

/// Ends the program together with the session's thread. If the thread broke, the
/// session says so in words, and the others go on.
struct FaultGuard<'a> {
    shared: &'a Shared,
    device: &'a Device,
}

impl Drop for FaultGuard<'_> {
    fn drop(&mut self) {
        self.shared.inbox.close();
        if self.device.lasts() {
            // Another window may do better.
            self.device.leave();
        } else {
            self.device.hang_up();
        }
        if std::thread::panicking() {
            self.shared.end(Ending::Failed(
                "this session stopped because of a fault".to_owned(),
            ));
        }
        let (gone, told) = &self.shared.gone;
        *gone.lock().unwrap_or_else(PoisonError::into_inner) = true;
        told.notify_all();
    }
}

/// The screens on their way to the window.
struct Frames {
    reader: ScreenReader,
    last: Screen,
    /// `last` was not given to the window yet.
    fresh: bool,
    /// The window has taken the screen before and wants another.
    wanted: bool,
    /// Something may have changed since `last`.
    changed: bool,
    /// The program puts mixed text in order itself.
    as_received: bool,
    records: Records,
    listings: Listings,
    commands: Commands,
    /// The command stays above its output when it leaves at the top.
    on_top: bool,
    /// Whether the program turns text around. `None` when none here ever did.
    turns: Option<bool>,
    /// `last` as the program sent it, if some here do.
    sent: Screen,
    /// For each row that was put right, where its cells were.
    turned: Vec<Option<Turned>>,
    memory: Memory,
    /// Each screen says what is being typed.
    follows: bool,
    /// Where the last prompt began.
    prompt: Option<TrackedGridRef>,
    /// What the person looks for.
    search: Option<Search>,
}

impl Frames {
    fn capture(&mut self, terminal: &Terminal) -> Result<(), ghostty_vt::Error> {
        if self.changed {
            let mut screen = match self.turns {
                None => self.reader.read(terminal, &self.last)?,
                Some(believed) => {
                    let sent = self.reader.read(terminal, &self.sent)?;
                    let first = if believed {
                        let above = terminal.scrollbar()?.offset;
                        let first = self.first_of_program(terminal)?.saturating_sub(above);
                        usize::try_from(first).ok()
                    } else {
                        None
                    };
                    self.put_right(sent, first)
                }
            };
            screen.as_received = self.as_received;
            // The engine cuts long titles, maybe inside a letter, and then can't
            // read them. The one before is better than none.
            screen.title = match terminal.title() {
                Ok(title) => told_title(title),
                Err(_) => self.last.title.clone(),
            };
            screen.status = self.records.root();
            screen.listing = self.listings.rows(terminal).unwrap_or_default();
            screen.failed = self.commands.failed(terminal).unwrap_or_default();
            if self.on_top {
                let prompt = self.prompt.as_ref();
                screen.on_top = self.commands.on_top(terminal, prompt).unwrap_or_default();
            }
            if self.follows
                && let Some(prompt) = &self.prompt
                && let Some(row) = row_of(prompt)?
            {
                let first = row.saturating_sub(screen.bar.above);
                screen.typed = screen.typed_from(first as usize);
            }
            if let Some(search) = &self.search {
                screen.found = search.visible(terminal, &screen)?;
            }
            self.changed = false;
            if screen != self.last {
                self.last = screen;
                self.fresh = true;
            }
        }
        Ok(())
    }

    /// The screen with its text in the order it is read.
    fn put_right(&mut self, sent: Screen, believed: Option<usize>) -> Screen {
        let cursor = sent.cursor;
        let cursor = cursor.map(|at| (usize::from(at.row), usize::from(at.cell)));
        self.turned = turned::back(&sent.lines, cursor, believed, &mut self.memory);
        let mut screen = sent.clone();
        self.sent = sent;
        for (row, turned) in self.turned.iter().enumerate() {
            let Some(turned) = turned else {
                continue;
            };
            if let Some(line) = screen.lines.get_mut(row) {
                *line = Arc::clone(&turned.line);
            }
            if let Some(cells) = screen.selected.get_mut(row) {
                *cells = cells.take().and_then(|cells| turned.now(&cells));
            }
        }
        screen
    }

    /// The first row of all the output that is of the program that runs now: every
    /// one where it fills the screen, and otherwise those below the prompt it was
    /// started at.
    fn first_of_program(&self, terminal: &Terminal) -> Result<u64, ghostty_vt::Error> {
        if is_full_screen(terminal)? {
            return Ok(0);
        }
        let prompt = self.prompt.as_ref().map(row_of).transpose()?.flatten();
        Ok(prompt.map_or(0, |row| u64::from(row) + 1))
    }

    /// The cell of the program that is drawn where the window says.
    fn sent_at(&self, at: At) -> At {
        let turned = self
            .turned
            .get(usize::from(at.row))
            .and_then(Option::as_ref);
        let cell = turned.and_then(|turned| turned.from.get(usize::from(at.cell)));
        At {
            cell: cell.copied().unwrap_or(at.cell),
            ..at
        }
    }

    /// The same for a click. In the box where somebody types, the program counts
    /// the letters as they are read, for the cursor too.
    fn clicked_at(&self, at: At) -> At {
        let is_line = |row: u16| {
            let line = self.last.lines.get(usize::from(row));
            line.is_none_or(|line| line.text.trim_start().starts_with(['─', '╭', '╰']))
        };
        let typed = self.last.cursor.is_some_and(|cursor| {
            let (first, last) = (cursor.row.min(at.row), cursor.row.max(at.row));
            !(first..=last).any(is_line)
        });
        if typed { at } else { self.sent_at(at) }
    }

    /// Whether all that is on the screen was turned around. `None` when nothing here
    /// ever was.
    fn turns_all(&self, terminal: &Terminal) -> Result<Option<bool>, ghostty_vt::Error> {
        let full = is_full_screen(terminal)?;
        Ok(self.turns.map(|believed| believed && full))
    }

    /// A text of this session as it is read. Its words tell, where not all of it is
    /// of one program.
    fn in_order(&self, text: String, terminal: &Terminal) -> Result<String, ghostty_vt::Error> {
        Ok(match self.turns_all(terminal)? {
            Some(believed) => turned::text_back(&text, believed),
            None => text,
        })
    }

    /// The same for what is selected.
    fn selected(&self, terminal: &Terminal) -> Result<Option<String>, ghostty_vt::Error> {
        let Some(text) = selected_text(terminal)? else {
            return Ok(None);
        };
        let of_program = self.turns == Some(true) && {
            let selection = terminal.selection()?;
            let ends = selection.map(|selection| [selection.start(), selection.end()]);
            let row = |end: &GridRef<'_>| {
                let place = terminal.point_from_grid_ref(end, PointSpace::Screen)?;
                Ok::<_, ghostty_vt::Error>(place.map(|place| u64::from(place.y)))
            };
            let first = self.first_of_program(terminal)?;
            let mut rows = ends.iter().flatten();
            rows.try_fold(true, |all, end| {
                Ok::<_, ghostty_vt::Error>(all && row(end)?.is_some_and(|row| row >= first))
            })?
        };
        if of_program {
            return Ok(Some(turned::text_back(&text, true)));
        }
        self.in_order(text, terminal).map(Some)
    }

    /// The next screen for the window. While the program holds its frame
    /// back, that is the last one it finished.
    fn next(
        &mut self,
        terminal: &Terminal,
        held: bool,
    ) -> Result<Option<Screen>, ghostty_vt::Error> {
        if !self.wanted {
            return Ok(None);
        }
        if !held {
            self.capture(terminal)?;
        }
        if !self.fresh {
            return Ok(None);
        }
        self.fresh = false;
        self.wanted = false;
        Ok(Some(self.last.clone()))
    }
}

struct Engine<'a> {
    /// Before the engine, whose text it points into.
    mouse: Mouse,
    terminal: Terminal,
    device: &'a Device,
    shared: &'a Arc<Shared>,
    frames: Rc<RefCell<Frames>>,
    scanner: Scanner,
    /// Until when the program may keep its unfinished frame back.
    held_until: Option<Instant>,
    /// The program's code, and until when to wait for its last output.
    ended: Option<(i32, Instant)>,
    /// No program holds the terminal any more.
    silent: bool,
    /// Where the output of this session begins, below what was kept of earlier
    /// ones.
    begins: Option<TrackedGridRef>,
    /// Since when the shell runs a command.
    running_since: Option<Instant>,
    /// When that was by the clock, and where.
    began: Option<(SystemTime, Option<PathBuf>)>,
    /// Where the cursor was then.
    began_at: Option<(u32, u16)>,
    /// The addresses of servers that stood there before the command that runs.
    served_before: Vec<String>,
    keeper: Keeper,
    /// See [`Command::TidyCopies`].
    tidies: bool,
    /// Whether the colours are those of the night. Unknown until they are set.
    night: Option<bool>,
    size: (u16, u16, (u32, u32)),
    lines: u32,
    /// What is read now happened before this window came.
    past: Option<Past>,
}

/// Something that happened before.
#[derive(Clone, Copy)]
struct Past {
    /// When.
    at: SystemTime,
    /// An earlier window has told of it.
    known: bool,
    /// Only the shell's signals come, without their places on the screen.
    marks: bool,
}

impl<'a> Engine<'a> {
    fn new(
        options: &SessionOptions,
        device: &'a Device,
        shared: &'a Arc<Shared>,
    ) -> Result<Self, ghostty_vt::Error> {
        let mut terminal = Terminal::new(TerminalOptions {
            cols: options.cols,
            rows: options.rows,
            max_scrollback: room_for(options.lines),
        })?;
        introduce(&mut terminal);
        let reader = ScreenReader::new(&mut terminal)?;
        let mut keeper = Keeper::new(options.keep.clone());
        if !device.lasts() {
            keeper.show_older(&mut terminal, &options.before);
        }
        let begins = cursor(&terminal).and_then(|(row, _)| track(&terminal, row));
        let frames = Rc::new(RefCell::new(Frames {
            reader,
            last: Screen::default(),
            fresh: false,
            wanted: true,
            changed: true,
            as_received: false,
            records: Records::default(),
            listings: Listings::default(),
            commands: Commands::default(),
            on_top: false,
            turns: None,
            sent: Screen::default(),
            turned: Vec::new(),
            memory: Memory::default(),
            follows: false,
            prompt: None,
            search: None,
        }));
        keep_finished_frames(&mut terminal, &frames);
        Ok(Self {
            mouse: Mouse::new()?,
            terminal,
            device,
            shared,
            frames,
            scanner: Scanner::new(&device.secret),
            held_until: None,
            ended: None,
            silent: false,
            begins: begins.ok(),
            running_since: None,
            began: None,
            began_at: None,
            served_before: Vec::new(),
            keeper,
            tidies: false,
            night: None,
            size: (options.cols, options.rows, (0, 0)),
            lines: options.lines,
            past: None,
        })
    }

    /// Goes through everything that happened before, as if it were now, but
    /// without a word to the program or the person. Then the rest is live.
    fn catch_up(&mut self, mut keeper: BufReader<Stream>) -> Result<(), ghostty_vt::Error> {
        let mut past = Past {
            at: SystemTime::now(),
            known: true,
            marks: false,
        };
        self.past = Some(past);
        // Should it end too early, the session says so as soon as it listens.
        while let Ok(Some(frame)) = Frame::read(&mut keeper) {
            match frame {
                Frame::Above(text) => {
                    self.keeper.show_older(&mut self.terminal, &text);
                    let begins = cursor(&self.terminal);
                    self.begins = begins.and_then(|(row, _)| track(&self.terminal, row)).ok();
                }
                Frame::Size(cols, rows, cell_px) => {
                    self.size = (cols, rows, cell_px);
                    self.terminal.resize(cols, rows, cell_px.0, cell_px.1)?;
                }
                Frame::Snapshot(bytes) => self.restore(&bytes)?,
                Frame::Time(at) => past.at = at,
                Frame::Marks(bytes) => {
                    let marks = Past {
                        marks: true,
                        ..past
                    };
                    self.past = Some(marks);
                    for (_, signal) in self.scanner.feed(&bytes) {
                        self.heed(&signal);
                    }
                }
                Frame::Output(bytes) => self.feed(&bytes),
                Frame::Seen => {
                    past.known = false;
                    let mut news = self.shared.news();
                    news.shell.known = news.shell.ended;
                }
                Frame::Live => break,
                _ => {}
            }
            self.past = Some(past);
        }
        self.past = None;
        self.changed();
        if self.held_until.is_none() && self.terminal.mode(Mode::SYNC_OUTPUT)? {
            self.held_until = Some(Instant::now() + LONGEST_HOLD);
        }
        let listener = Arc::clone(self.shared);
        let started = run("term-read", move || link::listen(keeper, &*listener));
        if started.is_err() {
            self.shared.lost();
        }
        self.is_back();
        Ok(())
    }

    /// Goes on with an engine that wrote itself down.
    fn restore(&mut self, snapshot: &[u8]) -> Result<(), ghostty_vt::Error> {
        let mut terminal = snapshot::Decoder::from_slice(snapshot).decode()?;
        terminal.set_scrollback_max_bytes(Some(room_for(self.lines)))?;
        introduce(&mut terminal);
        self.frames.borrow_mut().reader = ScreenReader::new(&mut terminal)?;
        keep_finished_frames(&mut terminal, &self.frames);
        let folder = terminal.pwd().ok().and_then(|address| {
            let address = address.to_owned();
            folder_in(&address, &host_name())
        });
        self.shared.news().shell.folder = folder;
        self.terminal = terminal;
        self.begins = None;
        self.keeper.begin_above();
        Ok(())
    }

    /// From now on, what the session says of itself is true.
    fn is_back(&self) {
        self.tell_state();
        self.shared.tell(|news| news.back = true);
    }

    fn run(&mut self) -> Result<(), ghostty_vt::Error> {
        loop {
            self.show()?;
            self.tell_state();
            let end = self.ended.map(|(_, end)| end);
            let look = self
                .frames
                .borrow()
                .search
                .as_ref()
                .and_then(|search| search.due);
            let moments = [self.held_until, end, self.keeper.due, look];
            let until = moments.into_iter().flatten().min();
            match self.shared.inbox.next(until) {
                Next::Request(Request::Command(Command::Close)) => {
                    self.keep_output();
                    self.device.hang_up();
                    return Ok(());
                }
                Next::Request(Request::Command(Command::Leave)) => {
                    self.keep_output();
                    // Without a window, nobody looks at it. The program is told
                    // before the line is cut.
                    return self.obey(Command::Focus(false));
                }
                Next::Request(Request::KeeperLost) => {
                    if self.ended.is_none() {
                        let why = "the program that keeps this session is gone";
                        self.shared.end(Ending::Failed(why.to_owned()));
                    }
                }
                Next::Request(Request::Command(command)) => {
                    // A click or a key that the engine can't place is lost, not
                    // the program with it.
                    if self.obey(command).is_err() {
                        self.changed();
                    }
                }
                Next::Request(Request::Look(answer, at_the_end)) => {
                    if at_the_end && !self.terminal.is_viewport_active()? {
                        self.back_to_the_end()?;
                    }
                    // What stood there before the frame that is being drawn
                    // may be wrong already, so then there is no answer.
                    if self.held_until.is_none() {
                        let mut frames = self.frames.borrow_mut();
                        frames.capture(&self.terminal)?;
                        // Whoever asked may have stopped waiting.
                        let grey = self.terminal.color_palette()?.0.get(GREY).copied();
                        let grey = grey.map(|RgbColor { r, g, b }| [r, g, b]);
                        let _late = answer.try_send(Shown::new(&frames.last, grey)).is_err();
                    }
                }
                Next::Request(Request::ScreenTaken) => self.frames.borrow_mut().wanted = true,
                Next::Request(Request::ProgramEnded(code)) => {
                    self.frames.borrow_mut().records.work_is_over();
                    self.changed();
                    let wait = if self.silent {
                        Duration::ZERO
                    } else {
                        LAST_WORDS
                    };
                    self.ended = Some((code, Instant::now() + wait));
                }
                Next::Request(Request::ProgramSilent) => {
                    self.silent = true;
                    if let Some((_, until)) = &mut self.ended {
                        *until = Instant::now();
                    }
                }
                Next::Output(bytes) => self.feed(&bytes),
                Next::Late => self.late()?,
            }
        }
    }

    fn obey(&mut self, command: Command) -> Result<(), ghostty_vt::Error> {
        match command {
            Command::Input(bytes) => {
                self.back_to_the_end()?;
                self.device.type_in(bytes);
            }
            Command::Key(press) => {
                let bytes = encode(&press, &self.terminal)?;
                if !bytes.is_empty() {
                    if !press.release && !press.is_modifier() {
                        self.back_to_the_end()?;
                    }
                    self.device.type_in(bytes);
                }
            }
            Command::Mouse(mut event) => {
                event.at = self.frames.borrow().clicked_at(event.at);
                let was_ours = self.mouse.is_ours();
                let bytes = self.mouse.handle(&event, &mut self.terminal, self.size.2)?;
                self.after_the_mouse(bytes);
                let is_ours = self.mouse.is_ours();
                match (event.kind, event.button) {
                    (MouseKind::Release, Some(MouseButton::Left)) if was_ours => {
                        let text = self.selected()?;
                        if let Some(text) = text.filter(|text| !text.is_empty()) {
                            self.shared.tell(|news| news.chosen = Some(text));
                        } else if event.clicks == 1
                            && !(event.shift || event.ctrl || event.alt)
                            && self.shared.news().shell.at_prompt
                        {
                            let keys = keys_to(&self.terminal, event.at, event.after)?;
                            self.after_the_mouse(keys);
                        }
                    }
                    (MouseKind::Press, Some(MouseButton::Middle)) if is_ours => {
                        self.shared.tell(|news| news.asked = Some(Asked::Paste));
                    }
                    (MouseKind::Press, Some(MouseButton::Right)) if is_ours => {
                        let link = self.link_at(event.at)?;
                        let selected = self.terminal.selection()?.is_some();
                        let menu = Asked::Menu { link, selected };
                        self.shared.tell(|news| news.asked = Some(menu));
                    }
                    _ => {}
                }
            }
            Command::Wheel(lines, mut event) => {
                event.at = self.frames.borrow().clicked_at(event.at);
                let bytes = self
                    .mouse
                    .wheel(lines, &event, &mut self.terminal, self.size.2)?;
                self.after_the_mouse(bytes);
            }
            Command::Copy(press) => match self.selected()? {
                Some(text) if !text.is_empty() => self.shared.copied(text, Origin::Selection),
                // Only programs that tell all keys apart know this one. Others
                // would take it for Ctrl+C, or for a few loose letters.
                _ if self.terminal.kitty_keyboard_flags()?.is_empty() => {}
                _ => self.device.type_in(encode(&press, &self.terminal)?),
            },
            Command::CopyOrKey(press) => match self.selected()? {
                Some(text) if !text.is_empty() => {
                    self.shared.copied(text, Origin::Selection);
                    self.terminal.set_selection(None)?;
                    self.changed();
                }
                _ => return self.obey(Command::Key(press)),
            },
            Command::CopyOutput => {
                let marked = self.shared.news().shell.marked;
                let text = take_last_output(&mut self.terminal, self.begins.as_ref(), marked)?;
                self.shared.copied(
                    self.frames.borrow().in_order(text, &self.terminal)?,
                    Origin::LastOutput,
                );
                self.changed();
            }
            Command::TakeFailure => {
                let printed = match self.frames.borrow().commands.last_failure() {
                    Some(prompt) => last_output(&self.terminal, Some(prompt), true)?,
                    None => None,
                };
                let text = printed.map(|(_, text)| last_of(text)).unwrap_or_default();
                let text = self.frames.borrow().in_order(text, &self.terminal)?;
                self.shared.tell(|news| news.failure = Some(text));
            }
            Command::TakeOutline => {
                let outline = {
                    let frames = self.frames.borrow();
                    outline(
                        &self.terminal,
                        &frames.commands,
                        frames.turns_all(&self.terminal)?,
                    )?
                };
                self.shared.tell(|news| news.outline = Some(outline));
            }
            Command::TakeEverything => {
                let text = everything(&self.terminal)?;
                self.shared.copied(
                    self.frames.borrow().in_order(text, &self.terminal)?,
                    Origin::Everything,
                );
            }
            Command::ScrollTo(row) => self.scroll_to(row)?,
            Command::GoToCommand(places) => {
                go_to_command(&mut self.terminal, places)?;
                self.changed();
            }
            Command::Focus(focused) => {
                if self.terminal.mode(Mode::FOCUS_EVENT)? {
                    let report: &[u8] = if focused { b"\x1b[I" } else { b"\x1b[O" };
                    self.device.type_in(report.to_vec());
                }
            }
            Command::Resize {
                cols,
                rows,
                cell_px,
            } => {
                let size = (cols.max(1), rows.max(1), cell_px);
                if size != self.size {
                    self.size = size;
                    self.terminal.resize(size.0, size.1, cell_px.0, cell_px.1)?;
                    self.device.resize(size.0, size.1, cell_px);
                    self.changed();
                    self.events();
                }
            }
            Command::Paste(text) => self.paste(text, false)?,
            Command::PasteUnseen(text) => self.paste(text, true)?,
            Command::PasteAnyway(text) => {
                self.back_to_the_end()?;
                let bracketed = self.terminal.mode(Mode::BRACKETED_PASTE)?;
                self.device.type_in(paste(&text, bracketed));
            }
            Command::FindLink { at, open } => {
                let link = self.link_at(at)?;
                self.shared.tell(|news| {
                    // The pointer moves on right after a click, which must not lose it.
                    if open || !news.link.as_ref().is_some_and(|found| found.open) {
                        news.link = Some(Found { link, open });
                    }
                });
            }
            Command::Glance => {
                let glance = self.glance()?;
                if self.shared.news().glance != glance {
                    self.shared.tell(|news| news.glance = glance);
                }
            }
            Command::FindHints => {
                let hints = self.hints()?;
                self.shared.tell(|news| news.hints = Some(hints));
            }
            Command::Colours(colours) => self.use_colours(&colours)?,
            Command::KeepOnTop(keep) => {
                let mut frames = self.frames.borrow_mut();
                frames.on_top = keep;
                frames.changed = true;
            }
            Command::FollowTyping(follow) => {
                let mut frames = self.frames.borrow_mut();
                frames.follows = follow;
                frames.changed = true;
            }
            Command::TidyCopies(tidies) => self.tidies = tidies,
            Command::TurnsText(turns) => {
                let mut frames = self.frames.borrow_mut();
                // Until then, nothing has to be looked at.
                if turns || frames.turns.is_some() {
                    frames.turns = Some(turns);
                    // It writes down what every program printed.
                    self.keeper.turns = Some(false);
                    frames.changed = true;
                }
            }
            Command::KeepLines(lines) => {
                self.lines = lines;
                self.terminal
                    .set_scrollback_max_bytes(Some(room_for(lines)))?;
                self.changed();
            }
            Command::Keep(keep) => {
                self.keeper.change(&self.terminal, keep);
                self.device.kept(self.keeper.file());
            }
            Command::Find {
                text,
                pattern,
                step,
            } => {
                let mut frames = self.frames.borrow_mut();
                let turns = frames.turns_all(&self.terminal)?;
                let search = frames.search.get_or_insert_with(Search::new);
                search.turns = turns;
                search.find(&mut self.terminal, &text, pattern, step)?;
                let matches = search.matches();
                frames.changed = true;
                self.shared.tell(|news| news.matches = Some(matches));
            }
            Command::Count {
                text,
                pattern,
                turn,
            } => {
                let count = {
                    let turns = self.frames.borrow().turns_all(&self.terminal)?;
                    count(&self.terminal, &text, pattern, turns)?
                };
                self.shared.tell(|news| news.counted = Some((turn, count)));
            }
            Command::EndFind => {
                let mut frames = self.frames.borrow_mut();
                frames.search = None;
                frames.changed = true;
                self.shared.tell(|news| news.matches = None);
            }
            Command::Close | Command::Leave => {}
        }
        Ok(())
    }

    fn use_colours(&mut self, colours: &Colours) -> Result<(), ghostty_vt::Error> {
        let colour = |[r, g, b]: [u8; 3]| RgbColor { r, g, b };
        let mut palette = self.terminal.default_color_palette()?;
        for (known, new) in palette.0.iter_mut().zip(colours.sixteen) {
            *known = colour(new);
        }
        self.terminal
            .set_default_color_palette(Some(palette))?
            .set_default_fg_color(Some(colour(colours.text)))?
            .set_default_bg_color(Some(colour(colours.ground)))?
            .set_default_cursor_color(Some(colour(colours.cursor)))?;
        let scheme = if colours.night {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        self.terminal.set_color_scheme(Some(scheme));
        let turned = self.night.replace(colours.night) == Some(!colours.night);
        if turned && self.terminal.mode(Mode::COLOR_SCHEME_REPORT)? {
            let mut report = [0; 16];
            let length = scheme.encode_report(&mut report)?;
            self.device.type_in(report[..length].to_vec());
        }
        self.changed();
        Ok(())
    }

    /// Pastes a text, or shows it to the person first.
    fn paste(&mut self, text: String, unseen: bool) -> Result<(), ghostty_vt::Error> {
        let bracketed = self.terminal.mode(Mode::BRACKETED_PASTE)?;
        match check(&text, bracketed, self.at_prompt(), unseen) {
            PasteCheck::Send(bytes) => {
                self.back_to_the_end()?;
                self.device.type_in(bytes);
            }
            PasteCheck::Ask { reason, shown } => self.shared.tell(|news| {
                news.question = Some(Question {
                    reason,
                    shown,
                    text,
                });
            }),
        }
        Ok(())
    }

    /// Whether a shell would run what is typed now.
    fn at_prompt(&self) -> bool {
        // Shells without our marks are known by name. Behind `ssh` waits one, too.
        let shells = [
            "bash",
            "cmd",
            "dash",
            "fish",
            "ksh",
            "powershell",
            "pwsh",
            "sh",
            "ssh",
            "wsl",
            "zsh",
        ];
        self.shared.news().shell.at_prompt
            || name_in_front(&self.device.front()).is_some_and(|name| shells.contains(&&*name))
    }

    /// The folder of the program in front.
    fn folder(&self) -> Option<PathBuf> {
        let of_program = || folder_in_front(&self.device.front());
        if cfg!(unix) {
            return of_program();
        }
        // PowerShell goes to another folder without telling the system.
        let news = self.shared.news();
        let (told, waits) = (news.shell.folder.clone(), news.shell.at_prompt);
        drop(news);
        if waits && told.is_some() {
            return told;
        }
        of_program().or(told)
    }

    fn glance(&self) -> Result<Glance, ghostty_vt::Error> {
        let folder = self.folder();
        // The prompt itself says nothing.
        let frames = self.frames.borrow();
        let prompt = frames.prompt.as_ref().filter(|_| self.at_prompt());
        let end = prompt.map(row_of).transpose()?.flatten();
        let last = last_lines(&self.terminal, 0, end)?;
        let address = self.serves()?.unwrap_or_default();
        let tail = said_last(&frames.in_order(last, &self.terminal)?);
        Ok(Glance {
            branch: folder.as_deref().and_then(branch_of).unwrap_or_default(),
            line: tail.last().cloned().unwrap_or_default(),
            tail,
            address,
        })
    }

    /// Where the running command says that it serves pages, by the last lines.
    fn serves(&self) -> Result<Option<String>, ghostty_vt::Error> {
        let Some((row, _)) = self.began_at else {
            return Ok(None);
        };
        let last = last_lines(&self.terminal, 0, None)?;
        if served_in(&last).next().is_none() {
            return Ok(None);
        }
        let own = last_lines(&self.terminal, row, None)?;
        // A program that clears the screen begins above its command, where only
        // another address is surely its own.
        let mut new = served_in(&last).filter(|any| !self.served_before.contains(any));
        Ok(served_in(&own).next().or_else(|| new.next()))
    }

    fn hints(&self) -> Result<Vec<Hint>, ghostty_vt::Error> {
        let mut places = Vec::new();
        let screen = self.frames.borrow().last.clone();
        for (row, line) in (0..).zip(&screen.lines) {
            for cell in 0..u16::try_from(line.cells.len()).unwrap_or(u16::MAX) {
                let at = At { row, cell };
                if whole_line(&screen, at).is_some_and(|(text, byte)| begins_at(&text, byte)) {
                    places.push(at);
                }
            }
        }
        let mut hints: Vec<Hint> = Vec::new();
        for at in places {
            let Some(link) = self.link_at(at)? else {
                continue;
            };
            // The words of one link that the program named.
            let same = |last: &Hint| last.at.row == at.row && last.link == link;
            if hints.last().is_some_and(same) {
                continue;
            }
            hints.push(Hint { at, link });
        }
        Ok(hints)
    }

    fn link_at(&self, at: At) -> Result<Option<Link>, ghostty_vt::Error> {
        let frames = self.frames.borrow();
        let Some((text, byte)) = whole_line(&frames.last, at) else {
            return Ok(None);
        };
        let mut address = vec![0; 8 * 1024];
        let sent = frames.sent_at(at);
        let place = self.terminal.grid_ref(point(sent, &self.terminal)?)?;
        // Longer ones are nothing a person could check.
        let length = place.hyperlink_uri(&mut address).unwrap_or_default();
        if length > 0 {
            let address = String::from_utf8_lossy(&address[..length]);
            return Ok(link_behind(&address, &text, byte, &host_name()));
        }
        let folder = self.folder().unwrap_or_default();
        Ok(link_in(&text, byte, &folder).map(|target| Link {
            target,
            text_differs: false,
        }))
    }

    /// Whoever types wants to see what they type.
    fn back_to_the_end(&mut self) -> Result<(), ghostty_vt::Error> {
        self.terminal.scroll_viewport(ScrollViewport::Bottom);
        self.terminal.set_selection(None)?;
        self.changed();
        Ok(())
    }

    fn scroll_to(&mut self, row: u32) -> Result<(), ghostty_vt::Error> {
        let bar = self.terminal.scrollbar()?;
        // At the end it follows what is printed.
        let to = match usize::try_from(row) {
            Ok(place) if u64::from(row) + bar.len < bar.total => ScrollViewport::Row(place),
            _ => ScrollViewport::Bottom,
        };
        self.terminal.scroll_viewport(to);
        self.changed();
        Ok(())
    }

    fn selected(&self) -> Result<Option<String>, ghostty_vt::Error> {
        let frames = self.frames.borrow();
        let text = frames.selected(&self.terminal)?;
        let Some(selection) = self.terminal.selection()?.filter(|_| self.tidies) else {
            return Ok(text);
        };
        // Somebody who takes a rectangle wants what is in it.
        if selection.is_rectangle() {
            return Ok(text);
        }
        let begin = selection.start();
        let begin = self
            .terminal
            .point_from_grid_ref(&begin, PointSpace::Screen)?;
        let first = frames.first_of_program(&self.terminal)?;
        Ok(match begin {
            Some(begin) if u64::from(begin.y) >= first => {
                text.map(|text| tidy(&text, self.size.0.into(), begin.x.into()))
            }
            _ => text,
        })
    }

    fn after_the_mouse(&self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            self.changed();
        } else {
            self.device.type_in(bytes);
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        let mut done = 0;
        // Signals keep their place among the rest, so answers go out in order.
        for (end, signal) in self.scanner.feed(bytes) {
            self.write(&bytes[done..end]);
            self.heed(&signal);
            done = end;
        }
        self.write(&bytes[done..]);
        self.note_typed();
    }

    /// Whether something stands at the prompt.
    fn note_typed(&self) {
        let at_prompt = self.shared.news().shell.at_prompt;
        let frames = self.frames.borrow();
        let prompt = frames.prompt.as_ref().filter(|_| at_prompt);
        let typed = prompt.is_some_and(|prompt| {
            first_typed(&self.terminal, prompt, |letter| !matches!(letter, 0 | 0x20))
                .unwrap_or_default()
                .is_some()
        });
        if self.shared.news().shell.typed != typed {
            self.shared.tell(|news| news.shell.typed = typed);
        }
    }

    fn write(&mut self, bytes: &[u8]) {
        // Before, for a frame that starts in these bytes; after, for the rest.
        self.changed();
        self.terminal.vt_write(bytes);
        self.keeper.printed();
        if let Some(search) = &mut self.frames.borrow_mut().search {
            search.printed();
        }
        self.changed();
        self.events();
    }

    /// When it is, for what is read now.
    fn now(&self) -> (SystemTime, Instant) {
        let (time, now) = (SystemTime::now(), Instant::now());
        let Some(past) = self.past else {
            return (time, now);
        };
        let since = time.duration_since(past.at).unwrap_or_default();
        (past.at, now.checked_sub(since).unwrap_or(now))
    }

    fn heed(&mut self, signal: &Signal) {
        let (time, now) = self.now();
        let on_screen = self.past.is_none_or(|past| !past.marks);
        let mut frames = self.frames.borrow_mut();
        let was_at_it = frames.records.is_at_it();
        frames.records.apply(signal);
        if matches!(signal, Signal::Reset | Signal::CommandStarted(_)) {
            self.shared.news().worked = None;
        } else if !was_at_it && frames.records.works() && self.past.is_none() {
            self.shared.news().worked = Some(time);
        }
        match signal {
            Signal::StatusQuery if self.past.is_some() => {}
            Signal::StatusQuery => self.device.type_in(STATUS_ANSWER.to_vec()),
            Signal::ProgramOrdersText(itself) => frames.as_received = *itself,
            Signal::Reset => {
                frames.as_received = false;
                self.shared.news().shell.progress = None;
            }
            // Old ones are no news.
            Signal::Message(_) if self.past.is_some() => {}
            Signal::Message(message) => {
                let message = message.clone();
                self.shared.tell(|news| news.message = Some(message));
            }
            Signal::Progress(progress) => {
                if self.shared.news().shell.progress != *progress {
                    self.shared.tell(|news| news.shell.progress = *progress);
                }
            }
            Signal::PromptStarted => {
                if on_screen {
                    // Without a place on the screen, only the columns are lost.
                    let _lost = frames.listings.prompt(&self.terminal).is_err();
                    let _lost = frames.commands.prompt(&self.terminal).is_err();
                    frames.prompt = cursor(&self.terminal)
                        .and_then(|(row, _)| track(&self.terminal, row))
                        .ok();
                }
                self.keeper.prompt();
                self.shared.tell(|news| {
                    news.shell.at_prompt = true;
                    news.shell.prompts += 1;
                    news.shell.progress = None;
                    news.shell.marked = true;
                });
            }
            Signal::CommandStarted(command) => {
                let secret = frames.prompt.as_ref().is_some_and(|prompt| {
                    begins_with_a_blank(&self.terminal, prompt).unwrap_or_default()
                });
                let command = if secret { "" } else { command.as_str() };
                if on_screen && is_listing(command) {
                    let _lost = frames.listings.start(&self.terminal).is_err();
                }
                let Frames {
                    commands, prompt, ..
                } = &mut *frames;
                if let Some(prompt) = prompt.as_ref().filter(|_| on_screen) {
                    let _lost = commands
                        .started(&self.terminal, prompt, command, time)
                        .is_err();
                }
                // Now, because a full-screen program would stand before it.
                if self.past.is_none() {
                    self.keeper.save(&self.terminal, None);
                }
                self.running_since = Some(now);
                self.began_at = cursor(&self.terminal).ok();
                let before = last_lines(&self.terminal, 0, None);
                self.served_before = served_in(&before.unwrap_or_default()).collect();
                self.shared.tell(|news| {
                    self.began = Some((time, news.shell.folder.clone()));
                    news.shell.running = Some(command.to_owned());
                    news.shell.at_prompt = false;
                    news.glance.address.clear();
                    news.shell.progress = None;
                    news.running_since = Some(now);
                });
            }
            Signal::CommandEnded(code) => {
                let _lost = frames.listings.end(&self.terminal).is_err();
                let since = self.running_since.take();
                let began = self.began.take();
                let here = cursor(&self.terminal).ok();
                let silent = self.began_at.take().is_some_and(|at| Some(at) == here);
                frames.commands.ended(*code, time);
                let known = self.past.is_some_and(|past| past.known);
                self.shared.tell(|news| {
                    let took = since.map(|since| now.saturating_duration_since(since));
                    let took = took.unwrap_or_default();
                    let line = news.shell.running.take().filter(|line| !line.is_empty());
                    if let (Some(line), Some((at, folder))) = (line, began)
                        && !known
                        && news.runs.len() < MOST_RUNS
                    {
                        news.runs.push(Run {
                            line,
                            folder,
                            at,
                            code: *code,
                            took,
                            silent,
                        });
                    }
                    news.running_since = None;
                    news.glance.address.clear();
                    news.shell.last_code = *code;
                    news.shell.ended += 1;
                    news.shell.took = took;
                });
            }
            Signal::Status(_) | Signal::StatusClear { .. } => {}
        }
        frames.changed = true;
    }

    fn changed(&self) {
        self.frames.borrow_mut().changed = true;
    }

    fn events(&mut self) {
        for event in self.terminal.events() {
            match event {
                // Nobody waits for these any more.
                Event::PtyWrite(_) | Event::ClipboardWrite(_) if self.past.is_some() => {}
                Event::PtyWrite(bytes) => self.device.type_in(bytes),
                Event::RenderHold(held) => {
                    self.held_until = held.then(|| Instant::now() + LONGEST_HOLD);
                }
                Event::PwdChanged(address) => {
                    let folder = folder_in(&address, &host_name());
                    self.shared.tell(|news| news.shell.folder = folder);
                }
                Event::ClipboardWrite(write) => {
                    let text = write
                        .contents
                        .into_iter()
                        .find(|content| content.mime.starts_with("text/plain"))
                        .and_then(|content| String::from_utf8(content.data).ok());
                    if let Some(text) = text
                        && write.location != ClipboardLocation::Primary
                    {
                        let text = if self.tidies { tables(&text) } else { text };
                        self.shared.copied(text, Origin::Program);
                    }
                }
                _ => {}
            }
        }
    }

    /// A moment passed that something was waiting for.
    fn late(&mut self) -> Result<(), ghostty_vt::Error> {
        let now = Instant::now();
        if self.held_until.is_some_and(|until| until <= now) {
            self.held_until = None;
            self.terminal.set_mode(Mode::SYNC_OUTPUT, false)?;
        }
        if self.keeper.due.is_some_and(|due| due <= now) {
            self.keep_output();
        }
        self.look_again(now)?;
        if let Some((code, until)) = self.ended
            && until <= now
        {
            self.ended = None;
            self.held_until = None;
            self.shared.end(Ending::Exited(code));
        }
        Ok(())
    }

    /// Counts the places of a search again, some time after more was printed.
    fn look_again(&self, now: Instant) -> Result<(), ghostty_vt::Error> {
        let mut frames = self.frames.borrow_mut();
        let search = frames.search.as_mut();
        if let Some(search) = search.filter(|search| search.due.is_some_and(|due| due <= now)) {
            search.look(&self.terminal)?;
            let matches = search.matches();
            frames.changed = true;
            self.shared.tell(|news| news.matches = Some(matches));
        }
        Ok(())
    }

    fn keep_output(&mut self) {
        let at_prompt = self.shared.news().shell.at_prompt;
        let frames = self.frames.borrow();
        let prompt = frames.prompt.as_ref().filter(|_| at_prompt);
        self.keeper.save(&self.terminal, prompt);
    }

    /// Tells what a hidden session needs told, too, for which nobody takes screens.
    fn tell_state(&self) {
        let status = self.frames.borrow().records.root();
        // One that is cut inside a letter can't be read.
        let title = self.terminal.title().ok().map(told_title);
        let news = self.shared.news();
        let same = news.status == status && title.as_ref().is_none_or(|title| *title == news.title);
        drop(news);
        if !same {
            self.shared.tell(|news| {
                news.status = status;
                if let Some(title) = title {
                    news.title = title;
                }
            });
        }
    }

    fn show(&mut self) -> Result<(), ghostty_vt::Error> {
        let held = self.held_until.is_some();
        if let Some(screen) = self.frames.borrow_mut().next(&self.terminal, held)? {
            self.shared.show(screen);
        }
        Ok(())
    }
}

/// Lets programs ask what they run in.
/// The title a program gave. Windows gives every terminal one of its own at the
/// start, the file of its program, which tells a person nothing.
fn told_title(title: &str) -> String {
    let title = one_line(title);
    let is_file = title.contains(":\\") && title.to_lowercase().ends_with(".exe");
    if cfg!(windows) && is_file {
        return String::new();
    }
    title
}

fn introduce(terminal: &mut Terminal) {
    let name = format!("seaglass {}", env!("CARGO_PKG_VERSION"));
    terminal.set_xtversion(Some(name));
}

/// When a program starts a frame, what is on the screen is the finished one
/// before it. This keeps it then; a busy program may never pause.
fn keep_finished_frames(terminal: &mut Terminal, frames: &Rc<RefCell<Frames>>) {
    let frames = Rc::clone(frames);
    terminal.set_render_hold(Some(Box::new(move |terminal, held| {
        if held {
            // A failure here shows up again at the next ordinary frame.
            let _failed = frames.borrow_mut().capture(terminal).is_err();
        }
    })));
}

/// Whether the person typed a blank before the command at this prompt.
pub(crate) fn begins_with_a_blank(
    terminal: &Terminal,
    prompt: &TrackedGridRef,
) -> Result<bool, ghostty_vt::Error> {
    let first = first_typed(terminal, prompt, |_| true)?;
    Ok(first.is_some_and(|letter| matches!(letter, 0 | 0x20)))
}

/// The first letter of its kind that the person typed at this prompt.
fn first_typed(
    terminal: &Terminal,
    prompt: &TrackedGridRef,
    wanted: impl Fn(u32) -> bool,
) -> Result<Option<u32>, ghostty_vt::Error> {
    let Some(first) = row_of(prompt)? else {
        return Ok(None);
    };
    let last = cursor(terminal)?.0.min(first + 50);
    for y in first..=last {
        for x in 0..terminal.cols()? {
            let place = terminal.grid_ref(Point::Screen(PointCoordinate { x, y }))?;
            let cell = place.cell()?;
            if cell.semantic_content()? == CellSemanticContent::Input {
                let letter = cell.codepoint()?;
                if wanted(letter) {
                    return Ok(Some(letter));
                }
            }
        }
    }
    Ok(None)
}

/// What a program calls itself, without signs that could disguise it.
fn one_line(title: &str) -> String {
    title
        .chars()
        .filter(|letter| !letter.is_control() && !is_hidden_control(*letter))
        .take(200)
        .collect()
}

pub(crate) fn host_name() -> String {
    #[cfg(unix)]
    return rustix::system::uname()
        .nodename()
        .to_string_lossy()
        .into_owned();
    #[cfg(windows)]
    return std::env::var("COMPUTERNAME").unwrap_or_default();
}

/// The text around a cell, with its wrapped rows joined, and the cell's byte in it.
fn whole_line(screen: &Screen, at: At) -> Option<(String, usize)> {
    let row = usize::from(at.row);
    let wraps = |row: usize| screen.lines.get(row).is_some_and(|line| line.wraps);
    let first = (0..row).rfind(|row| !wraps(*row)).map_or(0, |row| row + 1);
    let last = (row..).find(|row| !wraps(*row))?;
    let mut text = String::new();
    let mut byte = None;
    for (index, line) in screen.lines.iter().enumerate().take(last + 1).skip(first) {
        if index == row {
            line.cells.get(usize::from(at.cell))?;
            byte = Some(text.len() + line.bytes_of(usize::from(at.cell)).start);
        }
        text.push_str(&line.text);
    }
    Some((text, byte?))
}

/// The end of a long text, where a program says what went wrong.
fn last_of(mut text: String) -> String {
    const MOST: usize = 8 * 1024;
    if let Some(more) = text.len().checked_sub(MOST) {
        let from = (more..text.len()).find(|at| text.is_char_boundary(*at));
        text.drain(..from.unwrap_or(more));
    }
    text
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_fault_ends_the_program_too() {
        let folder = tempfile::tempdir().expect("a folder");
        let options = SessionOptions {
            program: ["/bin/sh", "-c", "touch ready; exec sleep 100"]
                .map(OsString::from)
                .into(),
            folder: folder.path().to_owned(),
            cols: 10,
            rows: 2,
            before: String::new(),
            keep: None,
            variables: Vec::new(),
            lines: USUAL_LINES,
        };
        let shared = Shared::new().expect("a pipe");
        let device = Device::start(&options, Arc::clone(&shared)).expect("a program");
        let process = PathBuf::from("/proc").join(device.leader().to_string());
        let begin = Instant::now();
        while !folder.path().join("ready").exists() {
            assert!(begin.elapsed() < Duration::from_secs(5), "never started");
            std::thread::sleep(Duration::from_millis(5));
        }
        let broken = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _guard = FaultGuard {
                        shared: &shared,
                        device: &device,
                    };
                    panic!("a fault for this test");
                })
                .join()
        });
        assert!(broken.is_err());
        assert!(matches!(shared.news().ending, Some(Ending::Failed(_))));
        let begin = Instant::now();
        while process.exists() {
            assert!(begin.elapsed() < Duration::from_secs(2), "still running");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
