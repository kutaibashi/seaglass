//! Joins the layout, the running sessions, how each one stands, and what is
//! saved of them. The window asks this and nothing else about sessions.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistants::{Assistant, Told, told_by};
use calls::{home_of, went_on_with};
use claude::{Activity, Asker, Latest, Running, accounts, find, find_program};
use explain::line::Tongue;
use explain::tasks::Source;
use find::{Ran, TalkFound};
use projects::{
    Alert, Closed, Conversation, Facts, Layout, Piece, Place, ProjectId, Saving, SessionId, State,
    Store, TextKind, Tracker,
};
use settings::{
    Act, ArabicFont, Beginning, Extra, Glass, Held, Keys, Language, Settings, Speech, Theme,
};
use talks::{Name, Shell, go_on_line, is_read};
use term::{
    Command, Ending, FoundSession, Keep, Lasting, Program, SessionError, SessionOptions,
    end_lasting, find_lasting, is_below,
};

use crate::amount::{LONGEST, amount, paths};
use crate::called::{data_of, name_of};
use crate::calling::{Calling, Calls};
use crate::chores::chores;
use crate::chosen::Chosen;
use crate::errand::line_of;
use crate::ffi::{
    ActKind, AlertData, AlertKind, AwayData, ChosenData, ConversationData, CountData, DeskView,
    EarlierData, Elsewhere, FileData, FoundData, GuessData, GuessesData, GuideData, HeldCommand,
    InTheBox, LimitData, LongWay, MaySend, News, NoticeData, NoticeKind, Offer, OfferKind,
    ProjectData, RanData, Sending, SendingState, ServerData, SessionData, SettingsData, StateKind,
    TalkData, TalkName, TaskData, TextData, Tint, WaitingData, Weight, WishData, WishKind,
    WordsKind,
};
use crate::fixes::{Fix, FixKind, fix_for};
use crate::guide::{Outcome, guide, lessons_of};
use crate::learned::Learned;
use crate::library::{Library, Sought, Typed, name_of_source, source_of, spans};
use crate::limits::{Askers, Meters, Shares};
use crate::message::{Message, Next, Seen, Why, pasted_path};
use crate::moving::{Places, sockets};
use crate::rows::words;
use crate::servers::{Server, server_of, servers};
use crate::watcher::{Known, Watched, Watcher};
use crate::ways::Ways;
use crate::whose::{Runs, without_signs};
use crate::{Session, usual_shell};

/// A shell that ends sooner than this never worked, and its words matter.
const TOO_SOON: Duration = Duration::from_secs(2);
/// A shell that says nothing about its prompt gets a line after this long.
const UNMARKED: Duration = Duration::from_secs(1);
/// How long the window waits for a session to say what it shows.
const A_LOOK: Duration = Duration::from_millis(20);
/// The same before a command runs, which must not be missed.
const TO_READ: Duration = Duration::from_millis(200);
/// How long one session may take to write down its output at the end.
const LAST_WORDS: Duration = Duration::from_millis(500);
/// The same for all of them.
const ALL_LAST_WORDS: Duration = Duration::from_secs(3);

/// The end of a program with one of these, by a signal, is not the person's
/// wish. That is how a session ends when they log out.
const BY_SIGNAL: [i32; 3] = [128 + 1, 128 + 9, 128 + 15];

/// So many conversations that are not open are listed below the sessions.
const EARLIER: usize = 5;
/// This many closed sessions can come back.
const MOST_CLOSED: usize = 10;

/// Everything about projects and sessions.
pub struct Desk {
    layout: Layout,
    /// The layout as it was last given to the store.
    saved: Layout,
    store: Store,
    settings: Settings,
    settings_file: PathBuf,
    /// When the settings file was last changed.
    settings_from: Option<SystemTime>,
    home: PathBuf,
    /// The shell and what to start it with.
    shell: Vec<OsString>,
    /// The language that shell understands.
    tongue: Tongue,
    /// How sessions go on without the window. `None` when they can't.
    keeping: Option<Keeping>,
    live: HashMap<SessionId, Live>,
    /// What new sessions do at their first prompt.
    plans: HashMap<SessionId, Typing>,
    /// When programs opened sessions.
    opened: Vec<Instant>,
    /// When programs wanted to show a page.
    offered: Vec<Instant>,
    /// Without it, only sessions are found.
    library: Option<Library>,
    notices: Vec<NoticeData>,
    trouble: Option<i32>,
    /// The minutes that all rows together told last.
    aged: u64,
    /// The accounts of Claude Code on this computer, as of the last look.
    accounts: Vec<PathBuf>,
    /// Asks Claude Code about itself. Without it, nothing is shown.
    watcher: Option<Watcher>,
    meters: Option<Meters>,
    limits: Shares,
    /// Out of sight in spite of a window of its own.
    hidden: Option<SessionId>,
    /// What it found.
    known: Known,
    /// Watches who calls whom. Without it, no calls are shown.
    calling: Option<Calling>,
    /// What that found.
    calls: Arc<Calls>,
    /// The conversations that changed last, the newest first.
    newest: Vec<TalkFound>,
    /// The sessions that were closed last, the newest at the end.
    closed: Vec<Gone>,
    over: bool,
    /// Whom the last question of [`Desk::count_elsewhere`] left out, and its turn.
    counting: (u32, u32),
    /// What the person knows by now.
    learned: Learned,
    ways: Ways,
    /// The servers of the person, and when they were read.
    servers: Option<(Instant, Vec<Server>)>,
    chosen: Chosen,
    /// This program was never used here.
    first: bool,
    /// For tests: the person is always gone for so much longer.
    gone_longer: Duration,
    /// After how long a question is told once more.
    reminder: Duration,
}

/// What lets sessions go on without the window.
pub(crate) struct Keeping {
    /// The program that keeps one.
    program: PathBuf,
    /// Their sockets, each named by its session's number.
    folder: PathBuf,
}

impl Keeping {
    /// For the sessions that are saved in `data`. `runtime` is the person's
    /// folder for what lasts until they log out.
    pub(crate) fn new(program: PathBuf, runtime: &Path, data: &Path) -> Self {
        let folder = sockets(runtime, data);
        Self { program, folder }
    }

    fn socket(&self, id: SessionId) -> PathBuf {
        self.folder.join(id.0.to_string())
    }

    fn lasting(&self, id: SessionId) -> Lasting {
        Lasting {
            program: self.program.clone(),
            socket: self.socket(id),
        }
    }

    /// The sessions that go on. One that can't be understood is left out; the
    /// person hears of it where it is shown.
    fn all(&self) -> Vec<(SessionId, FoundSession)> {
        let sockets = std::fs::read_dir(&self.folder).into_iter().flatten();
        let ids = sockets.filter_map(|socket| {
            let id = socket.ok()?.file_name().to_str()?.parse().ok()?;
            Some(SessionId(id))
        });
        let mut ids: Vec<_> = ids.collect();
        ids.sort_unstable();
        ids.into_iter()
            .filter_map(|id| Some((id, find_lasting(&self.socket(id)).ok()??)))
            .collect()
    }
}

/// A closed session, with what was deleted of it. Only here, not on the disk.
struct Gone {
    place: Closed,
    output: String,
    /// The message that was being written, with what belongs to it.
    draft: [String; 3],
}

/// A question that nobody has looked at for so long is told once more.
const REMINDER: Duration = Duration::from_secs(180);
/// Programs can tell the person something only so often.
const BETWEEN_MESSAGES: Duration = Duration::from_secs(5);
/// Programs can open this many sessions in such a time.
const MOST_BEHIND: usize = 6;
const BETWEEN_CROWDS: Duration = Duration::from_secs(60);

/// A session that runs.
struct Live {
    session: Arc<term::Session>,
    began: Instant,
    /// What happened before this window came is known.
    back: bool,
    tracker: Tracker,
    /// The program that has the keyboard, as of the last look.
    front: Option<Program>,
    /// Something runs in a shell that doesn't say so.
    busy: bool,
    claude: Option<Claude>,
    assistant: Option<Front>,
    /// Codex or Antigravity in front, and the conversation in it, if that is known.
    runs: Option<Runs>,
    found: Option<Name>,
    /// The same of one that is not in front any more, but may come back.
    aside: Option<(Runs, Option<Name>)>,
    /// The last conversation that was held here.
    talk: Option<Conversation>,
    /// What it ran last.
    command: String,
    /// When that ended, or a reply. Nothing if it was before this window came.
    ended_at: Option<Instant>,
    /// Where the command that runs serves pages, and how many ended before it.
    address: (String, u64),
    /// What ran here the last time is offered and not decided on.
    offers: bool,
    /// A line that failed, and with which code, while what it printed is asked for.
    failed: Option<(String, Option<i32>)>,
    /// What could help. It is gone once anything is typed.
    fix: Option<Fix>,
    /// How the last command ended, for whoever wants it explained.
    outcome: Option<Outcome>,
    /// What is said about it now, by the name it is learned by.
    guided: Option<String>,
    /// What was saved can't be used now, perhaps because a disk is missing. It
    /// stays as it is until the person does something here.
    waits: bool,
    /// What to type once the shell waits for a command.
    line: Option<Typing>,
    /// It goes away once more commands than these have ended, if the last one
    /// went well.
    leaves: Option<u64>,
    /// A message for Claude that is being typed.
    message: Option<Message>,
    /// What the window knows about it.
    told: Option<SessionData>,
    /// Since when it asks where nobody looks. Nothing once that was told again.
    asks: Asks,
    /// What is copied of it is tidied.
    tidies: bool,
    /// When a message of a program was passed on.
    message_at: Option<Instant>,
    /// Since when the person has not seen it.
    left: Option<Left>,
    /// What they should hear about since then. The last counts.
    happened: Option<Happened>,
    /// The same, once they are back and have not begun to work here.
    away: Option<Away>,
}

/// A time that a test has set, in seconds.
fn for_tests(name: &str) -> Option<Duration> {
    let seconds = std::env::var(name).ok()?.parse().ok()?;
    Some(Duration::from_secs(seconds))
}

/// How long a question waits.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Asks {
    /// There is none.
    #[default]
    Nothing,
    /// Nobody has looked since then.
    Unseen(Instant),
    /// The person knows of it: they look, or were told twice.
    Known,
}

/// The moment the person looked away.
#[derive(Clone, Copy)]
struct Left {
    at: Instant,
    /// Where the file of its conversation ended.
    size: u64,
}

/// Something that ended, or asks.
#[derive(Clone, Copy)]
struct Happened {
    alert: Alert,
    /// How long it had worked.
    took: Duration,
}

/// See [`AwayData`].
#[derive(Clone, Copy)]
struct Away {
    minutes: u32,
    happened: Happened,
    begin: u64,
}

/// The title of Codex has up to 48 letters of a name, and the folder.
const LONGEST_TITLE: usize = 400;

/// Whoever was gone for less knows what they were doing.
const AWAY: Duration = Duration::from_secs(60);

/// The name by which it is remembered how far somebody got with the lessons.
const PRACTICE: &str = "@practice";

fn in_words(arabic: bool) -> explain::Language {
    if arabic {
        explain::Language::Arabic
    } else {
        explain::Language::English
    }
}

/// Whether a program of that name could be started.
fn is_installed(name: &str) -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&folders)
        .any(|folder| folder.is_absolute() && folder.join(&name).is_file())
}

/// A command for the prompt.
enum Typing {
    /// To run.
    Run(String),
    /// To run for another program. The session goes when that went well.
    Once(String),
    /// To look at. The person runs it, or not.
    Put(String),
}

/// The AI in front.
struct Front {
    process: u32,
    assistant: Assistant,
    /// Empty for its usual one.
    profile: Option<String>,
    /// It has said once that it works or asks.
    speaks: bool,
}

struct Claude {
    process: u32,
    account: Option<PathBuf>,
    running: Option<Running>,
}

impl Desk {
    /// Opens everything that was saved. This always works, if need be with
    /// nothing in it, and [`Desk::take_notices`] says what went wrong.
    pub(crate) fn open(places: &Places, home: &Path, keeping: Option<Keeping>) -> Self {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let programs = (find_program(home, &path), find("agy", home, &path));
        let (data, settings_file) = (&places.data, &places.settings_file);
        let mut desk = Self::open_with(data, settings_file, home, programs, keeping);
        if places.old_is_open {
            desk.notices
                .retain(|notice| notice.kind != NoticeKind::SavedElsewhere);
            desk.notices
                .push(notice(NoticeKind::OldIsOpen, String::new()));
        }
        desk
    }

    /// The same with others to ask about themselves, Claude Code and Antigravity.
    fn open_with(
        data: &Path,
        settings_file: &Path,
        home: &Path,
        (claude, antigravity): (Option<PathBuf>, Option<PathBuf>),
        keeping: Option<Keeping>,
    ) -> Self {
        let asker = |program| Asker {
            program,
            home: home.to_owned(),
            folder: data.join("asking"),
            variables: term::child_environment(std::env::vars_os()),
        };
        let claude = claude.map(asker);
        let askers = Askers {
            claude: claude.clone(),
            antigravity: antigravity.map(asker),
        };
        let now = SystemTime::now();
        let (store, mut layout, opened) = Store::open(data, now);
        // Those of another window stay with it.
        let keeping = keeping.filter(|_| matches!(opened.saving, Saving::Yes));
        let going_on = keeping.as_ref().map_or_else(Vec::new, Keeping::all);
        for (id, _) in &going_on {
            // Whatever became of the list, nothing runs without being shown.
            layout.adopt(*id, home);
        }
        store.tidy(&layout, now);
        let mut notices = Vec::new();
        if let Some(place) = opened.damaged {
            let text = place.to_string_lossy().into_owned();
            notices.push(notice(NoticeKind::Damaged, text));
        }
        match opened.saving {
            Saving::Yes => {}
            Saving::Elsewhere => notices.push(notice(NoticeKind::SavedElsewhere, String::new())),
            Saving::Impossible(number) => notices.push(trouble(NoticeKind::NotSaved, number)),
        }
        let shell = usual_shell();
        let name = shell.first().map(|name| name.to_string_lossy());
        let mut desk = Self {
            saved: layout.clone(),
            layout,
            store,
            settings: Settings::default(),
            settings_file: settings_file.to_owned(),
            settings_from: None,
            home: home.to_owned(),
            tongue: Tongue::of(&name.unwrap_or_default()),
            shell,
            keeping,
            live: HashMap::new(),
            plans: HashMap::new(),
            opened: Vec::new(),
            offered: Vec::new(),
            library: Library::open(&data.join("library"), home).ok(),
            notices,
            trouble: None,
            aged: 0,
            accounts: accounts(home),
            watcher: Watcher::start(claude, data.join("rooms")).ok(),
            meters: Meters::start(askers).ok(),
            limits: Shares::new(),
            hidden: None,
            known: Known::default(),
            calling: Calling::start(home.to_owned(), data.join("calls")).ok(),
            calls: Arc::default(),
            newest: Vec::new(),
            closed: Vec::new(),
            over: false,
            counting: (0, 0),
            learned: Learned::open(data.join("learned")),
            ways: Ways::default(),
            servers: None,
            chosen: Chosen::open(data.join("chosen")),
            gone_longer: for_tests("SEAGLASS_TEST_AWAY").unwrap_or_default(),
            reminder: for_tests("SEAGLASS_TEST_REMINDER").unwrap_or(REMINDER),
            first: false,
        };
        if !settings_file.exists() {
            desk.first = desk.layout.window.size.is_none();
            let folder = settings_file.parent().unwrap_or(Path::new("/"));
            // Without the file, everything is as usual.
            let _missing = std::fs::create_dir_all(folder)
                .and_then(|()| std::fs::write(settings_file, Settings::example()))
                .is_err();
        }
        desk.read_settings();
        for (id, found) in going_on {
            // One that breaks now is looked for again when it is shown.
            let _later = desk.take_up(id, found).is_err();
        }
        desk
    }

    /// Goes on with a session that ran without a window.
    fn take_up(
        &mut self,
        id: SessionId,
        found: FoundSession,
    ) -> Result<Arc<term::Session>, SessionError> {
        let age = found.began.elapsed().unwrap_or_default();
        let file = found.kept.as_ref().filter(|_| self.keeps(id));
        let file = file.map(|file| self.store.again(id, file));
        let knows_file = file.is_some();
        let keep = file.map(|file| Keep {
            older: self.store.older_than(id, &file),
            file,
        });
        let session = Arc::new(term::Session::resume(
            found,
            keep,
            self.settings.scrollback,
        )?);
        let mut live = self.live_with(id, Arc::clone(&session), None);
        live.began = live.began.checked_sub(age).unwrap_or(live.began);
        live.back = false;
        live.session.send(Command::FollowTyping(self.follows()));
        self.live.insert(id, live);
        if !knows_file {
            self.keep_or_forget(id);
        }
        Ok(session)
    }

    /// Everything about a session that begins to run in this window.
    fn live_with(&self, id: SessionId, session: Arc<term::Session>, plan: Option<Typing>) -> Live {
        let offers = plan.is_none() && self.offer_of(id).kind != OfferKind::None;
        let place = self.layout.session(id);
        let waits = place.is_some_and(|place| {
            nearest(&place.folder, &self.home) != place.folder || (!offers && place.talk.is_some())
        });
        let now = Instant::now();
        Live {
            session,
            began: now,
            back: true,
            tracker: Tracker::new(now),
            front: None,
            busy: false,
            claude: None,
            assistant: None,
            command: String::new(),
            ended_at: None,
            address: (String::new(), 0),
            runs: None,
            found: None,
            aside: None,
            talk: None,
            offers,
            waits,
            line: plan,
            leaves: None,
            message: None,
            told: None,
            failed: None,
            fix: None,
            outcome: None,
            guided: None,
            asks: Asks::Nothing,
            tidies: false,
            message_at: None,
            left: None,
            happened: None,
            away: None,
        }
    }

    /// Reads the settings again if the file has changed. Returns whether it has.
    fn read_settings(&mut self) -> bool {
        let changed = std::fs::metadata(&self.settings_file).and_then(|about| about.modified());
        let changed = changed.ok();
        if changed == self.settings_from {
            return false;
        }
        self.settings_from = changed;
        let bytes = std::fs::read(&self.settings_file).unwrap_or_default();
        let (settings, wrong) = Settings::read(&String::from_utf8_lossy(&bytes));
        self.notices
            .retain(|notice| notice.kind != NoticeKind::Settings);
        if !wrong.is_empty() {
            let lines: Vec<_> = wrong.iter().map(u32::to_string).collect();
            self.notices
                .push(notice(NoticeKind::Settings, lines.join(", ")));
        }
        let zoom = &mut self.layout.window;
        if zoom.zoomed_from != Some(settings.text_size) {
            zoom.text_size = None;
        }
        let old = std::mem::replace(&mut self.settings, settings);
        let lines = self.settings.scrollback;
        if old.scrollback != lines {
            for live in self.live.values() {
                live.session.send(Command::KeepLines(lines));
            }
        }
        self.follow();
        if old.keep_output != self.settings.keep_output {
            let all: Vec<_> = self.layout.sessions().map(|place| place.id).collect();
            for id in all {
                self.keep_or_forget(id);
            }
        }
        true
    }

    /// Changes one setting in the file, with a value as it stands there. Returns
    /// whether that worked. If the file can't be written, a notice says so.
    pub(crate) fn change_setting(&mut self, name: &str, value: &str) -> bool {
        let done = self.change_file(|text| settings::change(text, name, value));
        if done && name == "text_size" {
            // Also when it is the one that stood there already.
            self.layout.window.text_size = None;
            self.save();
        }
        done
    }

    pub(crate) fn settings_text(&self) -> String {
        let bytes = std::fs::read(&self.settings_file);
        bytes.map_or_else(
            |_| Settings::example().to_owned(),
            |bytes| String::from_utf8_lossy(&bytes).into_owned(),
        )
    }

    pub(crate) fn usual_settings(&self) -> String {
        let usual = Settings::example();
        let said = format!("\"{}\"", self.settings.beginning.name());
        settings::change(usual, "beginning", &said).unwrap_or_else(|| usual.to_owned())
    }

    pub(crate) fn weigh_settings(&self, text: &str) -> Weight {
        if !Settings::is_file(text) {
            return Weight::Wrong;
        }
        let forgets = self.settings.keep_output && !Settings::read(text).0.keep_output;
        if forgets {
            Weight::Forgets
        } else {
            Weight::Fine
        }
    }

    pub(crate) fn replace_settings(&mut self, text: &str) -> bool {
        if self.weigh_settings(text) == Weight::Wrong {
            return false;
        }
        self.layout.window.text_size = None;
        self.change_file(|_| Some(text.to_owned()))
    }

    /// Changes the settings file and reads it again.
    fn change_file(&mut self, change: impl Fn(&str) -> Option<String>) -> bool {
        let new = match std::fs::read(&self.settings_file) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => change(&text),
                Err(_) => return self.not_saved(&io::ErrorKind::InvalidData.into()),
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => change(Settings::example()),
            Err(error) => return self.not_saved(&error),
        };
        let Some(new) = new else {
            return false;
        };
        if let Err(error) = replace(&self.settings_file, new.as_bytes()) {
            return self.not_saved(&error);
        }
        self.settings_from = None;
        self.read_settings();
        self.save();
        true
    }

    fn not_saved(&mut self, error: &io::Error) -> bool {
        let told = trouble(NoticeKind::SettingsNotSaved, projects::number_of(error));
        self.notices.push(told);
        false
    }

    pub(crate) fn settings(&self) -> SettingsData {
        let settings = &self.settings;
        SettingsData {
            arabic: settings.language == Language::Arabic,
            english: settings.language == Language::English,
            day: settings.theme == Theme::Day,
            night: settings.theme == Theme::Night,
            tint: match settings.glass {
                Glass::Smoke => Tint::Smoke,
                Glass::Blue => Tint::Blue,
                Glass::Teal => Tint::Teal,
            },
            text_size: self.layout.window.text_size.unwrap_or(settings.text_size),
            chosen_size: settings.text_size,
            naskh: settings.arabic_font == ArabicFont::Naskh,
            solid_panels: settings.solid_panels,
            alerts: settings.alerts,
            remind: settings.remind,
            clean_copy: settings.clean_copy,
            shorter_ways: settings.shorter_ways,
            arrows_follow_text: settings.arrows_follow_text,
            keep_output: settings.keep_output,
            stay_awake: settings.stay_awake,
            claude_limits: settings.claude_limits,
            calls: settings.calls,
            tell_away: settings.tell_away,
            keep_running: settings.keep_running,
            check_updates: settings.check_updates,
            scrollback: settings.scrollback,
            row_lines: settings.row_lines,
            latin_font: settings.latin_font.clone(),
            line_space: settings.line_space,
            ai_address: settings.ai_address.clone(),
            ai_model: settings.ai_model.clone(),
            voice_english: settings.voice_language == Speech::English,
            voice_arabic: settings.voice_language == Speech::Arabic,
            voice_words: settings.voice_words.clone(),
            night_colours: settings.night_colours.clone(),
            day_colours: settings.day_colours.clone(),
            extras: settings.extras().map(str::to_owned).collect(),
            editor: settings.editor.clone(),
            file: self.settings_file.to_string_lossy().into_owned(),
        }
    }

    pub(crate) fn window_was(&self) -> &projects::Window {
        &self.layout.window
    }

    /// Changes the size of the letters by some points. 0 gives them the size in
    /// the settings.
    pub(crate) fn change_text_size(&mut self, points: f64) {
        let size = self.settings().text_size + points;
        let window = &mut self.layout.window;
        window.text_size = (points != 0.0).then_some(size.clamp(6.0, 72.0));
        window.zoomed_from = Some(self.settings.text_size);
        self.save();
    }

    pub(crate) fn act(
        &self,
        place: u32,
        shift: bool,
        ctrl: bool,
        alt: bool,
        meta: bool,
    ) -> ActKind {
        let act = act_with(&self.settings.keys, place, [shift, ctrl, alt, meta]);
        if self.offers(act) { act } else { ActKind::None }
    }

    pub(crate) fn offers(&self, kind: ActKind) -> bool {
        let extra = act_of(kind).and_then(Act::extra);
        extra.is_none_or(|extra| self.settings.has(extra))
    }

    pub(crate) fn keys_of(&self, kind: ActKind) -> String {
        let act = act_of(kind);
        act.map_or_else(String::new, |act| self.settings.keys.name(act))
    }

    pub(crate) fn went_long(&mut self, way: LongWay) -> bool {
        self.settings.shorter_ways && self.ways.long(way, &mut self.learned)
    }

    pub(crate) fn went_short(&mut self, act: ActKind) {
        let way = match act {
            ActKind::Copy => LongWay::Copy,
            ActKind::Paste => LongWay::Paste,
            ActKind::Next | ActKind::Previous | ActKind::Switch | ActKind::NextWaiting => {
                LongWay::Sessions
            }
            ActKind::CommandBefore | ActKind::CommandAfter => LongWay::Scroll,
            ActKind::Changes => LongWay::Changes,
            _ => return,
        };
        Ways::short(way, &mut self.learned);
    }

    pub(crate) fn servers(&mut self) -> Vec<ServerData> {
        /// A search asks with every letter.
        const SOON: Duration = Duration::from_secs(5);
        if !self.settings.has(Extra::Servers) {
            return Vec::new();
        }
        let known = self.servers.take();
        let known = known.filter(|(at, _)| at.elapsed() < SOON);
        let known = known.unwrap_or_else(|| (Instant::now(), servers(&self.home)));
        let (_, all) = self.servers.insert(known);
        let data = all.iter().map(|server| {
            let place = match (server.user.as_str(), server.address.as_str()) {
                ("", address) => address.to_owned(),
                (user, "") => format!("{user}@{}", server.name),
                (user, address) => format!("{user}@{address}"),
            };
            ServerData {
                name: server.name.clone(),
                place: plain(&place, 200),
            }
        });
        data.collect()
    }

    /// Gives an act other keys, or none. The act that had them loses them.
    pub(crate) fn change_keys(&mut self, kind: ActKind, keys: &str) -> bool {
        let Some(act) = act_of(kind) else {
            return false;
        };
        let old = self.settings.keys.clone();
        let taken =
            Act::all().find(|other| *other != act && !keys.is_empty() && old.name(*other) == keys);
        self.change_file(|text| {
            let text = match taken {
                Some(taken) => settings::change_keys(text, taken, "")?,
                None => text.to_owned(),
            };
            settings::change_keys(&text, act, keys)
        })
    }

    /// What the person should know about files of ours. Each is told once.
    pub(crate) fn take_notices(&mut self) -> Vec<NoticeData> {
        std::mem::take(&mut self.notices)
    }

    // Sessions that run.

    /// Starts the program of a session that is in the layout.
    pub(crate) fn start(
        &mut self,
        id: u32,
        cols: u16,
        rows: u16,
    ) -> Result<Box<Session>, SessionError> {
        let id = SessionId(id);
        if let Some(live) = self.live.get(&id) {
            return Ok(Box::new(Session::new(Arc::clone(&live.session))));
        }
        let socket = self.keeping.as_ref().map(|keeping| keeping.socket(id));
        if let Some(socket) = socket
            && let Some(found) = find_lasting(&socket)?
        {
            return Ok(Box::new(Session::new(self.take_up(id, found)?)));
        }
        let home = &self.home;
        let place = self.layout.session(id);
        let folder = place.map_or(home.clone(), |place| nearest(&place.folder, home));
        let plan = self.plans.remove(&id);
        let kept = self
            .keeps(id)
            .then(|| self.store.output(id, SystemTime::now()))
            .flatten();
        let (before, keep) = kept.map_or((String::new(), None), |kept| {
            let (file, older) = (kept.file, kept.older);
            (kept.before, Some(Keep { file, older }))
        });
        let options = SessionOptions {
            program: self.shell.clone(),
            folder,
            cols,
            rows,
            before,
            keep,
            variables: self.variables(id),
            lines: self.settings.scrollback,
        };
        let keeping = self.keeping.as_ref();
        let keeping = keeping.filter(|_| self.settings.keep_running);
        let lasting = keeping
            .map(|keeping| term::Session::start_lasting(options.clone(), &keeping.lasting(id)));
        let session = Arc::new(match lasting {
            // Better one that ends with the window than none.
            None | Some(Err(SessionError::Device(_))) => term::Session::start(options)?,
            Some(started) => started?,
        });
        let live = self.live_with(id, Arc::clone(&session), plan);
        live.session.send(Command::FollowTyping(self.follows()));
        self.live.insert(id, live);
        Ok(Box::new(Session::new(session)))
    }

    /// Whether a session whose program has ended should go away. One that never
    /// worked stays, with its words.
    pub(crate) fn is_through(&self, id: u32) -> bool {
        let Some(live) = self.live.get(&SessionId(id)) else {
            return true;
        };
        match live.session.ending() {
            Some(Ending::Exited(code)) if live.session.lasts() && BY_SIGNAL.contains(&code) => {
                false
            }
            Some(Ending::Exited(code)) => {
                code == 0 || live.session.shell().marked || live.began.elapsed() > TOO_SOON
            }
            _ => false,
        }
    }

    /// Looks at one session again, because it has news.
    pub(crate) fn refresh(&mut self, id: u32, active: bool) -> News {
        let mut news = News::default();
        self.look(SessionId(id), active, &mut news);
        self.save();
        news
    }

    /// Looks at everything, also at what gives no sign of its own. Once a second.
    pub(crate) fn tick(&mut self, active: bool) -> News {
        let mut news = News {
            settings: self.read_settings(),
            ..News::default()
        };
        let all: Vec<_> = self.live.keys().copied().collect();
        for id in all {
            if let Some(live) = self.live.get_mut(&id) {
                live.look_at_programs(&self.home);
                live.session.send(Command::Glance);
            }
            self.look(id, active, &mut news);
        }
        news.changed |= self.watch();
        news.changed |= self.measure();
        news.changed |= self.look_for_calls();
        let newest = self.library.as_ref().map(Library::newest);
        let newest = newest.unwrap_or_default();
        if newest != self.newest {
            self.newest = newest;
            news.changed = true;
        }
        // The rows tell since when, so they are told anew each minute.
        let places = self.layout.sessions();
        let ages = places.map(|place| self.minutes(place, self.live.get(&place.id)));
        let ages = ages.chain(self.earlier().into_iter().map(|talk| talk.minutes));
        let aged = ages.filter_map(|age| u64::try_from(age).ok()).sum();
        news.changed |= aged != self.aged;
        self.aged = aged;
        let now = self.store.trouble();
        if now != self.trouble {
            self.trouble = now;
            self.notices
                .extend(now.map(|number| trouble(NoticeKind::NotSaved, number)));
        }
        self.save();
        news
    }

    fn look(&mut self, id: SessionId, active: bool, news: &mut News) {
        if self.over {
            return;
        }
        let seen = active && self.is_in_sight(id);
        let Some(live) = self.live.get_mut(&id) else {
            return;
        };
        let comes_back = !live.back;
        if comes_back {
            if !live.session.is_back() {
                return;
            }
            live.back = true;
            live.look_at_programs(&self.home);
            // What runs in it is still the same.
            let saved = self
                .layout
                .session(id)
                .and_then(|place| place.talk.as_ref());
            live.goes_on_with(saved.and_then(name_of_saved));
        }
        let shell = live.session.shell();
        let running = shell.running.is_some() || (!shell.marked && live.busy);
        if let Some(command) = &shell.running {
            live.command.clone_from(command);
        }
        if running || shell.ended > 0 {
            live.offers = false;
            live.waits = false;
        }
        live.offers &= !live.session.was_given_text();
        let ready = shell.at_prompt || (!shell.marked && live.began.elapsed() > UNMARKED);
        match live.line.take_if(|_| ready) {
            Some(Typing::Run(line)) => {
                live.session
                    .send(Command::Input(format!("{line}\r").into()));
            }
            Some(Typing::Once(line)) => {
                live.leaves = Some(shell.ended);
                // Its words may hold a tab or a new line, which are keys otherwise.
                live.session.send(Command::PasteAnyway(line));
                live.session.send(Command::Input("\r".into()));
            }
            Some(Typing::Put(line)) => live.session.send(Command::Paste(line)),
            None => {}
        }
        let is_over = |before: &mut u64| shell.at_prompt && shell.ended > *before;
        if live.leaves.take_if(is_over).is_some() && shell.last_code == Some(0) {
            // As if the person pressed Ctrl+D.
            live.session.send(Command::Input("\x04".into()));
        }
        if running {
            live.failed = None;
            live.fix = None;
        }
        // Before the runs are looked at, so that it belongs to the last one.
        if let Some(printed) = live.session.take_failure()
            && let Some((line, code)) = live.failed.take()
        {
            live.fix = fix_for(&line, code, &printed, &is_installed);
            if let Some(outcome) = &mut live.outcome {
                outcome.printed = Some(printed);
            }
        }
        for run in live.session.take_runs() {
            live.fix = None;
            live.failed = None;
            if !comes_back {
                live.ended_at = Some(Instant::now());
            }
            let guides = self.settings.has(Extra::Guide) && !comes_back;
            live.outcome = guides.then_some(Outcome {
                code: run.code,
                silent: run.silent,
                printed: None,
            });
            let room = self.home.join(explain::lessons::FOLDER);
            if guides && let Some(folder) = shell.folder.as_ref().filter(|at| at.starts_with(&room))
            {
                let last = explain::lessons::Last {
                    line: &run.line,
                    folder,
                    tongue: self.tongue,
                };
                let lesson = self.learned.place(PRACTICE);
                if explain::lessons::is_done(lesson, &last, &room) {
                    self.learned.put(PRACTICE, lesson + 1);
                }
            }
            if guides && run.code == Some(0) {
                for name in lessons_of(&run.line, self.tongue) {
                    self.learned.seen(&name);
                }
            }
            let explains = guides || self.settings.has(Extra::Fixes);
            if !running && !comes_back && explains && run.code != Some(0) {
                live.failed = Some((run.line.clone(), run.code));
                live.session.send(Command::TakeFailure);
            }
            if !comes_back && self.settings.shorter_ways {
                news.ways
                    .extend(self.ways.ran(&run.line, &mut self.learned));
            }
            let at = run.at.duration_since(UNIX_EPOCH).unwrap_or_default();
            // A quick one was never seen running.
            if !running && !run.line.is_empty() {
                live.command.clone_from(&run.line);
            }
            if let Some(library) = &self.library {
                library.ran(Ran {
                    line: run.line,
                    folder: run.folder,
                    at: i64::try_from(at.as_secs()).unwrap_or_default(),
                    code: run.code,
                    took: u32::try_from(run.took.as_secs()).unwrap_or(u32::MAX),
                });
            }
        }
        if !running || live.assistant.is_some() || live.address.1 != shell.ended {
            live.address = (String::new(), shell.ended);
        }
        if running && live.assistant.is_none() {
            let address = live.session.glance().address;
            if !address.is_empty() {
                live.address.0 = address;
            }
        }
        let tidies = running && live.assistant.is_some() && self.settings.clean_copy;
        if tidies != live.tidies {
            live.tidies = tidies;
            live.session.send(Command::TidyCopies(tidies));
        }
        let report = live.session.status();
        let claude = live.claude.as_ref().filter(|_| running);
        // Without marks, nobody knows whose word it is.
        let can_speak = running || !shell.marked;
        let assistant = live.assistant.as_mut().filter(|_| running);
        let elsewhere = can_speak && assistant.is_none() && speaker(report.as_ref()).is_some();
        // Claude Code writes down what it does. Others only show it.
        let other = assistant.filter(|front| front.assistant != Assistant::Claude);
        let mut speaks = false;
        let shown = other.map(|front| {
            let activity = match told_by(&live.session.title()) {
                Told::Asks => Activity::Waiting,
                Told::Works => Activity::Busy,
                Told::Nothing if shell.progress.is_some() => Activity::Busy,
                Told::Nothing => Activity::Idle,
            };
            front.speaks |= activity != Activity::Idle || report.is_some();
            speaks = front.speaks;
            Some(activity)
        });
        let facts = Facts {
            report: report.as_ref(),
            assistant: claude
                .map(|claude| claude.running.as_ref()?.activity)
                .or(shown)
                .or(elsewhere.then_some(None)),
            running,
            ended: shell.ended,
            last_code: shell.last_code,
            took: shell.took,
            seen,
            now: Instant::now(),
        };
        if comes_back {
            // How it stood when the last window left is no news.
            let _known = live.tracker.update(&Facts {
                ended: shell.known,
                seen: true,
                ..facts
            });
        }
        let worked = (live.tracker.state() == State::Working).then(|| live.tracker.since());
        let alert = live.tracker.update(&facts);
        if worked.is_some() && live.tracker.state() != State::Working {
            live.ended_at = Some(Instant::now());
        }
        if let Some(alert) = alert {
            let took = worked.map_or(shell.took, |since| since.elapsed());
            live.happened = Some(Happened { alert, took });
        }
        let conversation = running.then(|| live.conversation(&self.known)).flatten();
        // The others say nothing of a new one until it has a message. Then the old one
        // is no longer what is held here.
        if conversation.is_some() || live.runs.is_some() {
            live.talk.clone_from(&conversation);
        } else if let Some(front) = live.assistant.as_ref().filter(|_| running) {
            // Nor is that of another program.
            let is_others = |talk: &mut Conversation| {
                name_of_saved(talk).is_some_and(|name| name.assistant != front.assistant)
            };
            live.talk.take_if(is_others);
        }
        let is_claude = claude.is_some();
        let again = live.asks_again(seen, self.reminder);
        live.notice_the_person(seen, self.gone_longer);
        live.away.take_if(|_| !self.settings.tell_away);
        // What an AI is seen to do is told already.
        let may_tell = self.settings.alerts && !seen && !is_claude && !elsewhere && !speaks;
        let waits_still = |at: Instant| at.elapsed() < BETWEEN_MESSAGES;
        if may_tell && live.message_at.is_some_and(waits_still) {
            // The last one of a crowd is told later.
        } else if let Some(message) = live.session.take_message().filter(|_| may_tell) {
            live.message_at = Some(Instant::now());
            let gap = if message.title.is_empty() || message.text.is_empty() {
                ""
            } else {
                ": "
            };
            news.alerts.push(AlertData {
                session: id.0,
                kind: AlertKind::Message,
                code: 0,
                text: plain(&[&message.title, gap, &message.text].concat(), 200),
            });
        }
        let undecided = live.offers || live.line.is_some() || live.waits;
        let waits = live.waits;
        if let Some(place) = self.layout.session_mut(id) {
            if let Some(folder) = shell.folder.filter(|_| !waits) {
                place.folder = folder;
            }
            if !undecided {
                place.running = shell.running;
                place.talk = conversation;
            }
        }
        if let Some(alert) = alert.filter(|_| self.settings.alerts) {
            news.alerts.push(self.alert(id, alert, report));
        } else if again && self.settings.alerts && self.settings.remind {
            let mut alert = self.alert(id, Alert::NeedsYou, report);
            alert.kind = AlertKind::StillNeedsYou;
            news.alerts.push(alert);
        }
        let data = self.session_data(id);
        if let Some(live) = self.live.get_mut(&id)
            && live.told != data
        {
            live.told = data;
            news.changed = true;
        }
    }

    fn alert(&self, id: SessionId, alert: Alert, report: Option<grid::Report>) -> AlertData {
        let (kind, code) = kind_of(alert);
        let text = match alert {
            Alert::NeedsYou | Alert::ReplyFinished => {
                report.map(|report| report.message).unwrap_or_default()
            }
            Alert::CommandFinished | Alert::CommandFailed(_) => {
                self.live.get(&id).map_or("", |live| &live.command).into()
            }
        };
        AlertData {
            session: id.0,
            kind,
            code,
            text: plain(&text, 200),
        }
    }

    // What the window shows.

    pub(crate) fn view(&self) -> DeskView {
        let projects = self.layout.projects().iter().map(|project| ProjectData {
            id: project.id.0,
            name: project.name.clone(),
            folder: project.folder.to_string_lossy().into_owned(),
            keeps: project.keeps,
            colour: project.colour,
            folded: project.folded,
            account: (project.account.as_ref()).map_or_else(String::new, |account| {
                account.to_string_lossy().into_owned()
            }),
        });
        let sessions = self.layout.sessions();
        let (shown, focused) = (self.layout.shown(), self.layout.focused());
        let hidden = |id: SessionId| !shown.contains(&id) && Some(id) != focused;
        DeskView {
            projects: projects.collect(),
            sessions: sessions
                .filter_map(|place| self.session_data(place.id))
                .collect(),
            shown: shown.iter().map(|id| id.0).collect(),
            apart: self.layout.apart().iter().map(|id| id.0).collect(),
            dropped: self.layout.dropped().map_or(0, |id| id.0),
            focused: focused.map_or(0, |id| id.0),
            waiting: told(self.waiting()),
            elsewhere: told(self.waiting().filter(|(id, _)| hidden(*id))),
            sidebar_hidden: self.layout.window.sidebar_hidden,
            sidebar_width: self.layout.window.sidebar_width.unwrap_or_default(),
            others_folded: self.layout.window.others_folded,
            earlier: self.earlier(),
            earlier_folded: self.layout.window.earlier_folded,
            together: self.layout.together().iter().map(|id| id.0).collect(),
            whole: self.layout.is_whole(),
            across: self.layout.lines().across,
            down: self.layout.lines().down,
            can_reopen: !self.closed.is_empty(),
            limits: self.limits(),
        }
    }

    pub(crate) fn count_elsewhere(&mut self, but: u32, text: &str, pattern: bool) {
        self.counting = (but, self.counting.1.wrapping_add(1));
        for live in self.others(but) {
            live.1.session.send(Command::Count {
                text: text.to_owned(),
                pattern,
                turn: self.counting.1,
            });
        }
    }

    pub(crate) fn counted_elsewhere(&self, all: &mut bool) -> Vec<Elsewhere> {
        let (but, turn) = self.counting;
        *all = true;
        let mut found = Vec::new();
        for (id, live) in self.others(but) {
            match live.session.counted() {
                Some((known, count)) if known == turn => {
                    if count > 0 {
                        found.push(Elsewhere {
                            session: id.0,
                            count,
                        });
                    }
                }
                // One that has ended says nothing any more.
                _ => *all &= live.session.ending().is_some(),
            }
        }
        found
    }

    /// The sessions that run, from top to bottom, without one of them.
    fn others(&self, but: u32) -> impl Iterator<Item = (SessionId, &Live)> {
        let ids = self.layout.sessions().map(|place| place.id);
        ids.filter(move |id| id.0 != but)
            .filter_map(|id| Some((id, self.live.get(&id)?)))
    }

    fn limits(&self) -> Vec<LimitData> {
        let limits = self.limits.iter().flat_map(|((assistant, home), limits)| {
            let account = self.account_of(*assistant, home);
            limits.iter().map(move |limit| LimitData {
                assistant: assistant.command().to_owned(),
                account: account.clone(),
                name: plain(&limit.name, 60),
                used: limit.used,
                resets: plain(&limit.resets, 60),
                renews: limit.renews,
                told: limit.told,
            })
        });
        limits.collect()
    }

    /// The folder of an account, where there are several.
    fn account_of(&self, assistant: Assistant, home: &Path) -> String {
        let several = match assistant {
            Assistant::Claude => self.accounts.len() > 1,
            _ => talks::usual_home(assistant, &self.home).is_none_or(|usual| usual != home),
        };
        if several {
            home.to_string_lossy().into_owned()
        } else {
            String::new()
        }
    }

    /// What happened in a session while the person was away.
    pub(crate) fn away(&self, id: u32) -> AwayData {
        let live = self.live.get(&SessionId(id));
        let Some((live, away)) = live.and_then(|live| Some((live, live.away?))) else {
            return AwayData::default();
        };
        let (kind, code) = kind_of(away.happened.alert);
        AwayData {
            known: true,
            minutes: away.minutes,
            kind,
            code,
            took: u32::try_from(away.happened.took.as_secs()).unwrap_or(u32::MAX),
            line: plain(&live.command, 200),
            begin: away.begin,
        }
    }

    /// The person has read it, or works here again.
    pub(crate) fn forget_away(&mut self, id: u32) {
        if let Some(live) = self.live.get_mut(&SessionId(id)) {
            live.away = None;
        }
    }

    /// The last lines that a session printed.
    pub(crate) fn last_lines(&self, id: u32) -> Vec<String> {
        let live = self.live.get(&SessionId(id));
        let tail = live.map_or_else(Vec::new, |live| live.session.glance().tail);
        tail.iter().map(|line| plain(line, 200)).collect()
    }

    /// The sessions where something ended unseen, the oldest first.
    fn unread(&self) -> impl Iterator<Item = SessionId> {
        let mut unread: Vec<_> = (self.live.iter())
            .filter(|(_, live)| live.tracker.unread())
            .map(|(id, live)| (live.tracker.since(), *id))
            .collect();
        unread.sort_unstable();
        unread.into_iter().map(|(_, id)| id)
    }

    /// The sessions that need the person, the one waiting longest first.
    fn waiting(&self) -> impl Iterator<Item = (SessionId, Instant)> {
        let mut waiting: Vec<_> = (self.live.iter())
            .filter(|(_, live)| live.tracker.state() == State::NeedsYou)
            .map(|(id, live)| (*id, live.tracker.since()))
            .collect();
        waiting.sort_by_key(|(id, since)| (*since, *id));
        waiting.into_iter()
    }

    fn session_data(&self, id: SessionId) -> Option<SessionData> {
        let place = self.layout.session(id)?;
        let live = self.live.get(&id);
        let state = live.map_or(State::Idle, |live| live.tracker.state());
        let is_new = place.project.is_none()
            && !self.home.starts_with(&place.folder)
            && place.folder.is_dir();
        let progress = live.and_then(|live| live.session.shell().progress);
        let glance = live.map_or_else(term::Glance::default, |live| live.session.glance());
        let line = (self.settings.row_lines > 2).then_some(&glance.line);
        let (assistant, profile) = self.assistant(place, live);
        let command = live
            .filter(|_| assistant.is_none())
            .map_or("", |live| &live.command);
        let calls = self.talk_in(place, live);
        let calls = calls.map_or_else(Vec::new, |talk| self.calls_of(&talk));
        let running: u32 = calls.iter().map(|count| count.running).sum();
        let latest = self.latest(place, live);
        let (words_kind, words) = match latest {
            // A question to the person comes first.
            _ if running > 0 && state != State::NeedsYou => (WordsKind::Calls, running.to_string()),
            Some((latest, _)) => words(latest, state),
            None => (WordsKind::Nothing, String::new()),
        };
        // A conversation says more in its own words.
        let line = line.filter(|_| assistant.is_none());
        let server = live
            .filter(|_| self.settings.has(Extra::Servers))
            .and_then(Live::server);
        Some(SessionData {
            id: id.0,
            project: place.project.map_or(0, |project| project.0),
            name: self.name(place, live),
            assistant: assistant.map_or("", Assistant::command).to_owned(),
            assistant_name: assistant.map_or("", Assistant::name).to_owned(),
            has_profile: profile.is_some(),
            profile: plain(&profile.unwrap_or_default(), 60),
            state: match state {
                State::NeedsYou => StateKind::NeedsYou,
                State::Failed => StateKind::Failed,
                State::Working => StateKind::Working,
                State::Finished => StateKind::Finished,
                State::Idle => StateKind::Idle,
            },
            reply: live.is_some_and(|live| live.tracker.reply()),
            unread: live.is_some_and(|live| live.tracker.unread()),
            done: live.is_some_and(|live| live.tracker.done()),
            away: live.is_some_and(|live| live.away.is_some()),
            claude: live.is_some_and(Live::speaks_as_claude),
            talks: live.is_some_and(|live| live.speaks_as_claude() || live.shows_talk()),
            account: live
                .and_then(Live::account)
                .map_or_else(String::new, |(assistant, home)| {
                    self.account_of(assistant, home)
                }),
            full: live
                .and_then(Live::talk)
                .and_then(|talk| self.known.full.get(&talk).copied())
                .unwrap_or_default(),
            folder: place.folder.to_string_lossy().into_owned(),
            offers_project: is_new,
            branch: plain(&glance.branch, 60),
            line: line.map_or_else(String::new, |line| plain(line, 120)),
            last: plain(command, 60),
            words_kind,
            words,
            calls,
            address: live.map_or_else(String::new, |live| plain(&live.address.0, 200)),
            on_server: server.is_some(),
            server: plain(&server.unwrap_or_default(), 60),
            minutes: self.minutes(place, live),
            progress: progress.map_or(-1, |progress| progress.share.into()),
            progress_failed: progress.is_some_and(|progress| progress.failed),
        })
    }

    /// The last thing in the conversation of a session that runs there or could go
    /// on, and when it was.
    fn latest(&self, place: &Place, live: Option<&Live>) -> Option<&(Latest, SystemTime)> {
        self.known.latest.get(&self.talk_in(place, live)?)
    }

    /// The conversation that a session shows, or could go on with.
    fn talk_in(&self, place: &Place, live: Option<&Live>) -> Option<Name> {
        match live.filter(|live| !live.offers) {
            Some(live) => live.talk().filter(|_| live.shows_talk()),
            None => place.talk.as_ref().and_then(name_of_saved),
        }
    }

    /// The AIs that a conversation called.
    fn calls_of(&self, name: &Name) -> Vec<CountData> {
        let counts = self.calls.counts.get(name);
        let data = |count: &calls::Count| CountData {
            assistant: count.assistant.command().to_owned(),
            name: count.assistant.name().to_owned(),
            all: count.all,
            running: count.running,
            failed: count.failed,
        };
        counts.into_iter().flatten().map(data).collect()
    }

    /// How long a session has stood like this, or at rest since something happened
    /// there. -1 when that says nothing.
    fn minutes(&self, place: &Place, live: Option<&Live>) -> i32 {
        let whole = |minutes: u32| i32::try_from(minutes).unwrap_or(i32::MAX);
        if let Some(live) = live.filter(|live| live.tracker.state() != State::Idle) {
            return whole(minutes(live.tracker.since()));
        }
        let age = match self.latest(place, live) {
            Some((_, at)) => age(*at),
            None => live.and_then(|live| live.ended_at).map_or(0, minutes),
        };
        // Of what has just finished, that is news.
        let done = live.is_some_and(|live| live.tracker.done());
        if age == 0 && !done { -1 } else { whole(age) }
    }

    /// The last conversations that are not open.
    fn earlier(&self) -> Vec<EarlierData> {
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let named = self.newest.iter();
        let named = named.filter_map(|talk| Some((name_of_source(&talk.source)?, talk)));
        let closed = named.filter(|(name, _)| {
            // One that a chat called is not the person's.
            !self.calls.called.contains(name) && self.where_it_runs(name).is_none()
        });
        let told = closed.filter_map(|(name, talk)| {
            let title = plain(&talk.title.text, 100);
            let at = UNIX_EPOCH + Duration::from_secs(u64::try_from(talk.at).ok()?);
            let project = self.layout.project_for(&talk.folder);
            (!title.is_empty()).then(|| EarlierData {
                folder: text(&talk.folder),
                title,
                project: project.map_or(0, |project| project.0),
                minutes: i32::try_from(age(at)).unwrap_or(i32::MAX),
                calls: self.calls_of(&name),
                name: data_of(&name),
            })
        });
        told.take(EARLIER).collect()
    }

    /// The AI of a session, and its profile if that tells something.
    fn assistant(&self, place: &Place, live: Option<&Live>) -> (Option<Assistant>, Option<String>) {
        let several = self.accounts.len() > 1;
        let Some(live) = live.filter(|live| !live.offers) else {
            // The one that was here the last time.
            let Some(name) = place.talk.as_ref().and_then(name_of_saved) else {
                return (None, None);
            };
            let profile = name.assistant.named(&name.home);
            let tells = match name.assistant {
                Assistant::Claude => several,
                Assistant::Codex => !profile.is_empty(),
                _ => false,
            };
            return (Some(name.assistant), tells.then_some(profile));
        };
        match live.shown_assistant() {
            Some(front) => {
                let tells = front.assistant != Assistant::Claude || several;
                let profile = front.profile.clone().filter(|_| tells);
                (Some(front.assistant), profile)
            }
            None => (live.speaker(), None),
        }
    }

    fn name(&self, place: &Place, live: Option<&Live>) -> String {
        if let Some(name) = &place.name {
            return plain(name, 100);
        }
        let Some(live) = live.filter(|live| !live.offers) else {
            // As it was the last time.
            let topic = place.talk.as_ref().map(|talk| talk.topic.as_str());
            return plain(topic.unwrap_or_default(), 100);
        };
        match live.shown_assistant().map(|front| front.assistant) {
            Some(Assistant::Claude) => live.topic(&self.known),
            Some(_) if live.runs.is_some() => live.topic(&self.known),
            Some(assistant) => {
                // Some tell what the talk is about when they say how it stands.
                let title = live
                    .session
                    .status()
                    .map(|report| plain(&report.title, 100));
                let title = title.filter(|title| !title.is_empty());
                title.unwrap_or_else(|| assistant.name().to_owned())
            }
            None => plain(&live.session.shell().running.unwrap_or_default(), 60),
        }
    }

    // Changes the person makes.

    fn save(&mut self) {
        self.learned.save();
        if self.layout != self.saved {
            self.saved = self.layout.clone();
            self.store.save(&self.saved);
        }
    }

    /// Does something to the layout and saves it.
    pub(crate) fn change<T>(&mut self, change: impl FnOnce(&mut Layout) -> T) -> T {
        let rules = |desk: &Self, id| (desk.keeps(id), desk.account(id).map(Path::to_owned));
        let before: Vec<_> = self.layout.sessions().map(|place| place.id).collect();
        let before: Vec<_> = (before.into_iter())
            .map(|id| (id, rules(self, id)))
            .collect();
        let done = change(&mut self.layout);
        self.save();
        // In another project, other rules hold.
        for (id, (kept, account)) in before {
            if self.layout.session(id).is_none() {
                continue;
            }
            if self.keeps(id) != kept {
                self.keep_or_forget(id);
            }
            if self.account(id) != account.as_deref() {
                self.tell_account(id);
            }
        }
        done
    }

    /// Opens a session in the folder of the focused one's project, or in its
    /// own folder if it has none.
    pub(crate) fn open_session(&mut self) -> u32 {
        let focused = self.layout.focused().and_then(|id| self.layout.session(id));
        let project = focused.and_then(|place| place.project);
        if let Some(project) = project {
            return self.open_in_project(project.0);
        }
        let folder = focused.map_or(self.home.clone(), |place| place.folder.clone());
        self.change(|layout| layout.open(&folder, None, None)).0
    }

    pub(crate) fn open_in_project(&mut self, project: u32) -> u32 {
        let project = ProjectId(project);
        let known = self.layout.project(project);
        let folder = known.map_or(self.home.clone(), |known| known.folder.clone());
        self.change(|layout| layout.open(&folder, Some(project), None))
            .0
    }

    pub(crate) fn open_in_folder(&mut self, folder: &str) -> u32 {
        let folder = nearest(Path::new(folder), &self.home);
        self.change(|layout| layout.open(&folder, None, None)).0
    }

    /// Opens a session that runs a command, for whoever started the program with
    /// one. It goes away when that went well.
    pub(crate) fn run_in_folder(&mut self, folder: &str, words: &[String], title: &str) -> u32 {
        let id = SessionId(self.open_in_folder(folder));
        if !title.is_empty() {
            self.change(|layout| layout.rename(id, title));
        }
        self.plans
            .insert(id, Typing::Once(line_of(words, self.tongue)));
        id.0
    }

    /// Opens a session beside the focused one, in the same folder.
    pub(crate) fn split(&mut self) -> u32 {
        let focused = self.layout.focused().and_then(|id| self.layout.session(id));
        let Some(place) = focused else {
            return self.open_session();
        };
        let (id, project, folder) = (place.id, place.project, place.folder.clone());
        self.change(|layout| layout.open(&folder, project, Some(id)))
            .0
    }

    /// Makes the folder of a session a project, with the session in it.
    pub(crate) fn make_project(&mut self, id: u32) {
        let id = SessionId(id);
        let Some(folder) = self.layout.session(id).map(|place| place.folder.clone()) else {
            return;
        };
        self.change(|layout| {
            let project = layout.add_project(&folder);
            layout.assign(id, project);
        });
    }

    /// Shows the session that waits longest. If that one shows already, the next.
    /// Says which one it is, or 0.
    /// Goes to the session that waits longest, or else to one where something ended
    /// that nobody has seen. Returns it, or 0.
    pub(crate) fn show_next_waiting(&mut self) -> u32 {
        let focused = self.layout.focused();
        let waiting = self.waiting().map(|(id, _)| id);
        let Some(id) = (waiting.chain(self.unread())).find(|id| Some(*id) != focused) else {
            return 0;
        };
        self.change(|layout| layout.show(id));
        id.0
    }

    /// Which session stands at a place in the sidebar, counted from 1, or 0.
    pub(crate) fn session_at(&self, place: usize) -> u32 {
        let mut sessions = self.layout.sessions();
        let found = place.checked_sub(1).and_then(|before| sessions.nth(before));
        found.map_or(0, |place| place.id.0)
    }

    pub(crate) fn set_apart(&mut self, id: u32, apart: bool) {
        self.change(|layout| {
            if apart {
                layout.open_apart(SessionId(id));
            } else {
                layout.bring_back(SessionId(id));
            }
        });
    }

    pub(crate) fn drop_down(&mut self) -> u32 {
        let home = self.home.clone();
        self.change(|layout| layout.drop_down(&home)).0
    }

    /// What was saved for the project of a session and for all projects.
    pub(crate) fn saved_texts(&self, session: u32) -> Vec<TextData> {
        let project = self.project_of(session);
        (self.layout.texts(project).map(|text| TextData {
            id: text.id,
            command: text.kind == TextKind::Command,
            text: text.text.clone(),
            project: text.project.map_or(0, |project| project.0),
        }))
        .collect()
    }

    fn project_of(&self, session: u32) -> Option<ProjectId> {
        (self.layout.session(SessionId(session))).and_then(|place| place.project)
    }

    /// Saves a text for all projects, or for the one of a session.
    pub(crate) fn keep_text(&mut self, text: &str, command: bool, session: u32) -> bool {
        let project = self.project_of(session);
        let kind = if command {
            TextKind::Command
        } else {
            TextKind::Message
        };
        self.change(|layout| layout.keep_text(kind, text, project))
    }

    pub(crate) fn forget_text(&mut self, id: u32) {
        self.change(|layout| layout.forget_text(id));
    }

    /// What a session ran last, or empty.
    pub(crate) fn last_command(&self, session: u32) -> String {
        let live = self.live.get(&SessionId(session));
        live.map(|live| live.command.clone()).unwrap_or_default()
    }

    /// One in a window of its own can be out of sight all the same.
    pub(crate) fn set_hidden(&mut self, id: u32) {
        self.hidden = (id != 0).then_some(SessionId(id));
    }

    fn is_in_sight(&self, id: SessionId) -> bool {
        let apart = self.layout.apart().contains(&id) && self.hidden != Some(id);
        apart || self.layout.shown().contains(&id)
    }

    // Closing.

    /// What closing a session would stop, in words. An idle Claude Code is not
    /// named, because it can go on later.
    pub(crate) fn stops(&self, id: u32) -> Vec<String> {
        self.live
            .get(&SessionId(id))
            .map_or_else(Vec::new, Live::stops)
    }

    /// What closing the window would stop.
    pub(crate) fn stops_all(&self) -> Vec<String> {
        self.stops_of(|live| !self.goes_on(live))
    }

    /// What ending all sessions would stop.
    pub(crate) fn stops_everything(&self) -> Vec<String> {
        self.stops_of(|_| true)
    }

    fn stops_of(&self, which: impl Fn(&Live) -> bool) -> Vec<String> {
        let all = self.layout.sessions();
        let live = all.filter_map(|place| self.live.get(&place.id));
        live.filter(|live| which(live))
            .flat_map(Live::stops)
            .collect()
    }

    /// Whether a session goes on when the window closes.
    fn goes_on(&self, live: &Live) -> bool {
        self.settings.keep_running && live.session.lasts() && live.session.ending().is_none()
    }

    /// Whether something that goes on without the window works now, so that the
    /// person wants to hear how it ends.
    pub(crate) fn works(&self) -> bool {
        self.live.values().any(|live| {
            let state = live.tracker.state();
            self.goes_on(live) && matches!(state, State::Working | State::NeedsYou)
        })
    }

    /// Closes a session and deletes what was saved of it. Until the window
    /// closes, it can still come back.
    pub(crate) fn close(&mut self, id: u32) {
        let id = SessionId(id);
        // What runs there now is what could go on.
        if let Some(live) = self.live.get_mut(&id) {
            live.look_at_programs(&self.home);
            self.look(id, true, &mut News::default());
        }
        if let Some(live) = self.live.remove(&id) {
            // What it still writes then is deleted at the next start.
            let _late = !live.session.finish(LAST_WORDS);
        }
        self.end_kept(id);
        let output = if self.keeps(id) {
            self.store.output(id, SystemTime::now())
        } else {
            None
        };
        let output = output.map_or_else(String::new, |kept| kept.before);
        let draft = Piece::ALL.map(|piece| self.store.piece(id, piece));
        self.store.forget_output(id);
        self.store.forget_account(id);
        for piece in Piece::ALL {
            self.store.keep_piece(id, piece, "");
        }
        if let Some(place) = self.change(|layout| layout.close(id)) {
            if self.closed.len() == MOST_CLOSED {
                self.closed.remove(0);
            }
            self.closed.push(Gone {
                place,
                output,
                draft,
            });
        }
    }

    /// Brings back the session that was closed last. Returns it, or 0.
    pub(crate) fn reopen(&mut self) -> u32 {
        let Some(gone) = self.closed.pop() else {
            return 0;
        };
        let id = self.change(|layout| layout.reopen(gone.place));
        // Saving may have been turned off meanwhile.
        if self.keeps(id) {
            self.store
                .put_output_back(id, &gone.output, SystemTime::now());
        }
        for (piece, text) in Piece::ALL.into_iter().zip(&gone.draft) {
            self.store.keep_piece(id, piece, text);
        }
        id.0
    }

    /// Lets a session that never worked start again. If it still runs, in
    /// another version perhaps, it ends.
    pub(crate) fn forget_run(&mut self, id: u32) {
        let id = SessionId(id);
        if let Some(live) = self.live.remove(&id) {
            let _late = !live.session.finish(LAST_WORDS);
        }
        self.end_kept(id);
    }

    /// Makes sure that nothing goes on without the window for this session.
    fn end_kept(&self, id: SessionId) {
        if let Some(keeping) = &self.keeping {
            end_lasting(&keeping.socket(id));
        }
    }

    /// Writes everything down and leaves all sessions, or ends them if they
    /// can't go on or `stop` says so. Nothing changes after this.
    pub(crate) fn quit(&mut self, stop: bool) {
        if self.over {
            return;
        }
        self.tick(true);
        self.over = true;
        self.watcher = None;
        self.calling = None;
        for live in self.live.values() {
            let leaves = !stop && self.goes_on(live);
            live.session.send(if leaves {
                Command::Leave
            } else {
                Command::Close
            });
        }
        let end = Instant::now() + ALL_LAST_WORDS;
        for live in self.live.values() {
            let left = end.saturating_duration_since(Instant::now());
            let _late = !live.session.finish(left);
        }
        self.live.clear();
        self.store.flush();
    }

    // What ran the last time.

    fn offer_of(&self, id: SessionId) -> Offer {
        let nothing = Offer {
            kind: OfferKind::None,
            text: String::new(),
        };
        let Some(place) = self.layout.session(id) else {
            return nothing;
        };
        if let Some(talk) = &place.talk {
            let file = name_of_saved(talk).and_then(|name| name.file());
            return if file.is_some() && talk.folder.is_dir() {
                Offer {
                    kind: OfferKind::Talk,
                    text: talk.topic.clone(),
                }
            } else {
                nothing
            };
        }
        let can_run = |line: &&String| {
            !line.is_empty() && !line.contains(char::is_control) && !term::has_hidden_controls(line)
        };
        place
            .running
            .as_ref()
            .filter(can_run)
            .map_or(nothing, |line| Offer {
                kind: OfferKind::Command,
                text: line.clone(),
            })
    }

    /// Sessions say what is being typed only if somebody wants to know.
    fn follow(&self) {
        for live in self.live.values() {
            live.session.send(Command::FollowTyping(self.follows()));
        }
    }

    fn follows(&self) -> bool {
        self.settings.has(Extra::Guide) || self.settings.has(Extra::Careful)
    }

    /// What to say to a beginner about a session.
    pub(crate) fn guide(
        &mut self,
        id: u32,
        typed: &str,
        more: bool,
        asked: &WishData,
        arabic: bool,
    ) -> GuideData {
        let id = SessionId(id);
        let danger = (asked.kind == WishKind::Command)
            .then(|| {
                let danger = |tongue| self.danger_of(id, &asked.text, tongue, in_words(arabic));
                // On Windows, Claude Code writes for Bash as well as for PowerShell.
                let other = (self.tongue != Tongue::Bash).then_some(Tongue::Bash);
                danger(self.tongue).or_else(|| danger(other?))
            })
            .flatten();
        let tasks = (self.settings.has(Extra::Tasks)).then(|| self.keys_of(ActKind::Palette));
        let Some(live) = self
            .live
            .get_mut(&id)
            .filter(|_| self.settings.has(Extra::Guide))
        else {
            return GuideData::default();
        };
        let shell = live.session.shell();
        let room = self.home.join(explain::lessons::FOLDER);
        let lesson = (shell.folder.as_ref())
            .filter(|folder| folder.starts_with(&room))
            .map(|_| {
                let asks = self.settings.has(Extra::Careful);
                let place = self.learned.place(PRACTICE);
                explain::lessons::words(place, asks, self.tongue, in_words(arabic))
            });
        let running = shell.running.is_some();
        let front = running.then(|| live.session.foreground()).flatten();
        let facts = crate::guide::Facts {
            shell: &shell,
            typed,
            more,
            hides: running && live.session.hides_typing(),
            front: front.as_ref().map(|front| front.name.as_str()),
            runs_for: live.session.runs_for(),
            outcome: live.outcome.as_ref(),
            tasks: tasks.as_deref(),
            ai: (front.as_ref())
                .and_then(|front| front.assistant.filter(|one| is_read(*one)))
                .map(|assistant| crate::guide::Ai {
                    assistant,
                    asked,
                    danger: danger.map(|(_, _, title, about)| (title, about)),
                    rests: live.tracker.state() != State::Working,
                    asks: live.tracker.state() == State::NeedsYou,
                    at_home: shell.folder.as_ref() == Some(&self.home),
                }),
            lesson: lesson.as_deref(),
            wants_claude: self.settings.beginning == Beginning::Claude,
            language: in_words(arabic),
            tongue: self.tongue,
        };
        let guide = guide(&facts, &self.learned);
        // Seen once, however long it stands there.
        if guide.name != live.guided {
            if let Some(name) = &guide.name {
                self.learned.seen(name);
            }
            live.guided = guide.name;
        }
        guide.data
    }

    pub(crate) fn forget_learned(&mut self) {
        self.learned.forget();
        self.learned.save();
    }

    /// Whether what stands at the prompt can't be undone.
    pub(crate) fn hold(&self, id: u32, arabic: bool) -> HeldCommand {
        self.held(SessionId(id), in_words(arabic))
            .unwrap_or_default()
    }

    /// The same for a line that is written somewhere else and is to run there.
    pub(crate) fn hold_line(&self, id: u32, line: &str, arabic: bool) -> HeldCommand {
        // With hidden signs it only stands there, and doesn't run.
        if term::has_hidden_controls(line) {
            return HeldCommand::default();
        }
        let line = line.to_owned();
        self.held_line(SessionId(id), line, in_words(arabic))
            .unwrap_or_default()
    }

    fn held(&self, id: SessionId, language: explain::Language) -> Option<HeldCommand> {
        let live = self
            .live
            .get(&id)
            .filter(|_| self.settings.has(Extra::Careful))?;
        let line = live.session.look_at_the_end(TO_READ)?.typed?.text;
        self.held_line(id, line, language)
    }

    fn held_line(
        &self,
        id: SessionId,
        line: String,
        language: explain::Language,
    ) -> Option<HeldCommand> {
        let live = self
            .live
            .get(&id)
            .filter(|_| self.settings.has(Extra::Careful))?;
        if !live.session.shell().at_prompt {
            return None;
        }
        let (grave, safer, title, about) = self.danger_of(id, &line, self.tongue, language)?;
        // The bin takes one line, and is a program of its own.
        let safer = safer.filter(|line| !line.contains('\n') && is_installed("gio"));
        Some(HeldCommand {
            held: true,
            grave,
            line,
            title,
            about,
            safer: safer.unwrap_or_default(),
        })
    }

    /// Whether a line in a session can't be undone: if it could break the
    /// computer, the same line with the bin, what it does and what to know.
    fn danger_of(
        &self,
        id: SessionId,
        line: &str,
        tongue: Tongue,
        language: explain::Language,
    ) -> Option<(bool, Option<String>, String, String)> {
        use explain::danger::{DangerKind, danger_in, say};
        let shell = self.live.get(&id)?.session.shell();
        let folder = shell.folder.unwrap_or_else(|| self.home.clone());
        let end = Instant::now() + LONGEST;
        let around = explain::around::Around {
            folder: &folder,
            home: &self.home,
            is_folder: &|path| !term::leads_away(path) && path.is_dir(),
            length: &|path| {
                if term::leads_away(path) {
                    return None;
                }
                let about = path.metadata().ok()?;
                about.is_file().then_some(about.len())
            },
            stands_for: &|path| {
                let found = (Instant::now() < end).then(|| paths(path, true)).flatten();
                found.unwrap_or_default()
            },
        };
        let warning = danger_in(line, tongue, &around)?;
        let deletes = (warning.dangers.iter()).find(|danger| danger.kind == DangerKind::Deletes);
        let amount = deletes
            .filter(|danger| !danger.unsure)
            .and_then(|danger| amount(&danger.files));
        let (title, about) = say(&warning, amount, language);
        Some((warning.is_grave(), warning.safer, title, about))
    }

    /// Puts a line at the prompt in place of what stands there.
    pub(crate) fn put_instead(&self, id: u32, line: &str) {
        let Some(live) = self.live.get(&SessionId(id)) else {
            return;
        };
        if live.session.shell().at_prompt && !line.contains(char::is_control) {
            let clears: &[u8] = match self.tongue {
                // To the end, and everything before it away.
                Tongue::Bash => b"\x05\x15",
                // Our script gives this meaning to the key F24.
                Tongue::PowerShell => b"\x1b[135;0;0;1;0;1_\x1b[135;0;0;0;0;1_",
            };
            live.session.send(Command::Input(clears.to_vec()));
            live.session.send(Command::Paste(line.to_owned()));
        }
    }

    pub(crate) fn is_first(&self) -> bool {
        self.first && self.settings.beginning == Beginning::Unasked
    }

    pub(crate) fn beginning(&self) -> String {
        self.settings.beginning.name().to_owned()
    }

    pub(crate) fn has_claude(&self) -> bool {
        let path = std::env::var_os("PATH").unwrap_or_default();
        find_program(&self.home, &path).is_some()
    }

    pub(crate) fn is_at_home(&self, id: u32) -> bool {
        let live = self.live.get(&SessionId(id));
        let folder = live.and_then(|live| live.session.shell().folder);
        folder.as_ref() == Some(&self.home)
    }

    pub(crate) fn make_folder(&self, name: &str) -> String {
        let folder = self.home.join(name);
        let inside = folder.parent() == Some(&self.home) && !name.is_empty();
        // One that is there already is as good.
        let made = inside && (folder.is_dir() || std::fs::create_dir(&folder).is_ok());
        if !made {
            return String::new();
        }
        folder.to_string_lossy().into_owned()
    }

    /// Puts the practice files into their folder, and begins with the first lesson.
    pub(crate) fn begin_practice(&mut self, arabic: bool) -> String {
        let room = self.home.join(explain::lessons::FOLDER);
        if explain::lessons::prepare(&room, in_words(arabic)).is_err() {
            return String::new();
        }
        // The lessons speak through the guide.
        if !self.settings.has(Extra::Guide) {
            self.change_file(|text| settings::change(text, Extra::Guide.name(), "true"));
        }
        self.learned.put(PRACTICE, 0);
        room.to_string_lossy().into_owned()
    }

    pub(crate) fn tasks(&self, wanted: &str, arabic: bool) -> Vec<TaskData> {
        if !self.settings.has(Extra::Tasks) {
            return Vec::new();
        }
        // A game is called pacman, too, so it comes last.
        let source = if is_installed("apt") {
            Source::Apt
        } else if is_installed("dnf") {
            Source::Dnf
        } else if is_installed("pacman") {
            Source::Pacman
        } else {
            Source::Apt
        };
        chores(wanted, in_words(arabic), self.tongue, source)
    }

    /// Takes the answer to the first question.
    pub(crate) fn begin(&mut self, answer: &str) -> bool {
        let answers = [Beginning::Claude, Beginning::Learn, Beginning::Known];
        let Some(answer) = answers.into_iter().find(|one| one.name() == answer) else {
            return false;
        };
        self.first = false;
        self.change_file(|text| {
            let text = settings::change(text, "beginning", &format!("\"{}\"", answer.name()));
            (answer.extras().iter()).try_fold(text?, |text, extra| {
                settings::change(&text, extra.name(), "true")
            })
        })
    }

    /// What ran in a session the last time and could go on.
    pub(crate) fn offer(&self, id: u32) -> Offer {
        let id = SessionId(id);
        let fix = self.live.get(&id).and_then(|live| live.fix.as_ref());
        if let Some(fix) = fix.filter(|_| self.settings.has(Extra::Fixes)) {
            return Offer {
                kind: match fix.kind {
                    FixKind::Meant => OfferKind::Meant,
                    FixKind::Upstream => OfferKind::Upstream,
                    FixKind::Port => OfferKind::Port,
                    FixKind::Package => OfferKind::Package,
                },
                text: fix.line.clone(),
            };
        }
        if self.live.get(&id).is_some_and(Live::can_offer) {
            self.offer_of(id)
        } else {
            self.offer_of(SessionId(0))
        }
    }

    /// Lets it go on: types its line as soon as the shell waits for one. What
    /// could help after a mistake is only put there.
    pub(crate) fn accept(&mut self, id: u32) {
        let id = SessionId(id);
        if let Some(live) = self.live.get_mut(&id)
            && let Some(fix) = live.fix.take()
        {
            live.line = Some(Typing::Put(fix.line));
            return;
        }
        let line = self.line_of(id);
        if let Some(live) = self.live.get_mut(&id).filter(|live| live.can_offer()) {
            live.offers = false;
            live.line = line.map(Typing::Run);
        }
    }

    /// Who reads what is typed at a prompt.
    fn reader(&self) -> Shell {
        match self.tongue {
            Tongue::Bash => Shell::Bash,
            Tongue::PowerShell => Shell::PowerShell,
        }
    }

    /// What would let a session go on.
    fn line_of(&self, id: SessionId) -> Option<String> {
        let place = self.layout.session(id)?;
        match &place.talk {
            Some(known) => go_on_line(
                &name_of_saved(known)?,
                &self.home,
                &known.folder,
                &nearest(&place.folder, &self.home),
                self.reader(),
            ),
            None => place.running.clone(),
        }
    }

    /// Puts the offer away.
    pub(crate) fn dismiss(&mut self, id: u32) {
        if let Some(live) = self.live.get_mut(&SessionId(id)) {
            if live.fix.take().is_some() {
                return;
            }
            live.offers = false;
        }
    }

    // What was said and run at any time.

    pub(crate) fn search(&self, text: &str, most: u32, folder: &str) {
        if let Some(library) = &self.library {
            library.search(Sought {
                text: text.to_owned(),
                most: most as usize,
                folder: folder.into(),
            });
        }
    }

    pub(crate) fn chose(&mut self, name: &str) {
        self.chosen.chose(name, now());
    }

    pub(crate) fn often_chosen(&self) -> Vec<ChosenData> {
        self.chosen.list(now())
    }

    /// Opens a session where the focused one is, with Claude Code in it. The
    /// words wait there and are not sent.
    pub(crate) fn start_claude(&mut self, words: &str) -> u32 {
        let id = self.open_session();
        (self.plans).insert(SessionId(id), Typing::Run("claude".to_owned()));
        self.keep_draft(id, words);
        id
    }

    pub(crate) fn end_search(&self) {
        if let Some(library) = &self.library {
            library.rest();
        }
    }

    pub(crate) fn clear_library(&mut self) {
        self.chosen.forget();
        if let Some(library) = &self.library {
            library.clear();
        }
    }

    pub(crate) fn found_fd(&self) -> i32 {
        let wake = self.library.as_ref().map(Library::wake);
        wake.unwrap_or(-1)
    }

    pub(crate) fn run_line(&self, session: u32, line: &str) -> bool {
        let Some(live) = self.live.get(&SessionId(session)) else {
            return false;
        };
        if term::has_hidden_controls(line) || !live.session.shell().at_prompt {
            live.session.send(Command::Paste(line.to_owned()));
            return false;
        }
        live.session.send(Command::PasteAnyway(line.to_owned()));
        live.session.send(Command::Input(b"\r".to_vec()));
        true
    }

    pub(crate) fn put_line(&self, session: u32, line: &str) {
        if let Some(live) = self.live.get(&SessionId(session)) {
            live.session.send(Command::Paste(line.to_owned()));
        }
    }

    pub(crate) fn guess(&self, session: u32, line: &str) {
        let place = self.layout.session(SessionId(session));
        if let (Some(library), Some(place)) = (&self.library, place) {
            library.guess(Typed {
                session,
                line: line.to_owned(),
                folder: place.folder.clone(),
            });
        }
    }

    pub(crate) fn guess_fd(&self) -> i32 {
        let library = self.library.as_ref();
        library.map_or(-1, Library::guess_wake)
    }

    pub(crate) fn take_guesses(&mut self) -> GuessesData {
        let taken = self.library.as_mut().and_then(Library::take_guesses);
        taken.map_or_else(GuessesData::default, |(typed, guesses)| GuessesData {
            fresh: true,
            session: typed.session,
            line: typed.line,
            guesses: (guesses.into_iter())
                .map(|guess| GuessData {
                    line: guess.line,
                    shown: guess.shown,
                    is_file: guess.is_file,
                })
                .collect(),
        })
    }

    pub(crate) fn take_found(&mut self) -> FoundData {
        let Some(found) = self.library.as_mut().and_then(Library::take_found) else {
            return FoundData::default();
        };
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let many = |many: usize| u32::try_from(many).unwrap_or(u32::MAX);
        let named = found.talks.into_iter();
        let named = named.filter_map(|talk| Some((name_of_source(&talk.source)?, talk)));
        let talks = named.map(|(name, talk)| TalkData {
            session: self.where_it_runs(&name).map_or(0, |id| id.0),
            is_call: talk.is_call,
            name: data_of(&name),
            folder: text(&talk.folder),
            title: spans(&talk.title.text, &talk.title.marks),
            line: spans(&talk.line.text, &talk.line.marks),
            at: talk.at,
        });
        let talks = talks.collect();
        let commands = found.commands.into_iter().map(|found| RanData {
            spans: spans(&found.ran.line, &found.marks),
            line: found.ran.line,
            folder: found.ran.folder.as_deref().map(text).unwrap_or_default(),
            at: found.ran.at,
            failed: found.ran.code.is_some_and(|code| code != 0),
            ended: found.ran.code.is_some(),
            code: found.ran.code.unwrap_or_default(),
            took: found.ran.took,
        });
        let files = found.files.into_iter().map(|file| FileData {
            spans: spans(&file.path, &file.marks),
            path: file.path,
        });
        FoundData {
            fresh: true,
            text: found.text,
            talks,
            commands: commands.collect(),
            files: files.collect(),
            root: text(&found.root),
            talks_many: many(found.talks_many),
            commands_many: many(found.commands_many),
            files_many: many(found.files_many),
            learning: found.learning,
        }
    }

    /// The session that runs a conversation, or offers to go on with it.
    fn where_it_runs(&self, name: &Name) -> Option<SessionId> {
        let mut places = self.layout.sessions();
        let is_it = |place: &&Place| {
            let known = place.talk.as_ref().and_then(name_of_saved);
            known.as_ref() == Some(name)
        };
        places.find(is_it).map(|place| place.id)
    }

    /// Goes on with a conversation in a new session, or shows it where it runs.
    /// Returns the session, or 0 for one that can't be named safely.
    pub(crate) fn resume(&mut self, name: &TalkName, folder: &str) -> u32 {
        let Some(name) = name_of(name) else {
            return 0;
        };
        let folder = Path::new(folder);
        if let Some(id) = self.where_it_runs(&name) {
            self.change(|layout| layout.show(id));
            if self.live.contains_key(&id) {
                // Nothing happens when it runs already.
                self.accept(id.0);
            } else {
                let line = self.line_of(id);
                self.plans.extend(line.map(|line| (id, Typing::Run(line))));
            }
            return id.0;
        }
        let here = nearest(folder, &self.home);
        // Nobody knows where some began.
        let folder = if folder.as_os_str().is_empty() {
            &here
        } else {
            folder
        };
        let line = go_on_line(&name, &self.home, folder, &here, self.reader());
        let id = self.change(|layout| layout.open(&here, None, None));
        self.plans.extend(line.map(|line| (id, Typing::Run(line))));
        id.0
    }

    /// Opens a session in which a call can go on. The person presses Enter.
    pub(crate) fn go_on(&mut self, name: &TalkName, folder: &str, instead: &str) -> u32 {
        let folder = Path::new(folder);
        let here = if folder.is_dir() {
            folder.to_owned()
        } else {
            nearest(Path::new(instead), &self.home)
        };
        let line = name_of(name)
            .and_then(|name| go_on_line(&name, &self.home, &here, &here, self.reader()));
        let Some(line) = line else {
            return 0;
        };
        let id = self.change(|layout| layout.open(&here, None, None));
        self.plans.insert(id, Typing::Put(line));
        id.0
    }

    /// Puts a command at the prompt of a session, or of the focused one with 0.
    /// When that one is busy, a new one gets it. Returns the session.
    pub(crate) fn put_command(&mut self, id: u32, line: &str) -> u32 {
        let asked = (id != 0).then_some(SessionId(id));
        let wanted = asked.or_else(|| self.layout.focused());
        let live = wanted.and_then(|id| Some((id, self.live.get(&id)?)));
        if let Some((id, live)) = live
            && live.session.shell().at_prompt
            && live.line.is_none()
        {
            live.session.send(Command::Paste(line.to_owned()));
            return id.0;
        }
        let id = self.open_session();
        self.plans.insert(SessionId(id), Typing::Put(line.into()));
        id
    }

    // What programs in a session ask for.

    /// The session a process runs in, or 0.
    pub(crate) fn session_of(&self, process: u32) -> u32 {
        let mut live = self.live.iter();
        live.find(|(_, live)| live.session.holds(process))
            .map_or(0, |(id, _)| id.0)
    }

    /// Opens a session that the person doesn't see yet. The line waits at its
    /// prompt. Returns 0 when that was asked for too often.
    pub(crate) fn open_behind(&mut self, from: u32, folder: &str, line: &str) -> u32 {
        self.opened.retain(|at| at.elapsed() < BETWEEN_CROWDS);
        if self.opened.len() >= MOST_BEHIND {
            return 0;
        }
        self.opened.push(Instant::now());
        // What the person can't see must not be in it, nor anything like Enter.
        let is_plain = |letter: &char| {
            !letter.is_control() && !term::has_hidden_controls(letter.encode_utf8(&mut [0; 4]))
        };
        let line: String = line.trim().chars().filter(is_plain).collect();
        let (folder, from) = (Path::new(folder), SessionId(from));
        let id = self.change(|layout| layout.open_behind(folder, from));
        if !line.is_empty() {
            self.plans.insert(id, Typing::Put(line));
        }
        id.0
    }

    /// The name of a file that a program wants to show, fit to be shown. Empty
    /// when that was asked for too often.
    pub(crate) fn offer_page(&mut self, file: &str) -> String {
        self.offered.retain(|at| at.elapsed() < BETWEEN_CROWDS);
        if self.offered.len() >= MOST_BEHIND {
            return String::new();
        }
        self.offered.push(Instant::now());
        plain(file, 200)
    }

    /// What a program says to the person, fit to be shown. Empty when it said
    /// something just now.
    pub(crate) fn hear(&mut self, id: u32, words: &str) -> String {
        let Some(live) = self.live.get_mut(&SessionId(id)) else {
            return String::new();
        };
        if (live.message_at).is_some_and(|at| at.elapsed() < BETWEEN_MESSAGES) {
            return String::new();
        }
        live.message_at = Some(Instant::now());
        plain(words, 200)
    }

    /// The conversation that is held in a session, or was the last one there.
    pub(crate) fn conversation(&self, id: u32) -> ConversationData {
        let id = SessionId(id);
        let live = self.live.get(&id).and_then(|live| live.talk.as_ref());
        let saved = || self.layout.session(id)?.talk.as_ref();
        let talk = live.or_else(saved);
        let named = talk.and_then(|talk| Some((name_of_saved(talk)?, talk)));
        named.map_or_else(ConversationData::default, |(name, talk)| ConversationData {
            known: true,
            name: data_of(&name),
            folder: talk.folder.to_string_lossy().into_owned(),
        })
    }

    // Messages to Claude.

    pub(crate) fn may_send(&self, id: u32) -> MaySend {
        let live = self.live.get(&SessionId(id));
        live.map_or(MaySend::Nobody, Live::may_send)
    }

    /// Begins to type a message for Claude, with its pictures. Returns whether
    /// it may.
    pub(crate) fn send_message(&mut self, id: u32, text: &str) -> bool {
        let pictures = self.pictures(id);
        let Some(live) = self.live.get_mut(&SessionId(id)) else {
            return false;
        };
        if live.may_send() != MaySend::Yes {
            return false;
        }
        live.message =
            (live.taker()).and_then(|taker| Message::new(taker, text, pictures, Instant::now()));
        live.message.is_some()
    }

    /// The path of a picture as the AI in a session takes it when it is pasted.
    pub(crate) fn pasted_path(&self, id: u32, path: &str) -> String {
        let live = self.live.get(&SessionId(id));
        let taker = live.and_then(Live::taker).unwrap_or(Assistant::Claude);
        pasted_path(taker, path)
    }

    /// Types on, if Claude is still at rest and what was typed is in its box.
    pub(crate) fn go_on_sending(&mut self, id: u32) -> Sending {
        let ended = Sending {
            state: SendingState::Ended,
            done: 0,
            all: 0,
        };
        let Some(live) = self.live.get_mut(&SessionId(id)) else {
            return ended;
        };
        let may = live.may_send();
        let Some(message) = &mut live.message else {
            return ended;
        };
        let next = match may {
            // The screen is looked at last, right before anything is typed.
            MaySend::Yes => match live.session.look_at_the_end(A_LOOK) {
                Some(shown) => message.step(&shown, Instant::now()),
                None => Next::Wait,
            },
            MaySend::Nobody => Next::Stop(Why::Ended),
            _ => Next::Stop(Why::StateChanged),
        };
        let state = match next {
            Next::Wait => SendingState::Typing,
            Next::Type(text) => {
                live.session.send(Command::Input(text.into()));
                SendingState::Typing
            }
            Next::Enter => {
                live.session.send(Command::Input(b"\r".into()));
                SendingState::Sent
            }
            Next::Stop(Why::StateChanged) => SendingState::StateChanged,
            Next::Stop(Why::NotShown) => SendingState::NotShown,
            Next::Stop(Why::NoPicture) => SendingState::NoPicture,
            Next::Stop(Why::HeldText) => SendingState::HeldText,
            Next::Stop(Why::Ended) => SendingState::Ended,
        };
        let (done, all) = message.progress();
        if state != SendingState::Typing {
            live.message = None;
        }
        Sending {
            state,
            done: u32::try_from(done).unwrap_or(u32::MAX),
            all: u32::try_from(all).unwrap_or(u32::MAX),
        }
    }

    pub(crate) fn stop_sending(&mut self, id: u32) {
        if let Some(live) = self.live.get_mut(&SessionId(id)) {
            live.message = None;
        }
    }

    /// Whether a message that was typed is still in Claude's box.
    pub(crate) fn find_message(&self, id: u32, text: &str) -> InTheBox {
        let live = self.live.get(&SessionId(id));
        let found = live.and_then(|live| {
            let (taker, shown) = (live.taker()?, live.session.look(A_LOOK)?);
            Seen::find(&shown, taker).holds(text)
        });
        match found {
            None => InTheBox::Unknown,
            Some(true) => InTheBox::Yes,
            Some(false) => InTheBox::No,
        }
    }

    pub(crate) fn draft(&self, id: u32) -> String {
        self.store.draft(SessionId(id))
    }

    pub(crate) fn keep_draft(&self, id: u32, text: &str) {
        self.store.keep_draft(SessionId(id), text);
    }

    /// The files of the pictures that go with it, those that are still there.
    pub(crate) fn pictures(&self, id: u32) -> Vec<String> {
        let kept = self.store.piece(SessionId(id), Piece::Pictures);
        let there = kept.lines().filter(|path| Path::new(path).is_file());
        there.map(str::to_owned).collect()
    }

    pub(crate) fn keep_pictures(&self, id: u32, pictures: &[String]) {
        let text = pictures.join("\n");
        self.store.keep_piece(SessionId(id), Piece::Pictures, &text);
    }

    /// The notes on changes that are not in the message yet, as they were kept.
    pub(crate) fn notes(&self, id: u32) -> String {
        self.store.piece(SessionId(id), Piece::Notes)
    }

    pub(crate) fn keep_notes(&self, id: u32, notes: &str) {
        self.store.keep_piece(SessionId(id), Piece::Notes, notes);
    }

    /// An empty file for a new picture, or nothing when there can be none.
    pub(crate) fn new_picture(&self) -> String {
        let file = self.store.new_picture(SystemTime::now());
        file.map_or_else(|_| String::new(), |file| file.display().to_string())
    }

    // Accounts of Claude Code.

    /// Says which conversations run, and takes what is known by now. Returns
    /// whether that has changed.
    fn watch(&mut self) -> bool {
        let Some(watcher) = &self.watcher else {
            return false;
        };
        let shown = self.settings.claude_limits;
        let mut known = watcher.known();
        for live in self.live.values_mut() {
            let found = live
                .runs
                .as_ref()
                .and_then(|runs| known.runs.get(&runs.process));
            if let Some(found) = found {
                live.found.clone_from(found);
            }
        }
        let live = self.live.values().filter(|live| live.shows_talk());
        let mut talks: Vec<Name> = live.filter_map(Live::talk).collect();
        talks.sort_unstable();
        talks.dedup();
        let resting = self.layout.sessions();
        let resting = resting.filter_map(|place| name_of_saved(place.talk.as_ref()?));
        let mut resting: Vec<Name> = resting.filter(|talk| !talks.contains(talk)).collect();
        resting.sort_unstable();
        resting.dedup();
        known.full.retain(|talk, _| shown && talks.contains(talk));
        known.first.retain(|talk, _| talks.contains(talk));
        known.titles.retain(|talk, _| talks.contains(talk));
        (known.latest).retain(|talk, _| talks.contains(talk) || resting.contains(talk));
        let runs = self.live.values().filter(|live| live.back);
        let mut runs: Vec<Runs> = runs.filter_map(|live| live.runs.clone()).collect();
        runs.sort_unstable_by_key(|one| one.process);
        watcher.watch(Watched {
            runs,
            talks,
            resting,
            asks: shown,
        });
        let changed = known != self.known;
        self.known = known;
        changed
    }

    /// Says whose limits are wanted, and takes what is known by now. Returns whether
    /// that has changed.
    fn measure(&mut self) -> bool {
        let Some(meters) = &self.meters else {
            return false;
        };
        let mut wanted = Vec::new();
        if self.settings.claude_limits {
            let run = self.live.values().filter_map(Live::account);
            wanted.extend(run.map(|(assistant, home)| (assistant, home.to_owned())));
            // It is called more often than it runs here, and only its records are read.
            let usual = talks::usual_home(Assistant::Codex, &self.home);
            wanted.extend(usual.map(|home| (Assistant::Codex, home)));
            wanted.sort_unstable();
            wanted.dedup();
        }
        meters.watch(&wanted);
        let mut limits = meters.known();
        limits.retain(|account, _| wanted.contains(account));
        let changed = limits != self.limits;
        self.limits = limits;
        changed
    }

    /// Says whether calls are to be looked for, and takes what is known by now.
    /// Returns whether that has changed.
    fn look_for_calls(&mut self) -> bool {
        let Some(calling) = &self.calling else {
            return false;
        };
        let runs = self.live.values().any(|live| live.assistant.is_some());
        calling.watch(self.settings.calls, runs);
        let calls = match self.settings.calls {
            true => calling.known(),
            false => Arc::default(),
        };
        let changed = calls != self.calls;
        if let Some(library) = &self.library
            && calls.called != self.calls.called
        {
            // They would push closed chats out of the newest.
            library.know_calls(calls.called.iter().map(source_of).collect());
        }
        self.calls = calls;
        changed
    }

    /// The person wants to know the limits as they are now.
    pub(crate) fn refresh_limits(&self) {
        if let Some(meters) = &self.meters {
            meters.refresh();
        }
    }

    /// The accounts there are now.
    pub(crate) fn accounts(&mut self) -> Vec<String> {
        self.accounts = accounts(&self.home);
        let accounts = self.accounts.iter();
        accounts
            .map(|account| account.to_string_lossy().into_owned())
            .collect()
    }

    /// Chooses the account that the sessions of a project use. An empty one
    /// leaves it to the shell.
    pub(crate) fn set_account(&mut self, project: u32, account: &str) {
        let account = (!account.is_empty()).then(|| PathBuf::from(account));
        self.change(|layout| layout.set_account(ProjectId(project), account));
    }

    fn account(&self, id: SessionId) -> Option<&Path> {
        let project = self.layout.session(id)?.project?;
        self.layout.project(project)?.account.as_deref()
    }

    fn tell_account(&self, id: SessionId) {
        let told = self.store.tell_account(id, self.account(id));
        if let Some(live) = self.live.get(&id).filter(|_| told.is_some()) {
            live.session.account_changed();
        }
    }

    /// What tells a new shell its account.
    fn variables(&self, id: SessionId) -> Vec<(OsString, Option<OsString>)> {
        let account = self.account(id);
        let file = self.store.tell_account(id, account);
        // Only our scripts for Bash and PowerShell know the file.
        let has_script = |word: &OsString| word == "--rcfile" || word == "-NoExit";
        let reads = file.is_some() && self.shell.iter().any(has_script);
        let follows = (self.tongue == Tongue::PowerShell && self.follows()).then(|| "1".into());
        let mut variables = vec![
            ("SEAGLASS_ACCOUNT".into(), file.map(OsString::from)),
            ("SEAGLASS_FOLLOWS".into(), follows),
        ];
        if let Some(account) = account.filter(|_| !reads) {
            // Claude Code finds its usual folder only when nothing is set.
            let named = account != self.home.join(".claude");
            let value = named.then(|| account.as_os_str().to_owned());
            variables.push(("CLAUDE_CONFIG_DIR".into(), value));
        }
        variables
    }

    // What is saved of the output.

    fn keeps(&self, id: SessionId) -> bool {
        let project = self.layout.session(id).and_then(|place| place.project);
        let project = project.and_then(|project| self.layout.project(project));
        self.settings.keep_output && project.is_none_or(|project| project.keeps)
    }

    /// Turns the saving of a project's output on or off. Off deletes what there
    /// is.
    pub(crate) fn set_keeps(&mut self, project: u32, keeps: bool) {
        let project = ProjectId(project);
        self.change(|layout| layout.set_keeps(project, keeps));
    }

    pub(crate) fn set_folded(&mut self, project: u32, folded: bool) {
        let project = (project > 0).then_some(ProjectId(project));
        self.change(|layout| layout.set_folded(project, folded));
    }

    pub(crate) fn set_colour(&mut self, project: u32, colour: u8) {
        self.change(|layout| layout.set_colour(ProjectId(project), colour));
    }

    fn keep_or_forget(&mut self, id: SessionId) {
        let keeps = self.keeps(id);
        let live = self.live.get(&id);
        if keeps {
            let kept = self.store.output(id, SystemTime::now());
            if let (Some(live), Some(kept)) = (live, kept) {
                let (file, older) = (kept.file, kept.older);
                live.session.send(Command::Keep(Some(Keep { file, older })));
            }
            return;
        }
        if let Some(live) = live {
            live.session.send(Command::Keep(None));
        }
        self.store.forget_output(id);
    }
}

impl Live {
    /// Whether it still asks after some time, and nobody has looked. True only once
    /// for each question.
    fn asks_again(&mut self, seen: bool, after: Duration) -> bool {
        if self.tracker.state() != State::NeedsYou {
            self.asks = Asks::Nothing;
        } else if self.asks == Asks::Nothing || (seen && self.asks != Asks::Known) {
            // Whoever looks and goes away again is told once, too.
            self.asks = if seen {
                Asks::Nothing
            } else {
                Asks::Unseen(Instant::now())
            };
        } else if let Asks::Unseen(since) = self.asks
            && since.elapsed() >= after
        {
            self.asks = Asks::Known;
            return true;
        }
        false
    }

    /// Follows whether the person looks at it, and what they missed.
    fn notice_the_person(&mut self, seen: bool, longer: Duration) {
        if !seen {
            if self.left.is_none() {
                self.away = None;
                self.happened = None;
                let file = self.talk.as_ref().and_then(name_of_saved);
                let file = file.and_then(|name| name.file());
                let size = file.and_then(|file| Some(std::fs::metadata(file).ok()?.len()));
                self.left = Some(Left {
                    at: Instant::now(),
                    size: size.unwrap_or_default(),
                });
            }
            return;
        }
        let Some(left) = self.left.take() else {
            return;
        };
        let away = left.at.elapsed() + longer;
        let happened = self.happened.take().filter(|_| away >= AWAY);
        self.away = happened.map(|happened| Away {
            minutes: u32::try_from(away.as_secs() / 60).unwrap_or(u32::MAX),
            happened,
            begin: left.size,
        });
    }

    /// `home` is the person's own folder.
    fn look_at_programs(&mut self, home: &Path) {
        self.front = self.session.foreground();
        self.busy = !self.session.shell().marked && !self.session.programs().is_empty();
        let front = self.front.as_ref();
        let front = front.and_then(|front| Some((front.assistant?, front.process)));
        self.assistant = front.map(|(assistant, process)| {
            let known = self.assistant.take();
            let known = known.filter(|known| known.process == process);
            let mut front = known.unwrap_or(Front {
                process,
                assistant,
                profile: None,
                speaks: false,
            });
            front.profile = front.profile.or_else(|| assistant.profile(process));
            front
        });
        let other = front.filter(|(one, _)| *one != Assistant::Claude && is_read(*one));
        let process = other.map(|(_, process)| process);
        if self.runs.as_ref().map(|known| known.process) != process {
            // One that was put aside with Ctrl+Z comes back as it was, and not with
            // what it was started with.
            let aside = self
                .aside
                .take_if(|(known, _)| Some(known.process) == process);
            let left = self.runs.take().map(|runs| {
                let before = self.found.as_ref().map(|name| name.id.clone());
                let runs = Runs {
                    told: None,
                    before,
                    worked: None,
                    ..runs
                };
                (runs, self.found.take())
            });
            self.aside = left.or(self.aside.take());
            (self.runs, self.found) = aside.map_or((None, None), |(runs, name)| (Some(runs), name));
        }
        self.runs = other.and_then(|(assistant, process)| self.runs_in(assistant, process, home));
        let process = front
            .filter(|(assistant, _)| *assistant == Assistant::Claude)
            .map(|(_, process)| process);
        self.claude = process.map(|process| {
            let known = self.claude.take().filter(|known| known.process == process);
            let (account, before) =
                known.map_or((None, None), |known| (known.account, known.running));
            let account = account.or_else(|| claude::account(process));
            let running = (account.as_ref()).and_then(|account| claude::running(account, process));
            Claude {
                process,
                account,
                // It can't be read while Claude Code is writing it.
                running: running.or(before),
            }
        });
    }

    /// What there is to know about Codex or Antigravity, to find its conversation by.
    fn runs_in(&mut self, assistant: Assistant, process: u32, home: &Path) -> Option<Runs> {
        let known = self.runs.take().filter(|known| known.process == process);
        let mut runs = match known {
            Some(known) => known,
            None => {
                self.found = went_on_with(assistant, process, home);
                Runs {
                    process,
                    assistant,
                    home: home_of(assistant, process, home)?,
                    folder: processes::folder(process),
                    told: self.found.as_ref().map(|name| name.id.clone()),
                    before: None,
                    worked: None,
                    title: String::new(),
                }
            }
        };
        // Another one may have said it, which ran here before.
        let began = processes::started(process).unwrap_or(i64::MAX);
        runs.worked = self.session.worked().filter(|at| seconds_of(*at) >= began);
        runs.title = if assistant == Assistant::Codex {
            plain(without_signs(&self.session.title()), LONGEST_TITLE)
        } else {
            let report = self.session.status();
            report.map_or_else(String::new, |report| plain(&report.title, 100))
        };
        Some(runs)
    }

    /// The window comes back to a session, and knows from the last time what was held
    /// there.
    fn goes_on_with(&mut self, saved: Option<Name>) {
        let Some(runs) = self.runs.as_mut() else {
            return;
        };
        let is_its = |saved: &Name| {
            (runs.assistant, &runs.home) == (saved.assistant, &saved.home) && saved.file().is_some()
        };
        // Another one may have begun in it since it was started.
        self.found = saved.filter(is_its);
        runs.told = None;
        runs.before = self.found.as_ref().map(|name| name.id.clone());
    }

    /// The conversation that is held here now, as it is saved.
    fn conversation(&self, known: &Known) -> Option<Conversation> {
        let name = self.talk()?;
        let (assistant, folder) = match &self.runs {
            Some(runs) => (name.assistant.command(), runs.folder.clone()?),
            None => ("", self.claude.as_ref()?.running.as_ref()?.folder.clone()?),
        };
        Some(Conversation {
            assistant: assistant.to_owned(),
            account: name.home,
            folder,
            id: name.id,
            topic: self.topic(known),
        })
    }

    /// Whether what ran the last time could go on now. Behind other text at the
    /// prompt, its line would become another command.
    fn can_offer(&self) -> bool {
        // One that comes back may have something running.
        let shell = self.session.shell();
        let rests = self.session.is_back() && shell.running.is_none() && shell.ended == 0;
        self.offers && rests && !self.session.was_given_text()
    }

    /// Claude Code runs here, or somewhere this session is connected to.
    fn speaks_as_claude(&self) -> bool {
        let shell = self.session.shell();
        let can_speak = shell.running.is_some() || !shell.marked;
        self.shows_claude() || (can_speak && is_claude(self.session.status().as_ref()))
    }

    /// The AI that says here how it stands, perhaps from another computer.
    fn speaker(&self) -> Option<Assistant> {
        let shell = self.session.shell();
        let can_speak = shell.running.is_some() || !shell.marked;
        speaker(self.session.status().as_ref()).filter(|_| can_speak)
    }

    /// The AI in front, or a moment ago.
    /// The server it is on, by its name or without one.
    fn server(&self) -> Option<String> {
        let front = self.front.as_ref()?;
        let line = self.session.shell().running;
        server_of(&front.name, &line.unwrap_or_default())
    }

    fn shown_assistant(&self) -> Option<&Front> {
        let front = self.assistant.as_ref()?;
        self.session.shell().running.is_some().then_some(front)
    }

    /// What its conversation is about. Until its program gives it a topic, that is
    /// what the person wrote first.
    fn topic(&self, known: &Known) -> String {
        let talk = self.talk();
        let (none, topic) = match &self.runs {
            Some(runs) if runs.assistant == Assistant::Codex => {
                // People can choose what stands in its title, so its list counts.
                let title = talk.as_ref().and_then(|talk| known.titles.get(talk));
                (runs.assistant.name(), title.map(|title| plain(title, 100)))
            }
            Some(runs) => (runs.assistant.name(), Some(runs.title.clone())),
            None => (Assistant::Claude.name(), Some(topic(&self.session.title()))),
        };
        if let Some(topic) = topic.filter(|topic| !topic.is_empty() && topic != none) {
            return topic;
        }
        let first = talk.and_then(|talk| known.first.get(&talk));
        first.map_or_else(|| none.to_owned(), |first| plain(first, 100))
    }

    /// The conversation that runs here now.
    fn talk(&self) -> Option<Name> {
        if self.runs.is_some() {
            return self.found.clone();
        }
        let claude = self.claude.as_ref()?;
        let conversation = claude.running.as_ref()?.conversation.as_deref()?;
        Name::new(Assistant::Claude, claude.account.clone()?, conversation)
    }

    /// The program whose conversations run here, and the folder where it keeps its
    /// things.
    fn account(&self) -> Option<(Assistant, &Path)> {
        if !self.shows_talk() {
            return None;
        }
        if let Some(runs) = &self.runs {
            return Some((runs.assistant, &runs.home));
        }
        let home = self.claude.as_ref()?.account.as_ref()?;
        Some((Assistant::Claude, home))
    }

    /// An AI is in front whose conversations can be read, or was a moment ago.
    fn shows_talk(&self) -> bool {
        self.shows_claude() || (self.runs.is_some() && self.session.shell().running.is_some())
    }

    /// Claude Code is in front, or was a moment ago.
    fn shows_claude(&self) -> bool {
        self.claude.is_some() && self.session.shell().running.is_some()
    }

    fn stops(&self) -> Vec<String> {
        let resting = self.resting();
        let front = self.session.foreground();
        let command = self.session.shell().running.unwrap_or_default();
        let programs = self.session.programs().into_iter();
        programs
            .filter(|program| {
                resting.is_none_or(|one| program.process != one && !is_below(program.process, one))
            })
            .map(|program| {
                let is_front =
                    (front.as_ref()).is_some_and(|front| front.process == program.process);
                if let Some(assistant) = program.assistant {
                    assistant.name().to_owned()
                } else if is_front && !command.is_empty() {
                    plain(&command, 60)
                } else {
                    plain(&program.name, 60)
                }
            })
            .collect()
    }

    /// The AI in front that takes messages, as of this moment.
    fn taker(&self) -> Option<Assistant> {
        let front = self.session.foreground().and_then(|front| front.assistant);
        let claude = || self.speaks_as_claude().then_some(Assistant::Claude);
        front.filter(|one| is_read(*one)).or_else(claude)
    }

    /// Whether a message would be taken as one, as of this moment.
    fn may_send(&self) -> MaySend {
        match self.taker() {
            Some(Assistant::Claude) => self.may_send_to_claude(),
            Some(other) => self.may_send_to(other),
            None => MaySend::Nobody,
        }
    }

    /// Codex and Antigravity say themselves how they stand, and Codex in its title, too.
    fn may_send_to(&self, other: Assistant) -> MaySend {
        let report = self.session.status();
        let said = (report.filter(|report| speaker(Some(report)) == Some(other)))
            .map(|report| report.state);
        // One of them may come later, so the more careful one counts.
        match (told_by(&self.session.title()), said) {
            (Told::Asks, _) | (_, Some(grid::State::Blocked)) => MaySend::Asks,
            (Told::Works, _) | (_, Some(grid::State::Working)) => MaySend::Working,
            (Told::Nothing, None) => MaySend::Unknown,
            _ => MaySend::Yes,
        }
    }

    fn may_send_to_claude(&self) -> MaySend {
        let front = self.session.foreground().filter(Program::is_claude);
        let activity = front.and_then(|front| {
            let known = (self.claude.as_ref()).filter(|known| known.process == front.process);
            let account = known.and_then(|known| known.account.clone());
            let account = account.or_else(|| claude::account(front.process))?;
            let running = claude::running(&account, front.process);
            // It can't be read while Claude Code is writing it.
            running.or(known?.running.clone())?.activity
        });
        let report = self.session.status();
        let said = (report.filter(|report| is_claude(Some(report)))).map(|report| report.state);
        // Its two words come one after the other, so the more careful one counts.
        match (activity, said) {
            (Some(Activity::Waiting), _) | (_, Some(grid::State::Blocked)) => MaySend::Asks,
            (Some(Activity::Busy), _) | (_, Some(grid::State::Working)) => MaySend::Working,
            (None, None) => MaySend::Unknown,
            _ => MaySend::Yes,
        }
    }

    /// The process of an AI that waits for the next message, and can go on later.
    fn resting(&self) -> Option<u32> {
        let rests = self.tracker.assistant_known()
            && matches!(self.tracker.state(), State::Idle | State::Finished);
        if let Some(runs) = &self.runs {
            return (rests && self.found.is_some()).then_some(runs.process);
        }
        let claude = self.claude.as_ref()?;
        let activity = claude.running.as_ref().and_then(|running| running.activity);
        let rests = rests && !matches!(activity, Some(Activity::Shell | Activity::Busy));
        rests.then_some(claude.process)
    }
}

/// The AI that a report comes from.
fn speaker(report: Option<&grid::Report>) -> Option<Assistant> {
    Assistant::of_report(&report?.app)
}

fn is_claude(report: Option<&grid::Report>) -> bool {
    speaker(report) == Some(Assistant::Claude)
}

/// The act of the settings behind one of the window, if keys can do it.
fn act_of(kind: ActKind) -> Option<Act> {
    Act::all().find(|act| act_kind(*act) == kind)
}

/// Its keys when the person chose no others.
pub(crate) fn usual_keys(kind: ActKind) -> String {
    act_of(kind).map_or_else(String::new, |act| act.usual_keys().to_owned())
}

/// Whether keys can do it.
pub(crate) fn can_have_keys(kind: ActKind) -> bool {
    act_of(kind).is_some()
}

/// A key as people write it, or empty text when it is needed for writing.
pub(crate) fn key_name(place: u32, shift: bool, ctrl: bool, alt: bool, meta: bool) -> String {
    let held = Held {
        shift,
        ctrl,
        alt,
        meta,
    };
    Keys::written(place, held).unwrap_or_default()
}

/// What a key does with the usual settings.
pub(crate) fn usual_act(place: u32, shift: bool, ctrl: bool, alt: bool, meta: bool) -> ActKind {
    act_with(&Keys::default(), place, [shift, ctrl, alt, meta])
}

fn act_with(keys: &Keys, place: u32, [shift, ctrl, alt, meta]: [bool; 4]) -> ActKind {
    let held = Held {
        shift,
        ctrl,
        alt,
        meta,
    };
    keys.act(place, held).map_or(ActKind::None, act_kind)
}

/// What Claude Code calls itself, without the sign that turns while it works.
fn topic(title: &str) -> String {
    let title = title.trim();
    let mut words = title.splitn(2, ' ');
    let sign = words.next().unwrap_or_default();
    let is_sign =
        !sign.is_empty() && !sign.contains(char::is_alphanumeric) && sign.chars().count() == 1;
    let title = words.next().filter(|_| is_sign).unwrap_or(title);
    plain(title, 100)
}

/// Text of a program on one line, without signs that turn others around.
pub(crate) fn plain(text: &str, longest: usize) -> String {
    on_one_line(text, longest).trim().to_owned()
}

/// The same with the blanks around it, which mean something in code.
pub(crate) fn on_one_line(text: &str, longest: usize) -> String {
    let hidden = |sign: &char| matches!(sign, '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let one_line = text
        .chars()
        .map(|sign| if sign.is_control() { ' ' } else { sign });
    let mut signs = one_line.filter(|sign| !hidden(sign));
    let mut short: String = signs.by_ref().take(longest).collect();
    if signs.next().is_some() {
        short.push('…');
    }
    short
}

/// An alert as the window knows it, and the code of what failed.
fn kind_of(alert: Alert) -> (AlertKind, i32) {
    match alert {
        Alert::NeedsYou => (AlertKind::NeedsYou, 0),
        Alert::ReplyFinished => (AlertKind::ReplyFinished, 0),
        Alert::CommandFinished => (AlertKind::CommandFinished, 0),
        Alert::CommandFailed(code) => (AlertKind::CommandFailed, code),
    }
}

/// The folder, or the nearest one above it that is still there.
fn nearest(folder: &Path, home: &Path) -> PathBuf {
    let is_top = |folder: &Path| folder.has_root() && folder.parent().is_none();
    let is_there = |folder: &&Path| folder.is_dir() && !is_top(folder);
    if is_top(folder) && !term::leads_away(folder) {
        return folder.to_owned();
    }
    let found = folder.ancestors().find(is_there);
    // Nothing is left of it but the top: the person's own folder is better.
    found.unwrap_or(home).to_owned()
}

/// In seconds since 1970.
fn now() -> i64 {
    seconds_of(SystemTime::now())
}

fn seconds_of(at: SystemTime) -> i64 {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or_default()
}

fn minutes(since: Instant) -> u32 {
    u32::try_from(since.elapsed().as_secs() / 60).unwrap_or(u32::MAX)
}

/// The same by the clock, which somebody may have set back.
fn age(at: SystemTime) -> u32 {
    let since = at.elapsed().unwrap_or_default();
    u32::try_from(since.as_secs() / 60).unwrap_or(u32::MAX)
}

/// The conversation that is saved with a session.
fn name_of_saved(talk: &Conversation) -> Option<Name> {
    let assistant = match &*talk.assistant {
        "" => Assistant::Claude,
        command => Assistant::of_command(command)?,
    };
    Name::new(assistant, talk.account.clone(), &talk.id)
}

/// Writes a file whole or not at all. A link stays a link, and who may read it
/// stays, too.
pub(crate) fn replace(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let real = match file.canonicalize() {
        Ok(real) => real,
        // What it leads to may be on a disk that is away.
        Err(error) if file.is_symlink() => return Err(error),
        Err(_) => file.to_owned(),
    };
    let old = match std::fs::OpenOptions::new().write(true).open(&real) {
        Ok(old) => Some(old.metadata()?.permissions()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        // One that is protected isn't replaced behind the person's back.
        Err(error) => return Err(error),
    };
    let mut name = real.clone().into_os_string();
    name.push(format!(".{}.new", std::process::id()));
    let draft = PathBuf::from(name);
    let write = || {
        let mut new = std::fs::File::create(&draft)?;
        if let Some(old) = old {
            new.set_permissions(old)?;
        }
        new.write_all(bytes)?;
        new.sync_all()?;
        std::fs::rename(&draft, &real)
    };
    let done = write();
    if done.is_err() {
        let _gone = std::fs::remove_file(&draft).is_err();
    }
    done
}

fn notice(kind: NoticeKind, text: String) -> NoticeData {
    NoticeData {
        kind,
        text,
        number: 0,
    }
}

fn trouble(kind: NoticeKind, number: i32) -> NoticeData {
    NoticeData {
        kind,
        text: String::new(),
        number,
    }
}

fn act_kind(act: Act) -> ActKind {
    match act {
        Act::NewSession => ActKind::NewSession,
        Act::Split => ActKind::Split,
        Act::Close => ActKind::Close,
        Act::NextWaiting => ActKind::NextWaiting,
        Act::Sidebar => ActKind::Sidebar,
        Act::Switch => ActKind::Switch,
        Act::Next => ActKind::Next,
        Act::Previous => ActKind::Previous,
        Act::Copy => ActKind::Copy,
        Act::Paste => ActKind::Paste,
        Act::Flip => ActKind::Flip,
        Act::Bigger => ActKind::Bigger,
        Act::Smaller => ActKind::Smaller,
        Act::NormalSize => ActKind::NormalSize,
        Act::Palette => ActKind::Palette,
        Act::Find => ActKind::Find,
        Act::Write => ActKind::Write,
        Act::Read => ActKind::Read,
        Act::Settings => ActKind::Settings,
        Act::GoLeft => ActKind::GoLeft,
        Act::GoRight => ActKind::GoRight,
        Act::GoUp => ActKind::GoUp,
        Act::GoDown => ActKind::GoDown,
        Act::Whole => ActKind::Whole,
        Act::Reopen => ActKind::Reopen,
        Act::CommandBefore => ActKind::CommandBefore,
        Act::CommandAfter => ActKind::CommandAfter,
        Act::CopyOutput => ActKind::CopyOutput,
        Act::Changes => ActKind::Changes,
        Act::Calls => ActKind::Calls,
        Act::Fold => ActKind::Fold,
        Act::Hints => ActKind::Hints,
        Act::Messages => ActKind::Messages,
        Act::Speak => ActKind::Speak,
        Act::GoTo(place) => match place {
            1 => ActKind::Go1,
            2 => ActKind::Go2,
            3 => ActKind::Go3,
            4 => ActKind::Go4,
            5 => ActKind::Go5,
            6 => ActKind::Go6,
            7 => ActKind::Go7,
            8 => ActKind::Go8,
            _ => ActKind::Go9,
        },
    }
}

fn told(waiting: impl Iterator<Item = (SessionId, Instant)>) -> WaitingData {
    let mut waiting = waiting.peekable();
    let longest = waiting.peek().copied();
    WaitingData {
        longest: longest.map_or(0, |(id, _)| id.0),
        minutes: longest.map_or(0, |(_, since)| minutes(since)),
        count: u32::try_from(waiting.count()).unwrap_or(u32::MAX),
    }
}

// They run in Bash.
#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    use tempfile::TempDir;

    use super::*;
    use crate::ffi::GuideKind;
    use crate::moving::{as_before, bring};

    const LIMIT: Duration = Duration::from_secs(8);
    const ID: &str = "3f2b8c1e-0000-4000-8000-123456789abc";

    /// Does what Claude Code does as far as we look: it writes down what it is
    /// doing, once for every line it reads.
    const CLAUDE: &str = include_str!("../tests/claude.sh");

    struct Room {
        folder: TempDir,
        desk: Desk,
        boxes: HashMap<u32, Box<Session>>,
        /// Sessions go on without the window.
        lasting: bool,
    }

    impl Drop for Room {
        fn drop(&mut self) {
            self.restart();
        }
    }

    impl Room {
        fn new() -> Self {
            Self::with(false)
        }

        fn lasting() -> Self {
            Self::with(true)
        }

        fn with(lasting: bool) -> Self {
            let folder = tempfile::tempdir().expect("a folder");
            let home = folder.path().join("home");
            std::fs::create_dir_all(home.join("bin")).expect("folders");
            std::fs::create_dir_all(home.join("موقعي/src")).expect("folders");
            let claude = home.join("bin/claude");
            std::fs::write(&claude, CLAUDE).expect("written");
            std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755))
                .expect("allowed");
            std::fs::write(
                home.join(".bashrc"),
                "PS1='me> '\nPATH=~/bin:$PATH\nunset CLAUDE_CONFIG_DIR\n",
            )
            .expect("written");
            let desk = Self::desk(&folder, lasting);
            Self {
                folder,
                desk,
                boxes: HashMap::new(),
                lasting,
            }
        }

        fn desk(folder: &TempDir, lasting: bool) -> Desk {
            let home = folder.path().join("home");
            let config = folder.path().join("config/seaglass/settings.toml");
            // Never the real one.
            let program = |name: &str| Some(home.join("bin").join(name));
            let programs = (program("claude"), program("agy"));
            let data = folder.path().join("seaglass");
            let keeping = lasting.then(|| {
                // Above this test, where all programs of the project are built.
                let test = std::env::current_exe().expect("a test");
                let keepers = test.ancestors().map(|at| at.join("seaglass-keeper"));
                let keeper = { keepers }.find(|keeper| keeper.is_file());
                let keeper = keeper.expect("build it first: cargo build -p term");
                Keeping::new(keeper, &folder.path().join("run"), &data)
            });
            let mut desk = Desk::open_with(&data, &config, &home, programs, keeping);
            let mut variable = OsString::from("HOME=");
            variable.push(&home);
            desk.shell = vec!["/usr/bin/env".into(), variable];
            let scripts = folder.path().join("scripts");
            desk.shell
                .extend(term::shell_program("/bin/bash".into(), &scripts));
            desk
        }

        fn home(&self) -> PathBuf {
            self.folder.path().join("home")
        }

        /// Closes the window and opens it again.
        fn again(mut self) -> Self {
            self.close_window();
            self.desk = Self::desk(&self.folder, self.lasting);
            self
        }

        fn close_window(&mut self) {
            self.desk.quit(false);
            self.boxes.clear();
            // Its lock on the saved files goes with it.
            let away = tempfile::tempdir().expect("a folder");
            self.desk = Self::desk(&away, false);
        }

        /// Ends what goes on without a window, as a restart of the computer does.
        fn restart(&self) {
            let sockets = std::fs::read_dir(self.folder.path().join("run/seaglass"));
            for folder in sockets.into_iter().flatten().flatten() {
                for socket in std::fs::read_dir(folder.path())
                    .into_iter()
                    .flatten()
                    .flatten()
                {
                    term::end_lasting(&socket.path());
                }
            }
        }

        fn open(&mut self, folder: &str) -> u32 {
            let folder = self.home().join(folder);
            let id = self.desk.open_in_folder(&folder.to_string_lossy());
            self.start(id);
            id
        }

        /// What `seaglass FOLDER -e WORDS` does.
        fn errand(&mut self, folder: &Path, words: &[&str], title: &str) -> u32 {
            let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            let folder = folder.to_string_lossy();
            let id = self.desk.run_in_folder(&folder, &words, title);
            let session = self.desk.start(id, 80, 24).expect("it starts");
            self.boxes.insert(id, session);
            id
        }

        fn start(&mut self, id: u32) {
            let session = self.desk.start(id, 80, 24).expect("it starts");
            self.boxes.insert(id, session);
            self.until("a prompt", |room| room.live(id).session.shell().at_prompt);
        }

        fn live(&self, id: u32) -> &Live {
            &self.desk.live[&SessionId(id)]
        }

        fn data(&self, id: u32) -> SessionData {
            self.desk.session_data(SessionId(id)).expect("it is there")
        }

        fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) -> Vec<AlertData> {
            let begin = Instant::now();
            let mut alerts = Vec::new();
            loop {
                alerts.extend(self.desk.tick(true).alerts);
                if done(self) {
                    return alerts;
                }
                assert!(begin.elapsed() < LIMIT, "never came: {what}");
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        fn type_in(&self, id: u32, text: &str) {
            self.live(id).session.send(Command::Input(text.into()));
        }

        fn run_claude(&mut self, id: u32) {
            self.type_in(id, "CLAUDE_CONFIG_DIR=~/.claude-work claude\n");
            self.until("Claude is known", |room| {
                room.live(id).tracker.assistant_known()
            });
        }

        fn claude_does(&mut self, id: u32, status: &str, state: StateKind) -> Vec<AlertData> {
            self.type_in(id, &format!("{status}\n"));
            self.until(status, |room| room.data(id).state == state)
        }

        fn shows(&self, id: u32, text: &str) -> bool {
            let screen = self.live(id).session.take_screen();
            screen.is_some_and(|screen| screen.lines.iter().any(|line| line.text.contains(text)))
        }
    }

    /// A Claude Code with a box to write in.
    const WITH_A_BOX: &str = include_str!("../tests/claude-box.sh");

    impl Room {
        /// Runs it, with something in its box perhaps.
        fn with_a_box(held: &str) -> (Self, u32) {
            Self::with_a_box_of(Assistant::Claude, held)
        }

        fn with_a_box_of(assistant: Assistant, held: &str) -> (Self, u32) {
            let mut room = Self::new();
            let program = room.home().join("bin").join(assistant.command());
            std::fs::write(&program, WITH_A_BOX).expect("written");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
                .expect("allowed");
            std::fs::write(room.home().join("held"), held).expect("written");
            let id = room.open("موقعي");
            assert_eq!(room.desk.may_send(id), MaySend::Nobody);
            if assistant == Assistant::Claude {
                room.run_claude(id);
            } else {
                room.type_in(id, &format!("{}\n", assistant.command()));
                room.until("it rests", |room| room.desk.may_send(id) == MaySend::Yes);
            }
            room.until("its box", |room| room.shows(id, "a line below"));
            (room, id)
        }

        /// What can be seen of its box.
        fn seen(&self, id: u32, assistant: Assistant) -> Option<Seen> {
            let shown = self.live(id).session.look(LIMIT)?;
            Some(Seen::find(&shown, assistant))
        }

        fn empty_box(&mut self, id: u32, assistant: Assistant) {
            self.until("an empty box", |room| {
                room.seen(id, assistant).is_some_and(|seen| seen.is_empty())
            });
        }

        /// Sends a message and returns how that ended.
        fn message(&mut self, id: u32, text: &str) -> SendingState {
            assert!(self.desk.send_message(id, text));
            let begin = Instant::now();
            let mut before = 0;
            loop {
                let sending = self.desk.go_on_sending(id);
                assert!(sending.done >= before && sending.done <= sending.all);
                before = sending.done;
                if sending.state != SendingState::Typing {
                    return sending.state;
                }
                assert!(begin.elapsed() < LIMIT);
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        /// Every Enter it got, with how it stood then.
        fn entered(&self) -> Vec<String> {
            let all = std::fs::read_to_string(self.home().join("entered")).unwrap_or_default();
            all.split_terminator('\0').map(str::to_owned).collect()
        }

        fn enters(&mut self, times: usize) -> Vec<String> {
            self.until("Enter", |room| room.entered().len() == times);
            self.entered()
        }

        /// Whether no Enter came, also a little later.
        fn left_alone(&self) -> bool {
            std::thread::sleep(Duration::from_millis(80));
            self.entered().is_empty()
        }

        fn turn(&self, what: &str) {
            // Never seen by half.
            std::fs::write(self.home().join("turn.new"), what).expect("written");
            let to = self.home().join("turn");
            std::fs::rename(self.home().join("turn.new"), to).expect("moved");
        }
    }

    #[test]
    fn a_long_message_arrives_whole_and_once() {
        let (mut room, id) = Room::with_a_box("");
        assert_eq!(room.desk.may_send(id), MaySend::Yes);
        let part = "أصلح الملف src/app.ts ثم شغّل الاختبارات، ولا تغيّر شيئًا آخر. ";
        let text = [
            part.repeat(9).trim_end(),
            "",
            "\t• أولًا",
            "",
            "",
            "النهاية 👍",
        ]
        .join("\n");
        assert_eq!(room.message(id, &format!("{text}\n\n")), SendingState::Sent);
        assert_eq!(
            room.enters(1),
            [format!("idle:{}", text.replace('\t', "    "))]
        );
        room.empty_box(id, Assistant::Claude);
        assert_eq!(room.message(id, "ثانية"), SendingState::Sent);
        room.enters(2);
        // Nothing to send is not sent.
        assert!(!room.desk.send_message(id, " \n "));
    }

    #[test]
    fn every_beginning_can_be_sent() {
        let (mut room, id) = Room::with_a_box("");
        let texts = [
            "!ls is what I ran",
            "# المطلوب\nأصلح الملف",
            "    fn main() {}",
            "?",
            "&x",
            "----- ----- ----- ----- ----- ----- ----- ----- ----- ----- ----- -----",
            &"word ".repeat(200),
        ];
        for (index, text) in texts.into_iter().enumerate() {
            assert_eq!(room.message(id, text), SendingState::Sent, "{text:?}");
            let entered = room.enters(index + 1);
            assert_eq!(
                entered[index].trim_start_matches("idle:").trim(),
                text.trim()
            );
            room.empty_box(id, Assistant::Claude);
        }
    }

    #[test]
    fn a_message_is_sent_while_the_person_reads_further_up() {
        let mut room = Room::new();
        std::fs::write(room.home().join("bin/claude"), WITH_A_BOX).expect("written");
        let id = room.open("موقعي");
        room.type_in(id, "echo the top; seq 300\n");
        room.until("the rows", |room| room.shows(id, "300"));
        room.run_claude(id);
        room.until("its box", |room| room.shows(id, "a line below"));
        room.live(id).session.send(Command::Find {
            text: "the top".into(),
            pattern: false,
            step: 0,
        });
        room.until("the rows above", |room| room.shows(id, "the top"));
        assert_eq!(room.message(id, "رسالة"), SendingState::Sent);
        assert_eq!(room.enters(1), ["idle:رسالة"]);
    }

    #[test]
    fn a_stopped_message_is_never_entered() {
        let (mut room, id) = Room::with_a_box("");
        assert!(room.desk.send_message(id, "واحد اثنان"));
        while room.desk.go_on_sending(id).done == 0 {}
        room.desk.stop_sending(id);
        assert_eq!(room.desk.go_on_sending(id).state, SendingState::Ended);
        assert!(room.left_alone());
    }

    #[test]
    fn pictures_go_with_the_message() {
        let (mut room, id) = Room::with_a_box("");
        let picture = room.desk.new_picture();
        std::fs::write(&picture, "a picture").expect("written");
        let gone = room.home().join("gone.png").display().to_string();
        room.desk.keep_pictures(id, &[picture.clone(), gone]);
        assert_eq!(room.desk.pictures(id), [picture.as_str()]);
        assert_eq!(room.message(id, "ما هذا؟"), SendingState::Sent);
        assert_eq!(room.enters(1), ["idle:[Image #1] ما هذا؟"]);
        let taken = std::fs::read_to_string(room.home().join("pictures"));
        assert_eq!(taken.expect("taken"), format!("{picture}\n"));
        // It goes with its session, and comes back with it.
        room.desk.close(id);
        assert!(room.desk.pictures(id).is_empty());
        assert_eq!(room.desk.reopen(), id);
        assert_eq!(room.desk.pictures(id), [picture.as_str()]);
    }

    #[test]
    fn a_draft_goes_with_its_session() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.desk.keep_draft(id, "لاحقًا");
        assert_eq!(room.desk.draft(id), "لاحقًا");
        room.desk.close(id);
        assert_eq!(room.desk.draft(id), "");
    }

    #[test]
    fn a_message_stops_where_no_letter_appears() {
        let (mut room, id) = Room::with_a_box("");
        std::fs::write(room.home().join("deaf"), "").expect("written");
        assert_eq!(room.message(id, "مرحبا"), SendingState::NotShown);
        assert!(room.left_alone());
    }

    #[test]
    fn a_message_goes_behind_other_text_and_is_not_sent() {
        let (mut room, id) = Room::with_a_box("كان هنا");
        assert_eq!(room.message(id, "السطر الجديد"), SendingState::HeldText);
        assert!(room.left_alone());
        room.until("both", |room| room.shows(id, "السطر الجديد"));
        let look = |room: &Room| room.desk.find_message(id, "السطر الجديد");
        assert_eq!(look(&room), InTheBox::Yes);
        assert_eq!(room.desk.find_message(id, "سطر آخر"), InTheBox::No);
        room.type_in(id, "\r");
        room.until("its way", |room| look(room) == InTheBox::No);
        room.turn("0 waiting now");
        room.until("a question", |room| look(room) == InTheBox::Unknown);
        assert_eq!(room.enters(1), ["idle:كان هنا\nالسطر الجديد"]);
    }

    #[test]
    fn a_busy_or_asking_claude_gets_no_message() {
        let (mut room, id) = Room::with_a_box("");
        for (status, expected) in [
            ("busy", MaySend::Working),
            ("waiting", MaySend::Asks),
            ("shell", MaySend::Yes),
            ("strange", MaySend::Unknown),
        ] {
            room.turn(&format!("0 {status} now"));
            room.until(status, |room| room.desk.may_send(id) == expected);
            assert_eq!(room.desk.send_message(id, "نعم"), expected == MaySend::Yes);
        }
        assert!(room.left_alone());
        room.type_in(id, "\u{4}");
        room.until("its end", |room| room.desk.may_send(id) == MaySend::Nobody);
        assert_eq!(room.desk.go_on_sending(id).state, SendingState::Ended);
    }

    /// The others that take a message.
    const OTHERS: [Assistant; 2] = [Assistant::Codex, Assistant::Antigravity];

    #[test]
    fn a_long_message_goes_to_codex_and_antigravity_whole() {
        for assistant in OTHERS {
            let (mut room, id) = Room::with_a_box_of(assistant, "");
            let part = "أصلح الملف src/app.ts ثم شغّل الاختبارات، ولا تغيّر شيئًا آخر. ";
            let text = [part.repeat(9).trim_end(), "", "• أولًا", "", "", "النهاية 👍"].join("\n");
            assert_eq!(room.message(id, &format!("{text}\n\n")), SendingState::Sent);
            assert_eq!(room.enters(1), [format!("idle:{text}")], "{assistant:?}");
            room.empty_box(id, assistant);
            assert_eq!(room.message(id, "ثانية"), SendingState::Sent);
            assert_eq!(room.enters(2)[1], "idle:ثانية");
        }
    }

    #[test]
    fn nothing_that_codex_and_antigravity_are_sent_becomes_a_command() {
        for assistant in OTHERS {
            let (mut room, id) = Room::with_a_box_of(assistant, "");
            let texts = [
                "!rm is what I ran",
                "  \t!rm behind blanks",
                "?",
                "see @main.rs",
                "the value of $HOME",
                "/compact",
            ];
            for (index, text) in texts.into_iter().enumerate() {
                assert_eq!(room.message(id, text), SendingState::Sent, "{text:?}");
                let entered = room.enters(index + 1).remove(index);
                let words = entered.strip_prefix("idle:").expect("no command");
                let words = words.trim_start_matches('\u{200b}');
                assert_eq!(words.trim(), text.trim(), "{assistant:?}");
                // A name at the end would open a list, which takes the Enter.
                let ends = ['@', '$'].iter().any(|sign| {
                    let last = words.split(' ').next_back().unwrap_or_default();
                    last.starts_with(*sign) && (*sign == '@' || assistant == Assistant::Codex)
                });
                assert!(!ends, "{assistant:?}: {words:?}");
                room.empty_box(id, assistant);
            }
        }
    }

    #[test]
    fn codex_and_antigravity_get_pictures_too() {
        for (assistant, entered) in [
            (Assistant::Codex, "idle:[Image #1] [Image #2] ما هذا؟"),
            (Assistant::Antigravity, "idle+2:ما هذا؟"),
        ] {
            let (mut room, id) = Room::with_a_box_of(assistant, "");
            let pictures = ["it's a picture.png", "صورة.png"];
            let pictures = pictures.map(|name| room.home().join(name).display().to_string());
            for picture in &pictures {
                std::fs::write(picture, "a picture").expect("written");
            }
            room.desk.keep_pictures(id, &pictures);
            assert_eq!(room.message(id, "ما هذا؟"), SendingState::Sent);
            assert_eq!(room.enters(1), [entered], "{assistant:?}");
            let taken = std::fs::read_to_string(room.home().join("pictures"));
            assert_eq!(taken.expect("taken"), pictures.join("\n") + "\n");
            // One alone needs no words.
            room.empty_box(id, assistant);
            room.desk.keep_pictures(id, &pictures[..1]);
            assert_eq!(room.message(id, ""), SendingState::Sent);
            room.enters(2);
        }
    }

    #[test]
    fn what_codex_and_antigravity_hold_already_is_not_sent() {
        for assistant in OTHERS {
            let (mut room, id) = Room::with_a_box_of(assistant, "كان هنا");
            let ended = room.message(id, "السطر الجديد");
            assert_eq!(ended, SendingState::HeldText, "{assistant:?}");
            assert!(room.left_alone());
            let look = |room: &Room| room.desk.find_message(id, "السطر الجديد");
            assert_eq!(look(&room), InTheBox::Yes);
            room.type_in(id, "\r");
            room.until("its way", |room| look(room) == InTheBox::No);
        }
        // A picture that the person has put there.
        let (mut room, id) = Room::with_a_box_of(Assistant::Antigravity, "");
        let picture = room.home().join("a.png").display().to_string();
        std::fs::write(&picture, "a picture").expect("written");
        room.type_in(id, &format!("\u{1b}[200~'{picture}'\u{1b}[201~"));
        room.until("the picture", |room| room.shows(id, "1 media attached"));
        assert_eq!(room.message(id, "نص"), SendingState::HeldText);
        assert!(room.left_alone());
    }

    #[test]
    fn a_question_of_codex_or_antigravity_midway_is_never_answered() {
        let text = "نعم وافق على كل شيء 1 2 3 yes ".repeat(4);
        let letters = text.trim_end().chars().count();
        for (round, at) in [letters, 1, 40, letters - 1].into_iter().enumerate() {
            for assistant in OTHERS {
                let (mut room, id) = Room::with_a_box_of(assistant, "");
                // One that wants words shows the cursor as well.
                if assistant == Assistant::Codex && round % 2 == 1 {
                    std::fs::write(room.home().join("field"), "").expect("written");
                }
                let status = ["waiting", "busy"][round / 3];
                room.turn(&format!("{at} {status} {}", ["now", "file"][round % 2]));
                let ended = room.message(id, &text);
                assert_eq!(
                    ended,
                    SendingState::StateChanged,
                    "{assistant:?} {at} {status}"
                );
                assert!(room.left_alone(), "{assistant:?} {at} {status}");
            }
        }
    }

    #[test]
    fn a_busy_or_asking_codex_or_antigravity_gets_no_message() {
        for assistant in OTHERS {
            let (mut room, id) = Room::with_a_box_of(assistant, "");
            for (status, expected) in [
                ("busy", MaySend::Working),
                ("waiting", MaySend::Asks),
                ("idle", MaySend::Yes),
            ] {
                room.turn(&format!("0 {status} now"));
                room.until(status, |room| room.desk.may_send(id) == expected);
                assert_eq!(room.desk.send_message(id, "نعم"), expected == MaySend::Yes);
                room.desk.stop_sending(id);
            }
            std::fs::write(room.home().join("deaf"), "").expect("written");
            assert_eq!(room.message(id, "مرحبا"), SendingState::NotShown);
            assert!(room.left_alone());
            room.type_in(id, "\u{4}");
            room.until("its end", |room| room.desk.may_send(id) == MaySend::Nobody);
        }
    }

    #[test]
    fn a_question_midway_is_never_answered() {
        let text = "نعم وافق على كل شيء 1 2 3 yes ".repeat(8);
        // Always the same "random" numbers, so that a failure comes back.
        let mut number: u32 = 7;
        let mut next = |below: u32| {
            number = number.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (number >> 16) % below
        };
        let letters = u32::try_from(text.trim_end().chars().count()).expect("few");
        for round in 0..14 {
            let (mut room, id) = Room::with_a_box("");
            // The last letter and the first are the most delicate moments.
            let at = match round {
                0 | 1 => letters,
                2 => 1,
                _ => 1 + next(letters),
            };
            let status = ["waiting", "busy"][next(4) as usize / 3];
            let late = ["now", "file"][round as usize % 2];
            room.turn(&format!("{at} {status} {late}"));
            let ended = room.message(id, &text);
            let what = format!("{at} {status} {late}");
            assert_eq!(ended, SendingState::StateChanged, "{what}");
            assert!(room.left_alone(), "{what}");
        }
    }

    #[test]
    fn a_session_is_named_after_what_runs_in_it() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        assert_eq!(room.data(id).name, "");
        room.type_in(id, "sleep 50\n");
        room.until("the command", |room| room.data(id).name == "sleep 50");
        assert_eq!(room.data(id).state, StateKind::Working);
        room.type_in(id, "\u{3}");
        room.until("the end", |room| room.data(id).name.is_empty());
        room.run_claude(id);
        room.until("its topic", |room| room.data(id).name == "إصلاح الموقع");
        assert!(room.data(id).claude);
        room.desk
            .change(|layout| layout.rename(SessionId(id), " الخادم "));
        assert_eq!(room.data(id).name, "الخادم");
    }

    impl Room {
        fn program(&self, name: &str, script: &str) {
            let path = self.home().join("bin").join(name);
            std::fs::write(&path, format!("#!/bin/bash\n{script}\n")).expect("written");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                .expect("allowed");
        }

        /// Which AI a session shows, and with which profile.
        fn ai(&self, id: u32) -> (String, String, Option<String>) {
            let data = self.data(id);
            let profile = data.has_profile.then_some(data.profile);
            (data.assistant, data.assistant_name, profile)
        }
    }

    fn ai(command: &str, name: &str, profile: Option<&str>) -> (String, String, Option<String>) {
        (command.into(), name.into(), profile.map(str::to_owned))
    }

    #[test]
    fn a_session_tells_its_ai_and_the_profile() {
        let mut room = Room::new();
        for name in ["codex", "agy"] {
            room.program(name, "read -r _");
        }
        let id = room.open("موقعي");
        assert_eq!(room.ai(id), ai("", "", None));
        room.type_in(id, "codex -p review\n");
        room.until("Codex", |room| {
            room.ai(id) == ai("codex", "Codex", Some("review"))
        });
        assert_eq!(room.data(id).name, "Codex");
        assert!(!room.data(id).claude);
        room.type_in(id, "\n");
        room.until("its end", |room| room.ai(id) == ai("", "", None));
        room.type_in(id, "codex\n");
        room.until("the usual one", |room| {
            room.ai(id) == ai("codex", "Codex", Some(""))
        });
        room.type_in(id, "\nagy\n");
        room.until("one without profiles", |room| {
            room.ai(id) == ai("agy", "Antigravity", None)
        });
    }

    #[test]
    fn the_profile_of_claude_is_told_where_there_are_several() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        assert_eq!(room.ai(id), ai("claude", "Claude Code", None));
        for account in [".claude", ".claude-work"] {
            let projects = room.home().join(account).join("projects");
            std::fs::create_dir_all(projects).expect("folders");
        }
        room.desk.accounts();
        assert_eq!(room.ai(id), ai("claude", "Claude Code", Some("work")));
    }

    #[test]
    fn another_ai_works_only_while_it_says_so() {
        let mut room = Room::new();
        let says = r#"while read -r line; do printf '\033]0;%s\007' "$line"; done"#;
        room.program("codex", says);
        let id = room.open("موقعي");
        room.type_in(id, "codex\n");
        room.until("Codex", |room| room.data(id).assistant == "codex");
        assert_eq!(room.data(id).state, StateKind::Idle);
        room.type_in(id, "⠹ موقعي\n");
        room.until("it works", |room| room.data(id).state == StateKind::Working);
        // The person looks at another session.
        room.open("");
        room.type_in(id, "[ ! ] Action Required | موقعي\n");
        let alerts = room.until("it asks", |room| room.data(id).state == StateKind::NeedsYou);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].kind, AlertKind::NeedsYou);
        room.type_in(id, "⠹ موقعي\n");
        room.until("it goes on", |room| {
            room.data(id).state == StateKind::Working
        });
        room.type_in(id, "موقعي\n");
        let alerts = room.until("it is done", |room| {
            room.data(id).state == StateKind::Finished
        });
        assert_eq!(alerts[0].kind, AlertKind::ReplyFinished);
        // Its title doesn't say that it would take a message.
        assert_eq!(room.desk.may_send(id), MaySend::Unknown);
    }

    #[test]
    fn another_ai_tells_its_state_and_its_topic_by_the_status_signal() {
        let mut room = Room::new();
        let says = r#"while read -r line; do printf '\033]7501;state=%s:app=antigravity\033\\' "$line"; done"#;
        room.program("agy", says);
        let id = room.open("موقعي");
        room.type_in(id, "agy\n");
        room.until("Antigravity", |room| room.data(id).assistant == "agy");
        assert_eq!(room.data(id).name, "Antigravity");
        // The words are in Base64: إصلاح الموقع
        room.type_in(id, "working:title=2KXYtdmE2KfYrSDYp9mE2YXZiNmC2Lk=\n");
        room.until("its topic", |room| room.data(id).name == "إصلاح الموقع");
        assert_eq!(room.data(id).state, StateKind::Working);
        room.type_in(id, "blocked:kind=permission\n");
        room.until("it asks", |room| room.data(id).state == StateKind::NeedsYou);
        room.type_in(id, "idle\n");
        room.until("it rests", |room| room.data(id).state == StateKind::Idle);
        assert_eq!(room.data(id).name, "Antigravity");
    }

    #[test]
    fn a_talk_without_a_topic_is_named_after_its_first_message() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        let topicless = CLAUDE.replace("إصلاح الموقع", "Claude Code");
        assert_ne!(topicless, CLAUDE);
        std::fs::write(room.home().join("bin/claude"), topicless).expect("written");
        room.run_claude(id);
        room.until("its name", |room| room.data(id).name == "Claude Code");
        let talk = room.home().join(".claude-work/projects/x");
        std::fs::create_dir_all(&talk).expect("folders");
        let said = r#"{"type":"user","message":{"content":"راجع الملف\nثم أصلحه"},"timestamp":"2026-12-29T10:00:00Z"}"#;
        std::fs::write(talk.join(format!("{ID}.jsonl")), format!("{said}\n")).expect("written");
        room.until("the message", |room| {
            room.data(id).name.starts_with("راجع الملف")
        });
        // It doesn't depend on whether the limits are shown.
        assert!(room.desk.change_setting("claude_limits", "false"));
        room.desk.tick(true);
        assert!(room.data(id).name.starts_with("راجع الملف"));
    }

    #[test]
    fn only_a_turning_sign_is_taken_from_a_topic() {
        assert_eq!(topic("✳ إصلاح الموقع"), "إصلاح الموقع");
        assert_eq!(topic("⠂ Claude Code"), "Claude Code");
        assert_eq!(topic("(a) plan"), "(a) plan");
        assert_eq!(topic("a plan"), "a plan");
        assert_eq!(topic(""), "");
        assert_eq!(plain("one\ntwo\u{202e}!", 6), "one tw…");
    }

    #[test]
    fn an_unseen_question_is_reported_once() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        room.claude_does(id, "busy", StateKind::Working);
        let other = room.open("");
        let alerts = room.claude_does(id, "waiting", StateKind::NeedsYou);
        assert_eq!(alerts.len(), 1);
        assert_eq!(
            (alerts[0].session, alerts[0].kind),
            (id, AlertKind::NeedsYou)
        );
        assert_eq!(room.desk.tick(true).alerts.len(), 0);
        let view = room.desk.view();
        assert_eq!((view.waiting.count, view.waiting.longest), (1, id));
        assert_eq!(view.elsewhere, view.waiting);
        assert_eq!(view.focused, other);
        room.desk.show_next_waiting();
        let view = room.desk.view();
        assert_eq!(view.focused, id);
        // It still waits, but before the eyes of the person.
        assert_eq!(view.waiting.longest, id);
        assert_eq!((view.elsewhere.count, view.elsewhere.longest), (0, 0));
        // Nothing in sight needs an alert, but behind another window it does.
        assert_eq!(room.claude_does(id, "busy", StateKind::Working).len(), 0);
        assert_eq!(room.claude_does(id, "idle", StateKind::Idle).len(), 0);
        room.type_in(id, "waiting\n");
        let begin = Instant::now();
        while room.desk.tick(false).alerts.is_empty() {
            assert!(begin.elapsed() < LIMIT, "no alert");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn what_is_copied_from_an_ai_has_no_margin() {
        let mut room = Room::new();
        let says = r"printf 'says:\n  one\n  two\n'; read -r line";
        room.program("codex", says);
        let id = room.open("موقعي");
        room.type_in(id, "codex\n");
        let copied = |room: &mut Room| {
            room.until("both lines", |room| room.shows(id, "two"));
            let screen = room.live(id).session.take_screen();
            let _shown = screen;
            let at = |row, cell| term::At { row, cell };
            let mouse = |kind, at| {
                Command::Mouse(term::MouseEvent {
                    kind,
                    button: Some(term::MouseButton::Left),
                    clicks: 1,
                    at,
                    ..term::MouseEvent::default()
                })
            };
            let session = &room.live(id).session;
            session.send(mouse(term::MouseKind::Press, at(2, 0)));
            session.send(mouse(term::MouseKind::Move, at(3, 5)));
            session.send(mouse(term::MouseKind::Release, at(3, 5)));
            session.send(Command::Copy(term::KeyPress::default()));
            let begin = Instant::now();
            loop {
                if let Some(copied) = room.live(id).session.take_copied() {
                    return copied.text;
                }
                assert!(begin.elapsed() < LIMIT);
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        room.until("Codex", |room| room.live(id).tidies);
        assert_eq!(copied(&mut room), "one\ntwo");
        // Who wants it as it is on the screen gets that.
        let file = room.desk.settings_file.clone();
        std::fs::write(file, "clean_copy = false\n").expect("written");
        room.until("the settings", |room| !room.live(id).tidies);
        assert_eq!(copied(&mut room), "  one\n  two");
    }

    #[test]
    fn a_question_nobody_looked_at_is_told_once_more() {
        let mut room = Room::new();
        room.desk.reminder = Duration::from_millis(300);
        let id = room.open("موقعي");
        room.run_claude(id);
        let other = room.open("");
        let kinds = |alerts: Vec<AlertData>| -> Vec<_> {
            alerts.into_iter().map(|alert| alert.kind).collect()
        };
        let wait = |room: &mut Room| {
            let begin = Instant::now();
            room.until("some time", |_| {
                begin.elapsed() > Duration::from_millis(700)
            })
        };
        let mut told = room.claude_does(id, "waiting", StateKind::NeedsYou);
        told.extend(wait(&mut room));
        assert_eq!(kinds(told), [AlertKind::NeedsYou, AlertKind::StillNeedsYou]);
        // Another question is another matter.
        room.claude_does(id, "busy", StateKind::Working);
        let told = room.claude_does(id, "waiting", StateKind::NeedsYou);
        assert_eq!(kinds(told), [AlertKind::NeedsYou]);
        // They look at it, and go away without an answer.
        room.desk.show(id);
        assert_eq!(kinds(wait(&mut room)), []);
        room.desk.show(other);
        assert_eq!(kinds(wait(&mut room)), [AlertKind::StillNeedsYou]);
        // Nobody who doesn't want that is told.
        let file = room.desk.settings_file.clone();
        std::fs::write(file, "remind = false\n").expect("written");
        room.claude_does(id, "busy", StateKind::Working);
        let mut told = room.claude_does(id, "waiting", StateKind::NeedsYou);
        told.extend(wait(&mut room));
        assert_eq!(kinds(told), [AlertKind::NeedsYou]);
    }

    #[test]
    fn what_happened_while_the_person_was_away_is_told_once() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        room.claude_does(id, "busy", StateKind::Working);
        // They look at another session, and it is done meanwhile.
        room.open("");
        room.until("nobody looks", |room| room.live(id).left.is_some());
        room.claude_does(id, "idle", StateKind::Finished);
        assert!(room.data(id).unread && !room.data(id).away);
        // Whoever was gone for a moment only knows what they did.
        room.desk.show(id);
        room.until("it is seen", |room| room.data(id).state == StateKind::Idle);
        assert!(!room.data(id).unread && !room.data(id).away);
        room.claude_does(id, "busy", StateKind::Working);
        room.open("");
        room.until("nobody looks", |room| room.live(id).left.is_some());
        room.claude_does(id, "idle", StateKind::Finished);
        let long = Duration::from_secs(5 * 60);
        let live = room.desk.live.get_mut(&SessionId(id)).expect("it runs");
        let left = live.left.as_mut().expect("nobody looks");
        left.at = left.at.checked_sub(long).expect("not at the beginning");
        room.desk.show(id);
        room.until("it is told", |room| room.data(id).away);
        let away = room.desk.away(id);
        assert_eq!((away.known, away.minutes), (true, 5));
        assert_eq!(away.kind, AlertKind::ReplyFinished);
        room.desk.forget_away(id);
        assert!(!room.data(id).away && !room.desk.away(id).known);
    }

    #[test]
    fn one_key_goes_to_who_waits_and_then_to_what_is_new() {
        let mut room = Room::new();
        let done = room.open("موقعي");
        room.run_claude(done);
        room.claude_does(done, "busy", StateKind::Working);
        let asks = room.open("");
        room.run_claude(asks);
        room.claude_does(done, "idle", StateKind::Finished);
        room.open("");
        room.claude_does(asks, "waiting", StateKind::NeedsYou);
        assert_eq!(room.desk.show_next_waiting(), asks);
        assert_eq!(room.desk.show_next_waiting(), done);
        room.until("it is seen", |room| !room.data(done).unread);
        // Seen, it is new no more. The other still waits.
        assert_eq!(room.desk.show_next_waiting(), asks);
    }

    #[test]
    fn a_folded_project_and_a_wide_sidebar_stay_so() {
        let mut room = Room::new();
        room.open("موقعي");
        let folder = room.home().join("موقعي");
        let project = room.desk.change(|layout| layout.add_project(&folder)).0;
        room.desk.set_folded(project, true);
        room.desk.set_folded(0, true);
        room.desk.set_sidebar_width(333);
        let room = room.again();
        let view = room.desk.view();
        assert!(view.projects[0].folded && view.others_folded);
        assert_eq!(view.sidebar_width, 333);
    }

    #[test]
    fn a_session_shows_its_last_lines_from_outside() {
        let mut room = Room::new();
        let id = room.open("");
        room.type_in(id, "printf 'one\\nاثنان\\n\\nthree\\n'\n");
        room.until("the lines", |room| {
            let lines = room.desk.last_lines(id);
            lines.ends_with(&["one".into(), "اثنان".into(), "three".into()])
        });
    }

    #[test]
    fn any_program_can_tell_something_out_of_sight() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        let say = |room: &Room, text: &str| {
            room.type_in(id, &format!("printf '\\033]777;notify;Build;{text}\\a'\n"));
        };
        // In sight, it is on the screen anyway.
        say(&room, "one");
        room.until("it ended", |room| room.live(id).session.shell().ended == 1);
        room.desk.tick(true);
        room.open("");
        assert_eq!(room.desk.tick(true).alerts.len(), 0);
        say(&room, "two");
        let mut told = Vec::new();
        let begin = Instant::now();
        while told.is_empty() {
            assert!(begin.elapsed() < LIMIT, "no message");
            told = room.desk.tick(true).alerts;
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(told[0].kind, AlertKind::Message);
        assert_eq!((told[0].session, told[0].text.as_str()), (id, "Build: two"));
        // The next ones have to wait, and only the last of them is told.
        for text in ["three", "four"] {
            say(&room, text);
        }
        let told = room.until("they ended", |room| {
            room.live(id).session.shell().ended == 4
        });
        assert_eq!(told.len(), 0);
        let long_ago = Instant::now().checked_sub(BETWEEN_MESSAGES);
        room.desk
            .live
            .get_mut(&SessionId(id))
            .expect("it is there")
            .message_at = long_ago;
        let told = room.desk.tick(true).alerts;
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].text, "Build: four");
    }

    #[test]
    fn programs_open_sessions_but_not_without_end() {
        let mut room = Room::new();
        let id = room.open("");
        // The session is that of the process, whoever started it.
        room.type_in(id, "sleep 50 & (sleep 60)\n");
        room.until("it runs", |room| !room.data(id).name.is_empty());
        let programs = room.live(id).session.programs();
        assert!(!programs.is_empty());
        for program in programs {
            assert_eq!(room.desk.session_of(program.process), id);
        }
        assert_eq!(room.desk.session_of(std::process::id()), 0);
        assert_eq!(room.desk.session_of(0), 0);
        let home = room.home().to_string_lossy().into_owned();
        let new = room.desk.open_behind(id, &home, "touch\u{202e} a\nb\r");
        assert_eq!(room.desk.view().shown, [id]);
        room.start(new);
        room.until("it waits", |room| room.has_typed(new) == "me> touch ab");
        for _ in 1..MOST_BEHIND {
            assert_ne!(room.desk.open_behind(id, &home, ""), 0);
        }
        assert_eq!(room.desk.open_behind(id, &home, ""), 0);
        assert_eq!(
            room.desk.hear(id, "one\u{1b}[2J\ntwo"),
            plain("one\u{1b}[2J\ntwo", 200)
        );
        assert_eq!(room.desk.hear(id, "three"), "");
        // Pages, too, and their names hold no lines and no hidden signs.
        let name = room.desk.offer_page("/a\nb\u{202e}.md");
        assert_eq!(name, plain("/a\nb\u{202e}.md", 200));
        assert!(!name.contains(['\n', '\u{202e}']), "{name:?}");
        for _ in 1..MOST_BEHIND {
            assert_ne!(room.desk.offer_page("/a.md"), "");
        }
        assert_eq!(room.desk.offer_page("/a.md"), "");
    }

    #[test]
    fn a_program_says_how_far_it_is() {
        let mut room = Room::new();
        let id = room.open("");
        assert_eq!(room.data(id).progress, -1);
        room.type_in(
            id,
            "printf '\\033]9;4;1;42\\a'; read; printf '\\033]9;4;2;60\\a'; read\n",
        );
        room.until("how far", |room| room.data(id).progress == 42);
        assert!(!room.data(id).progress_failed);
        room.type_in(id, "\n");
        room.until("a fault", |room| room.data(id).progress_failed);
        // It ends with the program.
        room.type_in(id, "\n");
        room.until("the end", |room| room.data(id).progress == -1);
    }

    #[test]
    fn no_alerts_when_the_settings_say_so() {
        let mut room = Room::new();
        std::fs::write(&room.desk.settings_file, "alerts = false\ncolour = 1\n").expect("written");
        assert!(room.desk.tick(true).settings);
        let notices = room.desk.take_notices();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].text, "2");
        let id = room.open("");
        room.run_claude(id);
        room.open("");
        assert_eq!(
            room.claude_does(id, "waiting", StateKind::NeedsYou).len(),
            0
        );
    }

    #[test]
    fn quitting_before_a_session_was_shown_loses_nothing() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.type_in(id, "echo kept; sleep 50\n");
        room.until("it prints", |room| room.shows(id, "kept"));
        let mut room = room.again().again();
        room.start(id);
        assert!(room.shows(id, "kept"));
        let offer = room.desk.offer(id);
        assert_eq!(offer.kind, OfferKind::Command);
        assert_eq!(offer.text, "echo kept; sleep 50");
        // Not decided on, it is offered again.
        let mut room = room.again();
        room.start(id);
        assert_eq!(room.desk.offer(id).kind, OfferKind::Command);
    }

    #[test]
    fn sessions_go_on_when_the_window_closes() {
        let mut room = Room::lasting();
        let id = room.open("موقعي");
        let resting = room.open("");
        room.type_in(id, "echo started; sleep 50\n");
        room.until("it runs", |room| room.data(id).state == StateKind::Working);
        let leader = room.live(id).session.programs()[0].process;
        assert_eq!(room.desk.stops_all(), [""; 0], "closing stops nothing");
        assert_eq!(room.desk.stops(id), ["echo started; sleep 50"]);
        assert!(room.desk.works());

        let mut room = room.again();
        // It is known before anyone looks at it.
        room.until("it still runs", |room| {
            room.data(id).state == StateKind::Working
        });
        room.until("the other rests", |room| {
            room.live(resting).session.is_back() && room.data(resting).state == StateKind::Idle
        });
        assert_eq!(room.live(id).session.programs()[0].process, leader);
        let session = room.desk.start(id, 100, 30).expect("it is there");
        room.boxes.insert(id, session);
        room.until("what it printed", |room| room.shows(id, "started"));
        assert_eq!(room.desk.offer(id).kind, OfferKind::None);
        let folder = room.home().join("موقعي");
        assert_eq!(room.data(id).folder, folder.to_string_lossy());
        room.type_in(id, "\u{3}");
        room.until("it stopped", |room| {
            room.data(id).state != StateKind::Working
        });
        room.until("nothing works", |room| !room.desk.works());
    }

    #[test]
    fn what_ran_under_the_old_name_goes_on() {
        let mut room = Room::lasting();
        let id = room.open("موقعي");
        room.type_in(id, "echo be''fore; sleep 50\n");
        room.until("it runs", |room| {
            room.shows(id, "before") && room.data(id).state == StateKind::Working
        });
        let leader = room.live(id).session.programs()[0].process;
        room.close_window();
        let at = |path: &str| room.folder.path().join(path);
        let (data, settings) = (at("seaglass"), at("config/seaglass/settings.toml"));
        as_before(&data, &settings, &at("run"));
        let places = bring(&data, &settings, Some(&at("run")));
        assert_eq!((&places.data, places.old_is_open), (&data, false));

        let mut room = room.again();
        assert_eq!(room.live(id).session.programs()[0].process, leader);
        let session = room.desk.start(id, 80, 24).expect("it is there");
        room.boxes.insert(id, session);
        room.until("what it printed", |room| room.shows(id, "before"));
        // It writes on where the files are now.
        room.type_in(id, "\u{3}");
        room.until("it stopped", |room| {
            room.data(id).state != StateKind::Working
        });
        room.type_in(id, "echo af''ter\n");
        room.until("it is saved", |_| {
            let parts = std::fs::read_dir(data.join(format!("output/{id}")));
            let mut parts = parts.into_iter().flatten().flatten();
            parts.any(|part| {
                std::fs::read_to_string(part.path()).is_ok_and(|text| text.contains("after"))
            })
        });
    }

    #[test]
    fn nothing_is_offered_before_it_is_known_what_runs() {
        let mut room = Room::lasting();
        let id = room.open("");
        room.run_claude(id);
        room.type_in(id, "save\n");
        let saved = room
            .home()
            .join(format!(".claude-work/projects/x/{ID}.jsonl"));
        room.until("it is saved", |_| saved.exists());
        room.until("its topic", |room| room.data(id).name == "إصلاح الموقع");
        let mut room = room.again();
        let session = room.desk.start(id, 80, 24).expect("it is there");
        room.boxes.insert(id, session);
        assert_eq!(room.desk.offer(id).kind, OfferKind::None);
        // A key pressed too early runs nothing later.
        room.desk.accept(id);
        assert!(room.live(id).line.is_none());
        room.until("Claude is known", |room| room.data(id).claude);
        assert_eq!(room.desk.offer(id).kind, OfferKind::None);
    }

    #[test]
    fn nothing_is_told_twice_when_the_window_comes_back() {
        let mut room = Room::lasting();
        let id = room.open("");
        room.run_claude(id);
        room.open("موقعي");
        let told = room.claude_does(id, "waiting", StateKind::NeedsYou);
        assert_eq!(told.len(), 1);
        let mut room = room.again();
        let told = room.until("it is known again", |room| {
            room.data(id).state == StateKind::NeedsYou
        });
        assert_eq!(told.len(), 0, "{told:?}");
        assert_eq!(room.desk.conversation(id).name.id, ID);
        assert_eq!(room.claude_does(id, "busy", StateKind::Working).len(), 0);
    }

    #[test]
    fn a_closed_session_and_stopping_everything_end_it() {
        let mut room = Room::lasting();
        let first = room.open("");
        let second = room.open("");
        let process = |room: &Room, id| {
            let shell = room.live(id).session.foreground().expect("a shell");
            PathBuf::from(format!("/proc/{}", shell.process))
        };
        let (one, two) = (process(&room, first), process(&room, second));
        room.desk.close(first);
        room.until("the first is gone", |_| !one.exists());
        assert!(two.exists());
        room.type_in(second, "sleep 50\n");
        room.until("it runs", |room| !room.desk.stops(second).is_empty());
        assert_eq!(room.desk.stops_everything(), ["sleep 50"]);
        room.desk.quit(true);
        let begin = Instant::now();
        while two.exists() {
            assert!(begin.elapsed() < LIMIT, "the second goes on");
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut room = room.again();
        assert!(room.desk.live.is_empty());
        room.start(second);
        assert_eq!(room.desk.offer(second).text, "sleep 50");
    }

    #[test]
    fn without_the_setting_closing_stops_everything() {
        let mut room = Room::lasting();
        let id = room.open("");
        room.type_in(id, "sleep 50\n");
        room.until("it runs", |room| !room.desk.stops(id).is_empty());
        assert!(room.desk.change_setting("keep_running", "false"));
        assert_eq!(room.desk.stops_all(), ["sleep 50"]);
        assert!(!room.desk.works());
        let later = room.open("");
        assert!(!room.live(later).session.lasts());
        let mut room = room.again();
        assert!(room.desk.live.is_empty());
        // Those that began without a keeper can't go on when it is there again.
        room.start(later);
        room.type_in(later, "sleep 51\n");
        room.until("it runs", |room| !room.desk.stops(later).is_empty());
        assert!(room.desk.change_setting("keep_running", "true"));
        assert_eq!(room.desk.stops_all(), ["sleep 51"]);
    }

    #[test]
    fn after_a_restart_everything_is_there_once() {
        let mut room = Room::lasting();
        let id = room.open("");
        room.type_in(id, "echo one\n");
        room.until("it ran", |room| room.live(id).session.shell().ended == 1);
        let mut room = room.again();
        let session = room.desk.start(id, 80, 24).expect("it is there");
        room.boxes.insert(id, session);
        room.until("it is back", |room| room.live(id).session.is_back());
        room.type_in(id, "echo $((1+1)); sleep 50\n");
        room.until("it prints", |room| room.shows(id, "2"));
        room.close_window();
        room.restart();
        let mut room = room.again();
        assert!(room.desk.live.is_empty());
        room.start(id);
        let rows = room.live(id).session.look(LIMIT).expect("a screen").rows;
        let rows: Vec<_> = rows.iter().map(|row| row.trim_end()).collect();
        let whole = [
            "me> echo one",
            "one",
            "me> echo $((1+1)); sleep 50",
            "2",
            "me>",
        ];
        assert_eq!(rows, whole);
        assert_eq!(room.desk.offer(id).text, "echo $((1+1)); sleep 50");
        // Nobody took it, so it is offered again.
        let mut room = room.again();
        room.start(id);
        room.until("it is back", |room| room.live(id).back);
        assert_eq!(room.desk.offer(id).text, "echo $((1+1)); sleep 50");
    }

    #[test]
    fn a_session_that_was_forgotten_comes_back() {
        let mut room = Room::lasting();
        let id = room.open("موقعي");
        room.type_in(id, "echo he''re\n");
        room.until("it prints", |room| room.shows(id, "here"));
        room.close_window();
        std::fs::remove_file(room.folder.path().join("seaglass/layout.json")).expect("saved");
        let mut room = room.again();
        room.until("its folder is known", |room| {
            room.data(id).folder.ends_with("موقعي")
        });
        assert_eq!(room.desk.layout.focused(), Some(SessionId(id)));
        // New ones get another number.
        assert_ne!(room.open(""), id);
    }

    #[test]
    fn a_shell_that_is_killed_keeps_its_place() {
        let mut room = Room::lasting();
        let id = room.open("");
        room.type_in(id, "kill -HUP $$\n");
        room.until("it ended", |room| room.live(id).session.ending().is_some());
        assert!(!room.desk.is_through(id), "the person may have logged out");
        room.desk.forget_run(id);
        room.start(id);
        room.type_in(id, "exit 3\n");
        room.until("it ended", |room| room.live(id).session.ending().is_some());
        assert!(room.desk.is_through(id));
    }

    #[test]
    fn a_command_from_outside_runs_and_takes_its_session_away() {
        let mut room = Room::new();
        let folder = room.home().join("موقعي");
        let script = "printf '%s|' \"$@\" > ran; read -r _";
        let words = [
            "sh",
            "-c",
            script,
            "sh",
            "a b",
            "it's",
            r"a\'b",
            "$HOME",
            "سطر\n\tآخر",
        ];
        let id = room.errand(&folder, &words, "");
        room.until("it ran", |room| {
            room.live(id).session.shell().running.is_some() && folder.join("ran").exists()
        });
        let ran = || std::fs::read_to_string(folder.join("ran")).unwrap_or_default();
        room.until("its words", |_| ran() == "a b|it's|a\\'b|$HOME|سطر\n\tآخر|");
        assert!(room.live(id).session.ending().is_none());
        room.type_in(id, "\n");
        room.until("it left", |room| room.live(id).session.ending().is_some());
        assert!(room.desk.is_through(id));
    }

    #[test]
    fn a_command_from_outside_that_fails_stays_to_be_read() {
        let mut room = Room::new();
        let id = room.errand(&room.home(), &["ls", "/not there"], "القائمة");
        assert_eq!(room.data(id).name, "القائمة");
        room.until("it failed", |room| {
            let shell = room.live(id).session.shell();
            shell.ended == 1 && shell.at_prompt
        });
        room.until("it is known", |room| room.live(id).leaves.is_none());
        // What the person runs there later is theirs.
        room.type_in(id, "true\n");
        room.until("theirs", |room| room.live(id).session.shell().ended == 2);
        room.until("a prompt", |room| room.live(id).session.shell().at_prompt);
        assert!(room.live(id).session.ending().is_none());
    }

    #[test]
    fn a_missing_folder_opens_the_nearest_one() {
        let mut room = Room::new();
        let id = room.open("موقعي/src");
        let missing = room.home().join("موقعي/src");
        let mut room = room.again();
        std::fs::remove_dir(&missing).expect("removed");
        room.start(id);
        // It may only be a disk that is not there today.
        assert_eq!(room.data(id).folder, missing.to_string_lossy());
        room.type_in(id, "touch here\n");
        let folder = room.home().join("موقعي");
        room.until("it moved", |room| {
            room.data(id).folder == folder.to_string_lossy() && folder.join("here").exists()
        });
        assert_eq!(
            nearest(Path::new("/nothing/here"), &room.home()),
            room.home()
        );
        assert_eq!(nearest(Path::new("/"), &room.home()), Path::new("/"));
    }

    #[test]
    fn a_row_tells_the_branch_and_if_wanted_the_last_line() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        let git = room.home().join("موقعي/.git");
        std::fs::create_dir(&git).expect("made");
        std::fs::write(git.join("HEAD"), "ref: refs/heads/القائمة\n").expect("written");
        room.type_in(id, "echo تم; echo; false\n");
        room.until("it failed", |room| room.data(id).state == StateKind::Failed);
        room.until("the branch", |room| room.data(id).branch == "القائمة");
        assert_eq!(room.data(id).line, "");
        let config = room.folder.path().join("config/seaglass/settings.toml");
        std::fs::write(config, "row_lines = 3\n").expect("written");
        room.until("the details", |room| {
            let data = room.data(id);
            (data.branch.as_str(), data.line.as_str()) == ("القائمة", "تم")
        });
    }

    #[test]
    fn a_row_tells_what_ran_and_since_when() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        let other = room.open("");
        room.type_in(id, "echo one | grep two\n");
        room.until("it failed", |room| room.data(id).state == StateKind::Failed);
        let data = room.data(id);
        assert_eq!(
            (data.last.as_str(), data.minutes),
            ("echo one | grep two", 0)
        );
        // What went well in sight is only the last thing that ran there.
        room.desk.show(id);
        room.type_in(id, "echo three\n");
        room.until("it is quiet", |room| room.data(id).last == "echo three");
        let data = room.data(id);
        assert_eq!((data.name.as_str(), data.minutes), ("", -1));
        assert_eq!(
            (room.data(other).last.as_str(), room.data(other).minutes),
            ("", -1)
        );
        // By their places in the sidebar, where "Other" comes last.
        assert_eq!(
            [1, 2, 3, 0].map(|place| room.desk.session_at(place)),
            [id, other, 0, 0]
        );
    }

    /// A line of a conversation, as Claude Code saves it.
    fn said(who: &str, block: &str) -> String {
        format!(r#"{{"type":"{who}","cwd":"/","message":{{"content":[{block}]}}}}"#) + "\n"
    }

    fn text(words: &str) -> String {
        format!(r#"{{"type":"text","text":"{words}"}}"#)
    }

    impl Room {
        /// Saves a conversation that changed some minutes ago.
        fn save_talk(&self, id: &str, talk: &str, minutes: u64) {
            let folder = self.home().join(".claude-work/projects/x");
            std::fs::create_dir_all(&folder).expect("made");
            let file = folder.join(format!("{id}.jsonl"));
            std::fs::write(&file, talk).expect("written");
            let at = SystemTime::now() - Duration::from_secs(minutes * 60 + 5);
            let opened = std::fs::File::options().append(true).open(&file);
            opened
                .and_then(|file| file.set_modified(at))
                .expect("dated");
        }
    }

    #[test]
    fn a_row_says_what_claude_said_does_and_asks() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        let words = |room: &Room| {
            let data = room.data(id);
            (data.words_kind, data.words)
        };
        let is = |kind, text: &str| (kind, text.to_owned());
        let mut talk = said("user", &text("أصلح القائمة"));
        room.save_talk(ID, &talk, 0);
        room.until("the message", |room| {
            words(room) == is(WordsKind::Asked, "أصلح القائمة")
        });
        talk += &said(
            "assistant",
            r#"{"type":"tool_use","id":"a","name":"Bash","input":{"command":"npm test","description":"Run the tests"}}"#,
        );
        room.save_talk(ID, &talk, 0);
        room.claude_does(id, "busy", StateKind::Working);
        room.until("the step", |room| {
            words(room) == is(WordsKind::Said, "Run the tests")
        });
        room.claude_does(id, "waiting", StateKind::NeedsYou);
        assert_eq!(words(&room), is(WordsKind::Command, "npm test"));
        talk += &said("assistant", &text("نجحت كلها.\\n\\n**هل أنشرها؟**"));
        room.save_talk(ID, &talk, 130);
        room.claude_does(id, "idle", StateKind::Idle);
        room.until("the end", |room| {
            words(room) == is(WordsKind::Said, "هل أنشرها؟")
        });
        // At rest, it tells since when.
        assert_eq!(room.data(id).minutes, 130);
        // So does one that nobody has woken up yet.
        let mut room = room.again();
        room.until("the end again", |room| {
            words(room) == is(WordsKind::Said, "هل أنشرها؟")
        });
        let data = room.data(id);
        assert_eq!((data.minutes, data.full), (130, 0));
    }

    #[test]
    fn a_server_shows_its_address_while_it_runs() {
        let mut room = Room::new();
        let id = room.open("");
        room.type_in(id, "echo at http://localhost:4000/\n");
        room.until("it is said", |room| room.data(id).last.starts_with("echo"));
        // What another command printed is not its address.
        room.type_in(
            id,
            "read line; echo on http://0.0.0.0:4321/; seq 90; read line\n",
        );
        room.until("it runs", |room| room.data(id).state == StateKind::Working);
        for _ in 0..3 {
            std::thread::sleep(Duration::from_millis(40));
            room.desk.tick(true);
            assert_eq!(room.data(id).address, "");
        }
        room.type_in(id, "\n");
        // It would have to be seen before it is gone from the last lines.
        room.live(id).session.send(Command::Glance);
        room.type_in(id, "\n");
        room.until("it has ended", |room| {
            room.data(id).state == StateKind::Idle
        });
        assert_eq!(room.data(id).address, "");
        room.type_in(id, "echo on http://0.0.0.0:4321/; read line\n");
        room.until("the address", |room| {
            room.data(id).address == "http://localhost:4321/"
        });
        room.type_in(id, "\n");
        room.until("it has ended", |room| room.data(id).address.is_empty());
    }

    #[test]
    fn conversations_that_are_not_open_are_listed() {
        let mut room = Room::new();
        let other = "3f2b8c1e-0000-4000-8000-000000000002";
        let folder = room.home().join("موقعي");
        let project = room.desk.change(|layout| layout.add_project(&folder)).0;
        let line = said("user", &text("الألوان"));
        let here = line.replace(r#""cwd":"/""#, &format!(r#""cwd":"{}""#, folder.display()));
        room.save_talk(ID, &here, 300);
        room.save_talk(other, &line, 3);
        // It reads what is new when it begins.
        let mut room = room.again();
        let names = |room: &Room| -> Vec<String> {
            let earlier = room.desk.view().earlier.into_iter();
            earlier.map(|talk| talk.name.id).collect()
        };
        room.until("both", |room| names(room) == [other, ID]);
        let first = room.desk.view().earlier.remove(1);
        assert_eq!(
            (first.title.as_str(), first.project, first.minutes),
            ("الألوان", project, 300)
        );
        // One press goes on with it, and it is open then.
        let id = room.desk.resume(&first.name, &first.folder);
        room.start(id);
        room.until("it runs", |room| names(room) == [other]);
        room.desk.set_earlier_folded(true);
        assert!(room.again().desk.view().earlier_folded);
    }

    /// A Codex or an Antigravity that the person talks to.
    const CHAT: &str = include_str!("../tests/chat.sh");

    impl Room {
        /// A session with one of them.
        fn with_chat(command: &str) -> (Self, u32) {
            let mut room = Self::new();
            room.has_chats();
            let id = room.open("موقعي");
            room.type_in(id, &format!("{command}\n"));
            room.until("it is there", |room| room.data(id).talks);
            (room, id)
        }

        /// Both can be started there.
        fn has_chats(&self) {
            for name in ["codex", "agy"] {
                let path = self.home().join("bin").join(name);
                std::fs::write(&path, CHAT).expect("written");
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                    .expect("allowed");
            }
        }

        /// The conversation that is held in a session.
        fn held(&self, id: u32) -> Option<(String, String)> {
            let talk = self.desk.conversation(id);
            talk.known.then_some((talk.name.assistant, talk.name.id))
        }
    }

    /// Others than those of the calls. All tests see the programs of each other, and
    /// nowhere else do two conversations have one name.
    const CHATS: [&str; 2] = [
        "0199c002-0000-7000-8000-000000000001",
        "0199c002-0000-7000-8000-000000000002",
    ];

    fn held(command: &str, number: usize) -> Option<(String, String)> {
        Some((command.into(), CHATS[number - 1].into()))
    }

    #[test]
    fn a_session_with_codex_or_antigravity_is_a_chat_too() {
        for (command, name) in [("codex", "Codex"), ("agy", "Antigravity")] {
            let (mut room, id) = Room::with_chat(command);
            assert_eq!((room.held(id), &*room.data(id).name), (None, name));
            assert!(!room.data(id).claude);
            room.type_in(id, "ask Mend the gate\n");
            room.until("its conversation", |room| room.held(id) == held(command, 1));
            room.until("what it is about", |room| {
                room.data(id).name == "Mend the gate"
            });
            room.type_in(id, "title The garden gate\n");
            room.until("its title", |room| room.data(id).name == "The garden gate");
            room.type_in(id, "answer It is mended.\n");
            room.until("its last words", |room| {
                room.data(id).words == "It is mended."
            });
            let talk = room.desk.conversation(id);
            assert_eq!(Path::new(&talk.folder), room.home().join("موقعي"));
            // Another one begins, and is known once it has a message.
            room.type_in(id, "new\n");
            room.until("none", |room| room.held(id).is_none());
            assert_eq!(room.data(id).name, name);
            room.type_in(id, "ask And the fence\n");
            room.until("the other one", |room| room.held(id) == held(command, 2));
            // It can still be read after the program ended.
            room.type_in(id, "quit\n");
            room.until("a prompt", |room| room.live(id).session.shell().at_prompt);
            assert!(!room.data(id).talks);
            assert_eq!(room.held(id), held(command, 2));
        }
    }

    #[test]
    fn the_limits_of_codex_and_antigravity_are_told() {
        let (mut room, id) = Room::with_chat("agy");
        room.until("its limits", |room| room.desk.view().limits.len() == 2);
        let limits = room.desk.view().limits;
        assert_eq!(
            (&*limits[0].assistant, &*limits[0].name),
            ("agy", "session")
        );
        assert_eq!((limits[0].used, limits[1].used), (2, 10));
        assert!(limits[0].renews > 0 && limits[0].told == 0);
        // Antigravity is asked only while it runs.
        room.type_in(id, "quit\n");
        room.until("none", |room| room.desk.view().limits.is_empty());

        let (mut room, id) = Room::with_chat("codex");
        room.type_in(id, "ask Mend the gate\n");
        room.until("its conversation", |room| room.held(id) == held("codex", 1));
        room.type_in(id, "used 61280 12 40\n");
        room.until("how full it is", |room| room.data(id).full == 20);
        room.desk.refresh_limits();
        room.until("its limits", |room| room.desk.view().limits.len() == 2);
        let limits = room.desk.view().limits;
        assert_eq!((&*limits[1].assistant, &*limits[1].name), ("codex", "week"));
        assert_eq!((limits[0].used, limits[1].used), (12, 40));
        assert!(limits[0].told > 0);
        assert_eq!(limits[0].account, "");
        // Others call it, so its limits matter without a session of its own.
        room.type_in(id, "quit\n");
        room.until("a prompt", |room| room.live(id).session.shell().at_prompt);
        assert_eq!(room.desk.view().limits.len(), 2);
        assert!(room.desk.change_setting("claude_limits", "false"));
        room.until("none", |room| room.desk.view().limits.is_empty());
    }

    #[test]
    fn codex_and_antigravity_are_offered_again() {
        for (command, line) in [
            ("codex", "env -u CODEX_HOME codex resume"),
            ("agy", "agy --conversation"),
        ] {
            let (mut room, id) = Room::with_chat(command);
            room.type_in(id, "ask Mend the gate\n");
            room.until("what it is about", |room| {
                room.held(id) == held(command, 1) && room.data(id).name == "Mend the gate"
            });
            let mut room = room.again();
            assert_eq!(room.data(id).name, "Mend the gate");
            assert_eq!(room.data(id).assistant, command);
            assert_eq!(room.held(id), held(command, 1));
            room.start(id);
            let offer = room.desk.offer(id);
            assert_eq!(
                (offer.kind, &*offer.text),
                (OfferKind::Talk, "Mend the gate")
            );
            room.desk.accept(id);
            let line = format!("{line} {}", CHATS[0]);
            room.until("it runs", |room| {
                room.live(id).session.shell().running.as_deref() == Some(&line)
            });
            // It is known from its beginning on.
            room.until("the same one", |room| {
                room.data(id).talks && room.held(id) == held(command, 1)
            });
            // Its record is gone: then nothing is offered.
            let mut room = room.again();
            for folder in [".codex/sessions", ".gemini/antigravity-cli/brain"] {
                let _none = std::fs::remove_dir_all(room.home().join(folder));
            }
            room.start(id);
            assert_eq!(room.desk.offer(id).kind, OfferKind::None);
        }
    }

    #[test]
    fn a_window_that_comes_back_knows_what_codex_holds() {
        let mut room = Room::lasting();
        let path = room.home().join("bin/codex");
        std::fs::write(&path, CHAT).expect("written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("allowed");
        let id = room.open("موقعي");
        room.type_in(id, "codex\n");
        room.type_in(id, "ask Mend the gate\n");
        room.until("its conversation", |room| room.held(id) == held("codex", 1));
        room.type_in(id, "answer It is mended.\n");
        room.until("it is done", |room| room.data(id).words == "It is mended.");
        let mut room = room.again();
        room.until("the same one", |room| {
            room.data(id).talks && room.data(id).words == "It is mended."
        });
        assert_eq!(room.held(id), held("codex", 1));
    }

    #[test]
    fn a_window_that_comes_back_does_not_take_the_one_codex_was_started_with() {
        let mut room = Room::lasting();
        room.has_chats();
        let id = room.open("موقعي");
        room.type_in(id, "codex\n");
        room.type_in(id, "ask Mend the gate\n");
        room.until("its conversation", |room| room.held(id) == held("codex", 1));
        room.type_in(id, "quit\n");
        room.until("a prompt", |room| room.live(id).session.shell().at_prompt);
        room.type_in(id, &format!("codex resume {}\n", CHATS[0]));
        room.until("the same one", |room| {
            room.data(id).talks && room.held(id) == held("codex", 1)
        });
        room.type_in(id, "ask Is it open?\n");
        room.until("its title", |room| room.data(id).name == "Mend the gate");
        room.type_in(id, "answer It is.\n");
        room.until("its words", |room| room.data(id).words == "It is.");
        room.type_in(id, "new\n");
        room.until("none", |room| room.held(id).is_none());
        let mut room = room.again();
        room.until("it is there", |room| room.data(id).talks);
        // Long enough for the thread that looks.
        for _ in 0..30 {
            room.desk.tick(true);
            assert_eq!(room.held(id), None);
            std::thread::sleep(Duration::from_millis(50));
        }
        room.type_in(id, "ask And the fence\n");
        room.until("the other one", |room| room.held(id) == held("codex", 2));
    }

    #[test]
    fn what_was_put_aside_is_still_known_when_it_is_in_front_again() {
        let (mut room, id) = Room::with_chat("codex");
        room.type_in(id, "ask Mend the gate\n");
        room.until("its conversation", |room| room.held(id) == held("codex", 1));
        room.type_in(id, "quit\n");
        room.until("a prompt", |room| room.live(id).session.shell().at_prompt);
        room.type_in(id, &format!("codex resume {}\n", CHATS[0]));
        room.until("the same one", |room| {
            room.data(id).talks && room.held(id) == held("codex", 1)
        });
        // Another one begins in it. Then it is put aside with Ctrl+Z.
        room.type_in(id, "new\n");
        room.until("none", |room| room.held(id).is_none());
        // Nobody asks twice within a moment.
        std::thread::sleep(Duration::from_millis(500));
        room.type_in(id, "ask And the fence\n");
        room.until("the other one", |room| room.held(id) == held("codex", 2));
        for _ in 0..2 {
            room.type_in(id, "\u{1a}");
            room.until("a prompt", |room| {
                room.live(id).session.shell().at_prompt && !room.data(id).talks
            });
            room.type_in(id, "fg\n");
            room.until("it is in front", |room| room.data(id).talks);
            assert_eq!(room.held(id), held("codex", 2));
            for _ in 0..20 {
                room.desk.tick(true);
                std::thread::sleep(Duration::from_millis(50));
            }
            assert_eq!(room.held(id), held("codex", 2));
        }
    }

    #[test]
    fn codex_keeps_its_conversation_while_it_asks() {
        let (mut room, id) = Room::with_chat("codex");
        room.type_in(id, "ask Mend the gate\n");
        room.until("its conversation", |room| room.held(id) == held("codex", 1));
        room.type_in(id, "permission\n");
        room.until("it asks", |room| room.data(id).state == StateKind::NeedsYou);
        let stays = |room: &mut Room, what: &str| {
            for _ in 0..30 {
                room.desk.tick(true);
                assert_eq!(room.held(id), held("codex", 1), "{what}");
                assert_eq!(room.data(id).name, "Mend the gate", "{what}");
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        stays(&mut room, "while it asks");
        room.type_in(id, "allowed\n");
        room.until("it works", |room| room.data(id).state == StateKind::Working);
        stays(&mut room, "after the answer");
    }

    #[test]
    fn another_ai_in_the_session_does_not_answer_with_the_words_of_codex() {
        let (mut room, id) = Room::with_chat("codex");
        room.type_in(id, "ask Mend the gate\n");
        room.until("its conversation", |room| room.held(id) == held("codex", 1));
        room.type_in(id, "quit\n");
        room.until("a prompt", |room| room.live(id).session.shell().at_prompt);
        // It can still be read.
        assert_eq!(room.held(id), held("codex", 1));
        room.type_in(id, "agy\n");
        room.until("the other one", |room| {
            let data = room.data(id);
            data.talks && data.name == "Antigravity"
        });
        assert_eq!(room.held(id), None);
    }

    #[test]
    fn two_sessions_with_codex_are_told_apart() {
        let (mut room, one) = Room::with_chat("codex");
        let other = room.open("موقعي");
        room.type_in(other, "codex\n");
        room.until("the other", |room| room.data(other).talks);
        room.type_in(other, "ask About the fence\n");
        room.until("its conversation", |room| {
            room.held(other) == held("codex", 1)
        });
        assert_eq!(room.held(one), None);
        // Nobody types faster in two sessions, and the stand-in is slow on a busy computer.
        std::thread::sleep(Duration::from_millis(1500));
        room.type_in(one, "ask About the gate\n");
        room.until("the second", |room| room.held(one) == held("codex", 2));
        assert_eq!(room.held(other), held("codex", 1));
    }

    /// A Codex that is called, and answers when it is told to.
    const CODEX: &str = include_str!("../tests/codex.sh");
    const CALLED: [&str; 2] = [
        "0199c001-0000-7000-8000-000000000001",
        "0199c001-0000-7000-8000-000000000002",
    ];

    /// The AIs that were called: how often, how many run, and how many failed.
    fn told(calls: &[CountData]) -> Vec<(&str, u32, u32, u32)> {
        let calls = calls.iter();
        calls
            .map(|one| (&*one.assistant, one.all, one.running, one.failed))
            .collect()
    }

    impl Room {
        /// A session with a Claude Code that can call Codex.
        fn with_codex() -> (Self, u32) {
            let mut room = Self::new();
            let codex = room.home().join("bin/codex");
            std::fs::write(&codex, CODEX).expect("written");
            std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o755))
                .expect("allowed");
            let id = room.open("موقعي");
            room.run_claude(id);
            (room, id)
        }

        /// Ends a call once it waits for that.
        fn end_call(&mut self, called: &str, word: &str) {
            let go = self.home().join(format!("go-{called}"));
            self.until("the call waits", |_| go.exists());
            std::fs::write(go, format!("{word}\n")).expect("told");
        }
    }

    #[test]
    fn a_chat_counts_its_calls() {
        let (mut room, id) = Room::with_codex();
        room.type_in(id, "save\n");
        assert_eq!(told(&room.data(id).calls), []);
        room.type_in(id, &format!("calls {}\n", CALLED[0]));
        room.until("it runs", |room| {
            told(&room.data(id).calls) == [("codex", 1, 1, 0)]
        });
        let data = room.data(id);
        assert_eq!((data.words_kind, &*data.words), (WordsKind::Calls, "1"));
        assert_eq!(data.calls[0].name, "Codex");
        // A question to the person is more important.
        room.claude_does(id, "waiting", StateKind::NeedsYou);
        assert_ne!(room.data(id).words_kind, WordsKind::Calls);
        room.claude_does(id, "busy", StateKind::Working);
        room.end_call(CALLED[0], "answer");
        room.until("its answer", |room| {
            told(&room.data(id).calls) == [("codex", 1, 0, 0)]
        });
        assert_ne!(room.data(id).words_kind, WordsKind::Calls);
        room.type_in(id, &format!("calls {}\n", CALLED[1]));
        room.until("the next one runs", |room| {
            told(&room.data(id).calls) == [("codex", 2, 1, 0)]
        });
        room.end_call(CALLED[1], "fail");
        room.until("it failed", |room| {
            told(&room.data(id).calls) == [("codex", 2, 0, 1)]
        });
        // They are known again before anything runs.
        let mut room = room.again();
        room.until("the next time", |room| {
            told(&room.data(id).calls) == [("codex", 2, 0, 1)]
        });
    }

    #[test]
    fn what_the_person_asks_in_a_call_is_known_as_theirs() {
        let (mut room, id) = Room::with_codex();
        room.type_in(id, &format!("calls {}\n", CALLED[0]));
        room.until("it runs", |room| {
            told(&room.data(id).calls) == [("codex", 1, 1, 0)]
        });
        // Its program stays and could be asked again.
        let stays = room.home().join("stays");
        let made = std::process::Command::new("mkfifo").arg(&stays).status();
        assert!(made.is_ok_and(|made| made.success()));
        room.end_call(CALLED[0], "stay");
        room.until("its answer", |room| {
            told(&room.data(id).calls) == [("codex", 1, 0, 0)]
        });
        // They go on with it in a session of their own.
        std::fs::remove_file(room.home().join(format!("go-{}", CALLED[0]))).expect("removed");
        let other = room.open("");
        room.type_in(other, &format!("codex {}\n", CALLED[0]));
        let name = Name::new(Assistant::Codex, room.home().join(".codex"), CALLED[0]);
        let (name, file) = (
            name.expect("a name"),
            room.folder.path().join("seaglass/calls"),
        );
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("a time");
        let now = i64::try_from(now.as_secs()).expect("a time");
        room.until("it is theirs", |_| {
            let book = calls::Book::open(file.clone());
            book.is_persons(&name, now + 9) && !book.is_persons(&name, now - 900)
        });
        // It is one call as before, and none that runs.
        room.until("nothing runs", |room| {
            told(&room.data(id).calls) == [("codex", 1, 0, 0)]
        });
        assert!(room.data(other).calls.is_empty());
        room.end_call(CALLED[0], "answer");
        std::fs::write(stays, "\n").expect("told");
    }

    #[test]
    fn what_the_person_began_is_no_call_when_a_chat_asks_there() {
        let (mut room, id) = Room::with_codex();
        let folder = room.home().join(".codex/sessions/2027/01/01");
        std::fs::create_dir_all(&folder).expect("made");
        let file = format!("rollout-2027-01-01T10-00-00-{}.jsonl", CALLED[1]);
        let about = r#"{"timestamp":"2027-01-01T10:00:00.000Z","type":"session_meta","payload":{"source":"cli","originator":"codex_cli"}}"#;
        std::fs::write(folder.join(file), format!("{about}\n")).expect("written");
        for called in [CALLED[1], CALLED[0]] {
            room.type_in(id, &format!("calls {called}\n"));
            let go = room.home().join(format!("go-{called}"));
            room.until("it runs", |_| go.exists());
        }
        room.until("the other one is seen", |room| {
            !room.data(id).calls.is_empty()
        });
        assert_eq!(told(&room.data(id).calls), [("codex", 1, 1, 0)]);
        for called in CALLED {
            room.end_call(called, "answer");
        }
    }

    #[test]
    fn without_the_setting_no_calls_are_looked_for() {
        let (mut room, id) = Room::with_codex();
        assert!(room.desk.change_setting("calls", "false"));
        room.desk.tick(true);
        room.type_in(id, &format!("calls {}\n", CALLED[0]));
        let go = room.home().join(format!("go-{}", CALLED[0]));
        room.until("it runs", |_| go.exists());
        // Longer than from one look to the next.
        let begin = Instant::now();
        room.until("a look", |_| begin.elapsed() > Duration::from_millis(2500));
        assert!(room.data(id).calls.is_empty());
        // Before it was off, calls of other tests may have been seen.
        let kept = std::fs::read_to_string(room.folder.path().join("seaglass/calls"));
        let home = room.home().display().to_string();
        let is_call = |line: &str| line.contains(CALLED[0]) && line.contains(&home);
        assert!(!kept.unwrap_or_default().lines().any(is_call));
        assert!(room.desk.change_setting("calls", "true"));
        room.until("it is seen", |room| {
            told(&room.data(id).calls) == [("codex", 1, 1, 0)]
        });
        assert!(room.desk.change_setting("calls", "false"));
        room.desk.tick(true);
        assert!(room.data(id).calls.is_empty());
        assert_ne!(room.data(id).words_kind, WordsKind::Calls);
        room.end_call(CALLED[0], "answer");
    }

    #[test]
    fn a_called_claude_is_no_closed_chat_but_counts_for_one() {
        const ASKED: &str = "Look at the three covers of the book and say which is the clearest.";
        let room = Room::new();
        let called = "3f2b8c1e-0000-4000-8000-000000000002";
        let line = |by: &str, who: &str, at: &str, block: &str| {
            let message = format!(r#"{{"stop_reason":"end_turn","content":[{block}]}}"#);
            format!(
                r#"{{"type":"{who}","entrypoint":"{by}","cwd":"/","timestamp":"2026-12-30T{at}:00.000Z","message":{message}}}"#
            ) + "\n"
        };
        let step = format!(
            r#"{{"type":"tool_use","id":"a","name":"Bash","input":{{"command":"claude -p '{ASKED}'"}}}}"#
        );
        let chat = line("cli", "user", "10:00", &text("الأغلفة"))
            + &line("cli", "assistant", "10:01", &step);
        let answer = line("sdk-cli", "user", "10:02", &text(ASKED))
            + &line("sdk-cli", "assistant", "10:03", &text("The first."));
        room.save_talk(ID, &chat, 300);
        room.save_talk(called, &answer, 200);
        // It reads what is new when it begins.
        let mut room = room.again();
        room.until("only the chat", |room| {
            let earlier = room.desk.view().earlier;
            matches!(&*earlier, [one] if one.name.id == ID
                && told(&one.calls) == [("claude", 1, 0, 0)])
        });
    }

    #[test]
    fn a_call_goes_on_where_it_was_made_when_the_person_presses_enter() {
        let mut room = Room::new();
        let name = TalkName {
            assistant: "codex".into(),
            home: room.home().join(".codex").display().to_string(),
            id: CALLED[0].into(),
        };
        let here = room.home().join("موقعي");
        let text = |path: &Path| path.display().to_string();
        let id = room.desk.go_on(&name, &text(&here), "/");
        room.start(id);
        assert_eq!(room.data(id).folder, text(&here));
        let line = format!("env -u CODEX_HOME codex resume {}", CALLED[0]);
        room.until("the line", |room| room.shows(id, &line));
        assert!(room.live(id).session.shell().running.is_none());
        // Its folder is gone: then where the chat is.
        let id = room
            .desk
            .go_on(&name, &text(&here.join("gone")), &text(&here));
        assert_eq!(room.data(id).folder, text(&here));
        let bad = TalkName {
            id: "x; rm -rf y".into(),
            ..name
        };
        assert_eq!(room.desk.go_on(&bad, &text(&here), "/"), 0);
    }

    #[test]
    fn the_times_are_told_again_every_minute() {
        let mut room = Room::new();
        let id = room.open("");
        room.type_in(id, "echo one | grep two\n");
        room.until("it failed", |room| room.data(id).state == StateKind::Failed);
        while room.desk.tick(true).changed {}
        // As if they had been told a minute ago.
        room.desk.aged = 7;
        assert!(room.desk.tick(true).changed);
        assert!(!room.desk.tick(true).changed);
    }

    #[test]
    fn claude_is_offered_again_in_its_account_and_folder() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        room.type_in(id, "save\n");
        room.until("its topic", |room| room.data(id).name == "إصلاح الموقع");
        let saved = room
            .home()
            .join(format!(".claude-work/projects/x/{ID}.jsonl"));
        room.until("it is saved", |_| saved.exists());
        let mut room = room.again();
        assert_eq!(room.data(id).name, "إصلاح الموقع");
        room.start(id);
        let offer = room.desk.offer(id);
        assert_eq!(offer.kind, OfferKind::Talk);
        assert_eq!(offer.text, "إصلاح الموقع");
        room.desk.accept(id);
        assert_eq!(room.desk.offer(id).kind, OfferKind::None);
        let account = room.home().join(".claude-work");
        let line = format!(
            "CLAUDE_CONFIG_DIR='{}' claude --resume {ID}",
            account.display()
        );
        room.until("it runs", |room| {
            room.live(id).session.shell().running.as_deref() == Some(&line)
        });
        room.until("Claude is known", |room| {
            room.live(id).tracker.assistant_known()
        });
        room.type_in(id, "quit\n");
        room.until("it ended", |room| !room.data(id).claude);
        // Typed once and not again.
        assert_eq!(room.live(id).session.shell().ended, 1);
        // Closed by the person: nothing to go on with.
        let mut room = room.again();
        room.start(id);
        assert_eq!(room.desk.offer(id).kind, OfferKind::None);
    }

    #[test]
    fn a_session_knows_the_conversation_held_in_it() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        assert!(!room.desk.conversation(id).known);
        room.run_claude(id);
        let account = room
            .home()
            .join(".claude-work")
            .to_string_lossy()
            .into_owned();
        let is_known = |room: &Room| {
            let talk = room.desk.conversation(id);
            talk.known && talk.name.id == ID && talk.name.home == account
        };
        room.until("a conversation", is_known);
        // It can still be read after it ended, and when the window is opened again.
        room.type_in(id, "save\n");
        room.type_in(id, "quit\n");
        room.until("a prompt", |room| room.live(id).session.shell().at_prompt);
        assert!(is_known(&room));
        room.run_claude(id);
        let room = room.again();
        assert!(is_known(&room));
    }

    #[test]
    fn a_conversation_outlives_a_start_without_its_folder() {
        let mut room = Room::new();
        let id = room.open("موقعي/src");
        room.run_claude(id);
        room.type_in(id, "save\n");
        let saved = (room.home()).join(format!(".claude-work/projects/x/{ID}.jsonl"));
        room.until("it is saved", |_| saved.exists());
        let folder = room.home().join("موقعي/src");
        let mut room = room.again();
        std::fs::remove_dir(&folder).expect("removed");
        room.start(id);
        assert_eq!(room.desk.offer(id).kind, OfferKind::None);
        let mut room = room.again();
        std::fs::create_dir(&folder).expect("made");
        room.start(id);
        assert_eq!(room.desk.offer(id).kind, OfferKind::Talk);
        assert_eq!(room.data(id).folder, folder.to_string_lossy());
    }

    #[test]
    fn a_conversation_goes_on_in_the_usual_account_whatever_the_shell_says() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.type_in(id, "CLAUDE_CONFIG_DIR=~/.claude claude\n");
        room.until("Claude is known", |room| {
            room.live(id).tracker.assistant_known()
        });
        room.type_in(id, "save\n");
        let saved = (room.home()).join(format!(".claude/projects/x/{ID}.jsonl"));
        room.until("it is saved", |_| saved.exists());
        let mut room = room.again();
        std::fs::write(
            room.home().join(".bashrc"),
            "PS1='me> '\nPATH=~/bin:$PATH\nexport CLAUDE_CONFIG_DIR=~/.claude-work\n",
        )
        .expect("written");
        let says = "#!/bin/bash\necho \"${CLAUDE_CONFIG_DIR-usual} $*\" > ~/said\n";
        std::fs::write(room.home().join("bin/claude"), says).expect("written");
        room.start(id);
        room.desk.accept(id);
        room.until("it ran", |room| room.live(id).session.shell().ended == 1);
        let said = std::fs::read_to_string(room.home().join("said")).expect("it ran");
        assert_eq!(said, format!("usual --resume {ID}\n"));
    }

    #[test]
    fn a_claude_somewhere_else_finishes_too() {
        let mut room = Room::new();
        let id = room.open("");
        let says =
            |state: &str| format!("printf '\\e]7501;state={state}:app=claude-code\\e\\\\'; read;");
        let far = format!(
            "#!/bin/bash\n{}{}{}",
            says("working"),
            says("done"),
            says("done")
        );
        let path = room.home().join("bin/far");
        std::fs::write(&path, far).expect("written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("allowed");
        room.type_in(id, "far\n");
        room.until("it works", |room| {
            room.data(id).claude && room.data(id).state == StateKind::Working
        });
        room.open("");
        room.type_in(id, "\n");
        let alerts = room.until("it is done", |room| {
            room.data(id).state == StateKind::Finished
        });
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].kind, AlertKind::ReplyFinished);
        // Nothing of it stays when it is gone.
        room.type_in(id, "\n\n");
        room.until("it ended", |room| room.live(id).session.shell().ended == 1);
        assert!(!room.data(id).claude);
        room.type_in(id, "sleep 50\n");
        room.until("the next command", |room| room.data(id).name == "sleep 50");
        assert_eq!(room.data(id).state, StateKind::Working);
        assert!(!room.data(id).claude);
    }

    #[test]
    fn a_conversation_is_not_forgotten_while_its_file_is_written() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        let files = std::fs::read_dir(room.home().join(".claude-work/sessions"));
        for file in files.expect("a folder").flatten() {
            std::fs::write(file.path(), "").expect("written");
        }
        room.desk.tick(true);
        let place = room.desk.layout.session(SessionId(id)).cloned();
        let conversation = place.and_then(|place| place.talk);
        assert_eq!(conversation.map(|known| known.id).as_deref(), Some(ID));
    }

    #[test]
    fn a_conversation_that_was_never_saved_is_not_offered() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        let mut room = room.again();
        room.start(id);
        assert_eq!(room.desk.offer(id).kind, OfferKind::None);
    }

    #[test]
    fn another_command_is_offered_and_not_run() {
        let mut room = Room::new();
        let (one, two) = (room.open(""), room.open(""));
        for id in [one, two] {
            room.type_in(id, "touch ran; sleep 50\n");
            room.until("it runs", |room| !room.data(id).name.is_empty());
        }
        let mut room = room.again();
        std::fs::remove_file(room.home().join("ran")).expect("it ran before");
        room.start(one);
        room.start(two);
        std::thread::sleep(Duration::from_millis(100));
        assert!(!room.home().join("ran").exists());
        room.desk.dismiss(one);
        assert_eq!(room.desk.offer(one).kind, OfferKind::None);
        room.desk.accept(one);
        room.desk.accept(two);
        room.until("the second runs", |room| !room.data(two).name.is_empty());
        assert_eq!(room.data(one).name, "");
    }

    #[test]
    fn nothing_is_run_behind_text_that_came_another_way() {
        let mut room = Room::new();
        let id = room.open("");
        room.type_in(id, "touch ran; sleep 50\n");
        room.until("it runs", |room| !room.data(id).name.is_empty());
        for text in [
            Command::Input("echo ".into()),
            Command::Paste("echo ".into()),
        ] {
            room = room.again();
            let _gone = std::fs::remove_file(room.home().join("ran")).is_err();
            room.start(id);
            assert_eq!(room.desk.offer(id).kind, OfferKind::Command);
            room.live(id).session.send(text);
            assert_eq!(room.desk.offer(id).kind, OfferKind::None);
            room.desk.accept(id);
            std::thread::sleep(Duration::from_millis(100));
            room.desk.tick(true);
            assert_eq!(room.live(id).session.shell().running, None);
            assert!(!room.home().join("ran").exists());
            // For the next round.
            room.type_in(id, "\u{15}touch ran; sleep 50\n");
            room.until("it runs", |room| !room.data(id).name.is_empty());
        }
    }

    impl Room {
        fn found(&mut self, text: &str, done: impl Fn(&FoundData) -> bool) -> FoundData {
            let begin = Instant::now();
            loop {
                self.desk.search(text, 5, "");
                self.desk.tick(true);
                std::thread::sleep(Duration::from_millis(20));
                let found = self.desk.take_found();
                if found.fresh && found.text == text && done(&found) {
                    return found;
                }
                assert!(begin.elapsed() < LIMIT, "never found: {text}");
            }
        }

        fn has_typed(&self, id: u32) -> String {
            let screen = self.live(id).session.take_screen();
            let lines = screen.map(|screen| screen.lines).unwrap_or_default();
            let last = lines.iter().rfind(|line| line.text.starts_with("me>"));
            last.map(|line| line.text.trim_end().to_owned())
                .unwrap_or_default()
        }
    }

    #[test]
    fn what_ran_and_what_is_there_is_guessed() {
        let mut room = Room::new();
        let id = room.open("");
        room.type_in(id, "touch note.txt\n");
        room.until("it ended", |room| room.live(id).session.shell().ended == 1);
        let mut guess = |line: &str, most: usize| {
            let begin = Instant::now();
            loop {
                room.desk.guess(id, line);
                std::thread::sleep(Duration::from_millis(20));
                let found = room.desk.take_guesses();
                if found.fresh && found.line == line && found.guesses.len() >= most {
                    assert_eq!(found.session, id);
                    let lines = found.guesses.into_iter();
                    return lines.map(|guess| guess.line).collect::<Vec<_>>();
                }
                assert!(begin.elapsed() < LIMIT, "no guesses: {line}");
            }
        };
        assert_eq!(guess("to", 1), ["touch note.txt"]);
        assert_eq!(guess("cat no", 1), ["cat note.txt"]);
        // The same from both is there once.
        assert_eq!(guess("touch no", 1), ["touch note.txt"]);
    }

    #[test]
    fn a_line_runs_unless_it_hides_something() {
        let mut room = Room::new();
        let id = room.open("");
        room.until("it waits", |room| room.live(id).session.shell().at_prompt);
        assert!(room.desk.run_line(id, "touch one\ntouch 'ملف'"));
        room.until("both ran", |room| room.home().join("ملف").exists());
        assert!(room.home().join("one").exists());
        room.until("it waits", |room| room.live(id).session.shell().at_prompt);
        assert!(!room.desk.run_line(id, "touch two\u{202e}"));
        room.desk.put_line(id, "touch three");
        room.until("it stands there", |room| {
            room.has_typed(id).ends_with("touch three")
        });
        std::thread::sleep(Duration::from_millis(50));
        assert!(!room.home().join("three").exists());
    }

    #[test]
    fn a_command_is_found_with_its_folder_and_put_at_the_prompt() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.type_in(id, "touch تقرير.txt\n");
        let found = room.found("تقرير", |found| !found.commands.is_empty());
        let command = &found.commands[0];
        assert_eq!(command.line, "touch تقرير.txt");
        let folder = room.home().join("موقعي");
        assert_eq!(command.folder, folder.to_string_lossy());
        assert!(command.at > 0 && !command.failed);
        assert!(command.spans[1].marked);
        std::fs::remove_file(folder.join("تقرير.txt")).expect("it ran");
        assert_eq!(room.desk.put_command(0, &command.line), id);
        room.until("it stands there", |room| {
            room.has_typed(id) == "me> touch تقرير.txt"
        });
        std::thread::sleep(Duration::from_millis(50));
        assert!(!folder.join("تقرير.txt").exists());
        // While something runs, a new session gets it.
        room.type_in(id, "\u{15}sleep 50\n");
        room.until("it runs", |room| room.data(id).name == "sleep 50");
        let other = room.desk.put_command(0, "touch here");
        assert_ne!(other, id);
        room.start(other);
        room.until("it stands there", |room| {
            room.has_typed(other) == "me> touch here"
        });
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(room.live(other).session.shell().ended, 0);
        // A session that is meant gets it, wherever the person is now.
        room.desk.show(id);
        assert_eq!(room.desk.put_command(other, " too"), other);
        room.until("it is there", |room| {
            room.has_typed(other).starts_with("me> touch here too")
        });
    }

    #[test]
    fn a_conversation_goes_on_in_its_folder_and_account() {
        let mut room = Room::new();
        let account = room.home().join(".claude-work");
        let folder = room.home().join("موقعي");
        let said = format!(
            r#"{{"type":"user","cwd":"{}","message":{{"content":"أصلح أحمد الموقع"}}}}"#,
            folder.display()
        );
        std::fs::create_dir_all(account.join("projects/x")).expect("made");
        let file = account.join(format!("projects/x/{ID}.jsonl"));
        std::fs::write(file, said + "\n").expect("written");
        let found = room.found("احمد", |found| !found.talks.is_empty());
        let talk = &found.talks[0];
        assert_eq!((&*talk.name.id, talk.session), (ID, 0));
        assert_eq!(talk.folder, folder.to_string_lossy());
        let id = room.desk.resume(&talk.name, &talk.folder);
        room.start(id);
        room.until("Claude is known", |room| {
            room.live(id).tracker.assistant_known()
        });
        assert_eq!(room.data(id).folder, folder.to_string_lossy());
        // It runs now, so it is only shown.
        room.open("");
        let found = room.found("احمد", |found| !found.talks.is_empty());
        assert_eq!(found.talks[0].session, id);
        assert_eq!(room.desk.resume(&found.talks[0].name, &talk.folder), id);
        assert_eq!(room.desk.view().focused, id);
        assert_eq!(room.desk.view().sessions.len(), 2);
        // After a restart it waits there, and the same way leads to it.
        let mut room = room.again();
        assert_eq!(room.desk.resume(&found.talks[0].name, &talk.folder), id);
        room.start(id);
        room.until("Claude is known", |room| {
            room.live(id).tracker.assistant_known()
        });
    }

    #[test]
    fn claude_starts_with_words_that_wait() {
        let mut room = Room::new();
        let folder = room.home().join("موقعي");
        let project = room.desk.change(|layout| layout.add_project(&folder)).0;
        let account = room.home().join(".claude-work");
        std::fs::create_dir_all(account.join("projects")).expect("a folder");
        room.desk.set_account(project, &account.to_string_lossy());
        let id = room.open("موقعي");
        let new = room.desk.start_claude("أصلح الملف");
        assert_ne!(new, id);
        room.start(new);
        room.until("Claude is known", |room| {
            room.live(new).tracker.assistant_known()
        });
        assert_eq!(room.data(new).folder, room.data(id).folder);
        // They stand in the box, and nothing was sent.
        assert_eq!(room.desk.draft(new), "أصلح الملف");
        assert_eq!(room.desk.draft(id), "");
    }

    #[test]
    fn closing_asks_only_when_something_would_stop() {
        let mut room = Room::new();
        let id = room.open("");
        assert_eq!(room.desk.stops(id), [""; 0]);
        room.run_claude(id);
        assert_eq!(room.desk.stops(id), [""; 0]);
        room.claude_does(id, "busy", StateKind::Working);
        assert_eq!(room.desk.stops(id), ["Claude Code"]);
        room.claude_does(id, "waiting", StateKind::NeedsYou);
        assert_eq!(room.desk.stops(id), ["Claude Code"]);
        room.claude_does(id, "idle", StateKind::Idle);
        assert_eq!(room.desk.stops(id), [""; 0]);
        room.type_in(id, "shell\n");
        room.until("a command goes on", |room| {
            room.desk.stops(id) == ["Claude Code"]
        });
        room.claude_does(id, "strange", StateKind::Idle);
        room.until("nobody knows", |room| {
            !room.live(id).tracker.assistant_known()
        });
        assert_eq!(room.desk.stops(id), ["Claude Code"]);
    }

    #[test]
    fn background_programs_are_named() {
        let mut room = Room::new();
        let id = room.open("");
        room.type_in(id, "sleep 51 &\n");
        room.until("it runs", |room| !room.desk.stops(id).is_empty());
        assert_eq!(room.desk.stops(id), ["sleep"]);
        room.type_in(id, "sleep 52 | cat\n");
        room.until("the other runs", |room| room.desk.stops(id).len() == 2);
        assert!(room.desk.stops_all().contains(&"sleep 52 | cat".to_owned()));
    }

    #[test]
    fn turning_off_saving_deletes_what_was_saved() {
        let mut room = Room::new();
        let folder = room.home().join("موقعي");
        let project = room.desk.change(|layout| layout.add_project(&folder)).0;
        let id = room.open("موقعي");
        let output = (room.folder.path()).join(format!("seaglass/output/{id}"));
        let is_kept = |_: &Room| std::fs::read_dir(&output).is_ok_and(|kept| kept.count() > 0);
        room.type_in(id, "echo one\n");
        room.until("it is kept", is_kept);
        room.desk.set_keeps(project, false);
        room.type_in(id, "echo two\n");
        room.until("it ran", |room| room.live(id).session.shell().ended == 2);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!output.exists());
        room.desk.set_keeps(project, true);
        room.type_in(id, "echo three\n");
        room.until("it is kept again", is_kept);
        let file = room.desk.settings_file.clone();
        std::fs::write(file, "keep_output = false").expect("written");
        room.until("it is gone", |_| !output.exists());
    }

    #[test]
    fn the_sessions_of_a_project_use_its_account() {
        let mut room = Room::new();
        let folder = room.home().join("موقعي");
        let [usual, work] = [".claude", ".claude-work"].map(|name| {
            let account = room.home().join(name);
            std::fs::create_dir_all(account.join("projects")).expect("a folder");
            account.to_string_lossy().into_owned()
        });
        assert_eq!(room.desk.accounts(), [usual.clone(), work.clone()]);
        let project = room.desk.change(|layout| layout.add_project(&folder)).0;
        let (id, other) = (room.open("موقعي"), room.open(""));
        // A shell that is open learns of it, and only there.
        room.desk.set_account(project, &work);
        assert_eq!(room.desk.view().projects[0].account, work);
        let asks = |room: &mut Room, id, told: &str| {
            room.type_in(id, "clear; echo \"[${CLAUDE_CONFIG_DIR-none}]\"\n");
            room.until(told, |room| room.shows(id, &format!("[{told}]")));
        };
        asks(&mut room, id, &work);
        asks(&mut room, other, "none");
        assert_eq!(room.data(id).account, "");
        room.type_in(id, "claude\n");
        room.until("Claude", |room| room.data(id).account == work);
        room.type_in(id, "quit\n");
        room.until("it is gone", |room| room.data(id).account.is_empty());
        // The next time, too.
        let mut room = room.again();
        room.start(id);
        room.start(other);
        asks(&mut room, id, &work);
        // It goes with the project, not with the session.
        room.desk
            .change(|layout| layout.assign(SessionId(other), ProjectId(project)));
        asks(&mut room, other, &work);
        room.desk.set_account(project, "");
        asks(&mut room, id, "none");
        room.desk.set_account(project, &work);
        let told = (room.folder.path()).join(format!("seaglass/accounts/{id}"));
        assert!(told.is_file());
        room.desk.close(id);
        assert!(!told.exists());
    }

    #[test]
    fn a_full_conversation_and_the_limits_are_told() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        room.until("the limits", |room| room.desk.view().limits.len() == 2);
        let limits = room.desk.view().limits;
        assert_eq!((&*limits[0].name, limits[0].used), ("session", 12));
        assert_eq!(limits[1].resets, "Dec 29, 8pm (Asia/Damascus)");
        // With one account, its name says nothing.
        assert_eq!(limits[0].account, "");
        assert_eq!(room.data(id).full, 0);
        room.type_in(id, "full 330\n");
        room.until("nearly full", |room| room.data(id).full == 89);
        let asked = || std::fs::read_to_string(room.home().join("asked")).unwrap_or_default();
        let times = |what: &str| asked().lines().filter(|line| line.contains(what)).count();
        assert_eq!((times("/usage"), times("/context --model opus")), (1, 1));
        // Both are forgotten with the end of Claude Code.
        room.type_in(id, "quit\n");
        room.until("nothing", |room| {
            room.desk.view().limits.is_empty() && room.data(id).full == 0
        });
        // The room of a model is asked for once.
        let mut room = room.again();
        room.start(id);
        room.run_claude(id);
        room.type_in(id, "full 367\n");
        room.until("full", |room| room.data(id).full == 100);
        let asked = std::fs::read_to_string(room.home().join("asked")).expect("asked");
        assert_eq!(asked.matches("/context").count(), 1);
        // Turned off, nothing is asked and nothing shown.
        assert!(room.desk.change_setting("claude_limits", "false"));
        room.until("nothing", |room| {
            room.desk.view().limits.is_empty() && room.data(id).full == 0
        });
    }

    #[test]
    fn a_conversation_is_full_where_claude_code_really_shortens_it() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        room.type_in(id, "full 160\n");
        room.until("by its own answer", |room| room.data(id).full == 43);
        room.type_in(id, "cut 200\n");
        room.type_in(id, "full 160\n");
        room.until("by what happened", |room| room.data(id).full == 80);
        room.type_in(id, "quit\n");
        room.until("nothing", |room| room.data(id).full == 0);
        // It is remembered without the conversation, too.
        let kept = std::fs::read_to_string(room.folder.path().join("seaglass/rooms"));
        let kept = kept.expect("kept");
        assert!(kept.contains("shortened\t") && kept.contains("\t200000\n"));
    }

    #[test]
    fn a_session_that_changes_its_project_is_kept_like_the_others_there() {
        let mut room = Room::new();
        let folder = room.home().join("موقعي");
        let project = room.desk.change(|layout| layout.add_project(&folder)).0;
        room.desk.set_keeps(project, false);
        let id = room.open("");
        let output = (room.folder.path()).join(format!("seaglass/output/{id}"));
        let is_kept = |_: &Room| std::fs::read_dir(&output).is_ok_and(|kept| kept.count() > 0);
        room.type_in(id, "cd موقعي\n");
        room.until("it is kept", |room| {
            is_kept(room) && room.data(id).folder == folder.to_string_lossy()
        });
        room.desk.make_project(id);
        assert_eq!(room.data(id).project, project);
        room.type_in(id, "echo two\n");
        room.until("it ran", |room| room.live(id).session.shell().ended == 2);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!output.exists());
        room.desk.remove_project(project);
        room.type_in(id, "echo three\n");
        room.until("it is kept again", is_kept);
    }

    #[test]
    fn a_session_closed_by_mistake_comes_back_with_its_output() {
        let mut room = Room::new();
        assert_eq!(room.desk.reopen(), 0);
        let (one, two) = (room.open("موقعي"), room.open(""));
        room.desk.keep_draft(one, "مرحبا");
        room.type_in(one, "echo hel''lo; sleep 50\n");
        room.until("it runs", |room| !room.data(one).name.is_empty());
        room.desk
            .change(|layout| layout.rename(SessionId(one), "server"));
        let output = (room.folder.path()).join(format!("seaglass/output/{one}"));
        room.desk.close(one);
        room.desk.close(two);
        assert!(!output.exists(), "nothing of it is on the disk");
        assert!(room.desk.view().can_reopen);
        // The last one first.
        assert_eq!(room.desk.reopen(), two);
        assert_eq!(room.desk.reopen(), one);
        assert!(!room.desk.view().can_reopen);
        assert_eq!(room.data(one).name, "server");
        assert_eq!(room.desk.draft(one), "مرحبا");
        assert_eq!(
            room.data(one).folder,
            room.home().join("موقعي").to_string_lossy()
        );
        room.start(one);
        assert!(room.shows(one, "hello"));
        // What ran there is offered, not run.
        assert_eq!(room.desk.offer(one).kind, OfferKind::Command);
    }

    #[test]
    fn a_closed_conversation_with_claude_comes_back() {
        let mut room = Room::new();
        let id = room.open("موقعي");
        room.run_claude(id);
        room.type_in(id, "save\n");
        let saved = (room.home()).join(format!(".claude-work/projects/x/{ID}.jsonl"));
        room.until("it is saved", |_| saved.exists());
        room.desk.close(id);
        assert_eq!(room.desk.reopen(), id);
        room.start(id);
        assert_eq!(room.desk.offer(id).kind, OfferKind::Talk);
    }

    #[test]
    fn where_nothing_is_kept_only_the_place_comes_back() {
        let mut room = Room::new();
        room.desk.change_setting("keep_output", "false");
        let id = room.open("");
        room.type_in(id, "echo hel''lo\n");
        room.until("it is said", |room| room.shows(id, "hello"));
        room.desk.close(id);
        assert_eq!(room.desk.reopen(), id);
        room.start(id);
        assert!(!room.shows(id, "hello"));
    }

    #[test]
    fn a_closed_session_leaves_nothing_behind() {
        let mut room = Room::new();
        let (one, two) = (room.open(""), room.open(""));
        room.type_in(one, "echo secret\n");
        let output = (room.folder.path()).join(format!("seaglass/output/{one}"));
        room.until("it is kept", |_| output.exists());
        room.desk.close(one);
        assert!(!output.exists());
        let view = room.desk.view();
        assert_eq!((view.sessions.len(), view.focused), (1, two));
    }

    #[test]
    fn a_shell_that_never_worked_stays_with_its_words() {
        let mut room = Room::new();
        let id = room.open("");
        room.type_in(id, "exit 3\n");
        room.until("it ended", |room| room.live(id).session.ending().is_some());
        assert!(room.desk.is_through(id));
        room.desk.shell = vec!["/bin/sh".into(), "-c".into(), "exit 3".into()];
        let id = room.desk.open_session();
        let session = room.desk.start(id, 80, 24).expect("it starts");
        room.until("it ended", |room| room.live(id).session.ending().is_some());
        assert!(!room.desk.is_through(id));
        drop(session);
        room.desk.forget_run(id);
        assert!(room.desk.start(id, 80, 24).is_ok());
    }

    #[test]
    fn new_sessions_open_where_one_expects() {
        let mut room = Room::new();
        let site = room.home().join("موقعي");
        let project = room.desk.change(|layout| layout.add_project(&site)).0;
        let id = room.open("موقعي/src");
        assert_eq!(room.data(id).project, project);
        assert!(!room.data(id).offers_project);
        let split = room.desk.split();
        assert_eq!(room.data(split).folder, room.data(id).folder);
        assert_eq!(room.desk.view().shown, [id, split]);
        let new = room.desk.open_session();
        assert_eq!(room.data(new).folder, site.to_string_lossy());
        assert_eq!(room.desk.view().shown, [new]);
        let other = room.open("bin");
        assert!(room.data(other).offers_project);
        room.desk.make_project(other);
        let view = room.desk.view();
        assert_eq!(view.projects.len(), 2);
        assert_eq!(view.projects[1].name, "bin");
        assert_eq!(room.data(other).project, view.projects[1].id);
        let at_home = room.open("");
        assert!(!room.data(at_home).offers_project);
    }

    impl Room {
        fn settings_file(&self) -> PathBuf {
            self.folder.path().join("config/seaglass/settings.toml")
        }

        fn setting_lines(&self) -> String {
            std::fs::read_to_string(self.settings_file()).expect("there")
        }
    }

    #[test]
    fn settings_are_saved_brought_back_and_usual_again() {
        let mut room = Room::new();
        assert!(room.desk.change_setting("beginning", "\"known\""));
        assert!(room.desk.change_setting("alerts", "false"));
        assert!(room.desk.change_keys(ActKind::Split, "Alt+S"));
        room.desk.change_text_size(2.0);
        let mine = room.desk.settings_text();
        assert_eq!(mine, room.setting_lines());

        let usual = room.desk.usual_settings();
        assert!(room.desk.weigh_settings(&usual) == Weight::Fine);
        assert!(room.desk.replace_settings(&usual));
        assert_eq!(room.setting_lines(), usual);
        let now = room.desk.settings();
        assert!(now.alerts && (now.text_size - now.chosen_size).abs() < 0.01);
        assert_eq!(room.desk.keys_of(ActKind::Split), "Ctrl+Shift+D");
        // Whoever knows terminals is not asked again.
        assert_eq!(room.desk.beginning(), "known");

        assert!(room.desk.replace_settings(&mine));
        assert!(!room.desk.settings().alerts);
        assert_eq!(room.desk.keys_of(ActKind::Split), "Alt+S");

        // Something else is no settings file, and changes nothing.
        for text in ["", "# mine", "colour = 1", "{\"a\": 1}", "\0\0"] {
            assert!(room.desk.weigh_settings(text) == Weight::Wrong, "{text}");
            assert!(!room.desk.replace_settings(text));
        }
        assert_eq!(room.setting_lines(), mine);
        let deletes = "keep_output = false\n";
        assert!(room.desk.weigh_settings(deletes) == Weight::Forgets);
        assert!(room.desk.replace_settings(deletes));
        assert!(room.desk.weigh_settings(deletes) == Weight::Fine);
    }

    #[test]
    fn keys_are_given_and_taken() {
        let mut room = Room::new();
        assert_eq!(usual_keys(ActKind::Find), "Ctrl+Shift+F");
        assert!(can_have_keys(ActKind::Find) && !can_have_keys(ActKind::None));
        // The place of F, first alone and then with others.
        assert_eq!(key_name(33, false, false, false, false), "");
        assert_eq!(key_name(33, true, false, false, false), "");
        assert_eq!(key_name(33, true, true, false, false), "Ctrl+Shift+F");
        assert!(room.desk.change_keys(ActKind::Split, "Ctrl+Shift+F"));
        assert_eq!(room.desk.act(33, true, true, false, false), ActKind::Split);
        assert_eq!(room.desk.keys_of(ActKind::Find), "");
        assert!(
            room.desk
                .notices
                .iter()
                .all(|notice| notice.kind != NoticeKind::Settings)
        );
        assert!(
            room.desk
                .change_keys(ActKind::Find, &usual_keys(ActKind::Split))
        );
        assert_eq!(room.desk.act(32, true, true, false, false), ActKind::Find);
        assert!(room.desk.change_keys(ActKind::Find, ""));
        assert_eq!(room.desk.keys_of(ActKind::Find), "");
        assert!(!room.desk.change_keys(ActKind::Find, "F"));
        assert!(!room.desk.change_keys(ActKind::None, "F5"));
        assert!(
            room.desk
                .notices
                .iter()
                .all(|notice| notice.kind != NoticeKind::Settings)
        );
    }

    #[test]
    fn a_setting_is_changed_in_the_file() {
        let mut room = Room::new();
        let before = room.setting_lines();
        assert!(room.desk.change_setting("theme", "\"night\""));
        assert!(room.desk.settings().night);
        assert_eq!(room.desk.settings().tint, Tint::Smoke);
        assert_eq!(
            room.setting_lines(),
            before.replace("theme = \"system\"", "theme = \"night\"")
        );
        for (name, value) in [
            ("theme", "\"blue\""),
            ("theme", "1\nalerts = false"),
            ("no", "1"),
        ] {
            assert!(!room.desk.change_setting(name, value), "{value}");
        }
        assert!(room.desk.settings().night);
        // What an editor wrote a moment before stays.
        let text = room.setting_lines() + "\n# mine\n";
        std::fs::write(room.settings_file(), text).expect("written");
        assert!(room.desk.change_setting("glass", "\"blue\""));
        assert_eq!(room.desk.settings().tint, Tint::Blue);
        assert!(room.desk.change_setting("arabic_font", "\"naskh\""));
        let settings = room.desk.settings();
        assert!(settings.naskh && settings.night);
        assert!(room.setting_lines().ends_with("# mine\n"));
        // The file was thrown away.
        std::fs::remove_file(room.settings_file()).expect("gone");
        assert!(room.desk.change_setting("alerts", "false"));
        assert!(room.setting_lines().contains("[keys]"));
        assert!(!room.desk.settings().alerts);
    }

    #[test]
    fn a_settings_file_that_is_a_link_stays_one() {
        let mut room = Room::new();
        let real = room.home().join("dotfiles.toml");
        std::fs::rename(room.settings_file(), &real).expect("moved");
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).expect("allowed");
        std::os::unix::fs::symlink(&real, room.settings_file()).expect("linked");
        assert!(room.desk.change_setting("solid_panels", "true"));
        let about = std::fs::symlink_metadata(room.settings_file()).expect("there");
        assert!(about.is_symlink());
        let about = std::fs::symlink_metadata(&real).expect("there");
        assert_eq!((about.is_file(), about.mode() & 0o777), (true, 0o600));
        let text = std::fs::read_to_string(&real).expect("there");
        assert!(text.contains("solid_panels = true"));
        assert_eq!(std::fs::read_dir(room.home()).expect("there").count(), 4);
    }

    #[test]
    fn a_link_to_a_file_that_is_away_is_not_replaced() {
        let mut room = Room::new();
        let away = room.home().join("disk/dotfiles.toml");
        std::fs::remove_file(room.settings_file()).expect("removed");
        std::os::unix::fs::symlink(&away, room.settings_file()).expect("linked");
        assert!(!room.desk.change_setting("alerts", "false"));
        assert_eq!(
            room.desk.take_notices()[0].kind,
            NoticeKind::SettingsNotSaved
        );
        assert_eq!(
            std::fs::read_link(room.settings_file()).expect("a link"),
            away
        );
    }

    #[test]
    fn a_settings_file_that_can_not_be_written_is_told() {
        let mut room = Room::new();
        let before = room.setting_lines();
        let allow = |file: &Path, mode| {
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode)).expect("allowed");
        };
        let file = room.settings_file();
        let folder = file.parent().expect("a folder").to_owned();
        for (place, mode) in [(&file, 0o400), (&folder, 0o500)] {
            allow(place, mode);
            assert!(!room.desk.change_setting("alerts", "false"));
            let notices = room.desk.take_notices();
            assert_eq!(notices.len(), 1);
            assert_eq!(notices[0].kind, NoticeKind::SettingsNotSaved);
            allow(place, 0o700);
        }
        let strange = b"theme = \"day\" # \xff\n";
        std::fs::write(&file, strange).expect("written");
        assert!(!room.desk.change_setting("alerts", "false"));
        assert_eq!(std::fs::read(&file).expect("there"), strange);
        std::fs::write(&file, &before).expect("written");
        assert!(room.desk.change_setting("alerts", "false"));
        assert_eq!(
            room.setting_lines(),
            before.replace("alerts = true", "alerts = false")
        );
    }

    #[test]
    fn another_size_in_the_settings_ends_the_zoom() {
        let mut room = Room::new();
        room.desk.change_text_size(2.0);
        // Anything else in the file doesn't.
        assert!(room.desk.change_setting("alerts", "false"));
        assert_eq!(room.desk.settings().text_size, 19.0);
        assert!(room.desk.change_setting("text_size", "14"));
        assert_eq!(room.desk.settings().text_size, 14.0);
        room.desk.change_text_size(3.0);
        assert!(room.desk.change_setting("text_size", "14"));
        assert_eq!(room.desk.settings().text_size, 14.0);
        room.desk.change_text_size(1.0);
        assert_eq!(room.desk.settings().text_size, 15.0);
        // Also when it was changed while the window was closed.
        let text = room.setting_lines();
        let file = room.settings_file();
        let mut room = room.again();
        assert_eq!(room.desk.settings().text_size, 15.0);
        room.desk.quit(false);
        std::fs::write(file, text.replace("size = 14", "size = 20")).expect("written");
        let room = room.again();
        assert_eq!(room.desk.settings().text_size, 20.0);
    }

    #[test]
    fn the_size_of_the_letters_comes_back() {
        let mut room = Room::new();
        assert_eq!(room.desk.settings().text_size, 17.0);
        room.desk.change_text_size(2.0);
        let mut room = room.again();
        assert_eq!(room.desk.settings().text_size, 19.0);
        room.desk.change_text_size(0.0);
        assert_eq!(room.desk.settings().text_size, 17.0);
        assert_eq!(room.desk.keys_of(ActKind::Split), "Ctrl+Shift+D");
        assert_eq!(room.desk.act(32, true, true, false, false), ActKind::Split);
    }

    /// A desk with these settings, and a session in it.
    fn beginner(settings: &str) -> (Room, u32) {
        let mut room = Room::new();
        let file = room.folder.path().join("config/seaglass/settings.toml");
        std::fs::write(&file, settings).expect("written");
        room.until("the settings", |room| room.desk.follows());
        let id = room.open("موقعي");
        (room, id)
    }

    fn typed(room: &Room, id: u32) -> String {
        let shown = room.live(id).session.look(TO_READ);
        let typed = shown.and_then(|shown| shown.typed);
        typed.map(|typed| typed.text).unwrap_or_default()
    }

    #[test]
    fn a_beginner_is_told_what_happens() {
        let (mut room, id) = beginner("guide = true");
        let kind = |room: &mut Room, typed: &str| {
            room.desk
                .guide(id, typed, false, &WishData::default(), false)
                .kind
        };
        assert_eq!(kind(&mut room, ""), GuideKind::Idle);
        let guide = room
            .desk
            .guide(id, "ls -a", false, &WishData::default(), true);
        assert_eq!(guide.parts.len(), 2);
        room.type_in(id, "mkdir new\n");
        room.until("it went well", |room| {
            let outcome = &room.live(id).outcome;
            outcome.as_ref().is_some_and(|outcome| outcome.silent)
        });
        assert_eq!(kind(&mut room, ""), GuideKind::Done);
        room.type_in(id, "cat missing\n");
        room.until("it is known why", |room| {
            let outcome = &room.live(id).outcome;
            outcome
                .as_ref()
                .is_some_and(|outcome| outcome.printed.is_some())
        });
        let guide = room.desk.guide(id, "", false, &WishData::default(), false);
        assert_eq!(guide.kind, GuideKind::Failed);
        assert!(guide.words.starts_with("Nothing here has this name"));
        room.type_in(id, "read -s word\n");
        // That it hides can be known before the command is known to run.
        let begin = Instant::now();
        while kind(&mut room, "") != GuideKind::Password {
            assert!(begin.elapsed() < LIMIT, "never came: the password");
            room.desk.tick(true);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn without_the_setting_nothing_is_said() {
        let (mut room, id) = beginner("careful = true");
        assert_eq!(
            room.desk
                .guide(id, "ls", false, &WishData::default(), false),
            GuideData::default()
        );
        let (mut room, id) = beginner("guide = true");
        room.type_in(id, "rm -rf src");
        room.until("it is typed", |room| typed(room, id) == "rm -rf src");
        assert_eq!(room.desk.hold(id, false), HeldCommand::default());
        assert_eq!(
            room.desk
                .guide(id, "", false, &WishData::default(), false)
                .kind,
            GuideKind::Idle
        );
    }

    #[test]
    fn what_is_known_stays_known() {
        let (mut room, id) = beginner("guide = true");
        for _ in 0..5 {
            let before = room.live(id).session.shell().ended;
            room.type_in(id, "ls\n");
            room.until("it ended", |room| {
                room.live(id).session.shell().ended > before && room.live(id).outcome.is_some()
            });
        }
        assert_eq!(
            room.desk
                .guide(id, "ls", false, &WishData::default(), false)
                .kind,
            GuideKind::Nothing
        );
        let mut room = room.again();
        let id = room.open("موقعي");
        assert_eq!(
            room.desk
                .guide(id, "ls", false, &WishData::default(), false)
                .kind,
            GuideKind::Nothing
        );
        room.desk.forget_learned();
        assert_eq!(
            room.desk
                .guide(id, "ls", false, &WishData::default(), false)
                .kind,
            GuideKind::Typing
        );
    }

    #[test]
    fn a_command_that_cannot_be_undone_waits() {
        let (mut room, id) = beginner("careful = true");
        std::fs::write(room.home().join("موقعي/src/a.ts"), "x").expect("written");
        room.type_in(id, "ls src");
        room.until("it is typed", |room| typed(room, id) == "ls src");
        assert!(!room.desk.hold(id, false).held);
        room.type_in(id, "\x15rm -r src");
        room.until("it is typed", |room| typed(room, id) == "rm -r src");
        let held = room.desk.hold(id, false);
        assert!(held.held && !held.grave);
        assert_eq!(held.title, "This deletes 1 file and 1 folder for good.");
        if is_installed("gio") {
            assert_eq!(held.safer, "gio trash -- src");
        }
        // Nothing has happened, and another line can take its place.
        room.desk.put_instead(id, "echo safe");
        room.until("it is there", |room| typed(room, id) == "echo safe");
        assert!(room.home().join("موقعي/src/a.ts").exists());
    }

    /// A session among files with something in them, and what is said about a
    /// line there, without the signs around names.
    fn among_files() -> (Room, u32) {
        let (room, id) = beginner("careful = true");
        let folder = room.home().join("موقعي");
        for name in ["old", "keep"] {
            std::fs::create_dir_all(folder.join(name)).expect("made");
        }
        for name in [
            "notes.txt",
            "other.txt",
            "old/a.txt",
            "keep/b.txt",
            "keep/c.txt",
        ] {
            std::fs::write(folder.join(name), "words").expect("written");
        }
        (room, id)
    }

    fn warned(room: &Room, id: u32, line: &str) -> (bool, Option<String>, String) {
        let told = room.desk.danger_of(
            SessionId(id),
            line,
            Tongue::Bash,
            explain::Language::English,
        );
        let (grave, safer, title, _) = told.unwrap_or_default();
        (grave, safer, title.replace(['\u{2068}', '\u{2069}'], ""))
    }

    #[test]
    fn every_danger_of_a_line_is_named() {
        let (room, id) = among_files();
        let everything = "This deletes everything in ~, and the computer may stop working.";
        for (line, grave, title) in [
            (
                "rm notes.txt; rm -rf ~",
                true,
                format!("{everything} It also deletes notes.txt for good."),
            ),
            (
                "git reset --hard && rm -rf ~",
                true,
                format!("{everything} It also throws away changes that Git has not kept."),
            ),
            (
                "echo hi > notes.txt; rm -rf ~",
                true,
                format!("{everything} It also writes over the file notes.txt."),
            ),
            (
                "rm notes.txt && git push --force",
                false,
                "This deletes notes.txt for good. It also replaces what is on the server with yours."
                    .to_owned(),
            ),
        ] {
            assert_eq!(warned(&room, id, line), (grave, None, title), "{line}");
        }
        // What several of them delete is counted together, and all of it can go
        // into the bin.
        let (grave, safer, title) = warned(&room, id, "rm notes.txt && rm -r keep");
        assert_eq!(title, "This deletes 3 files and 1 folder for good.");
        assert_eq!(
            (grave, safer.as_deref()),
            (false, Some("gio trash -- notes.txt && gio trash -- keep"))
        );
    }

    #[test]
    fn the_folder_a_line_goes_to_counts() {
        let (room, id) = among_files();
        let title = |line: &str| warned(&room, id, line).2;
        for line in ["cd old && rm -rf *", "cd old; rm *"] {
            assert_eq!(title(line), "This deletes 1 file for good.", "{line}");
        }
        assert_eq!(title("cd keep && rm *"), "This deletes 2 files for good.");
        assert_eq!(
            title("cd old && echo hi > a.txt"),
            "This writes over the file a.txt."
        );
        assert_eq!(title("cd old && echo hi > notes.txt"), "");
        // Nobody knows where these lead, so no number is given.
        for line in [
            "cd \"$X\" && rm -r *",
            "cd - && rm -r *",
            "pushd old; rm -r *",
        ] {
            assert_eq!(title(line), "This deletes * for good.", "{line}");
        }
    }

    #[test]
    fn the_home_folder_is_known_by_all_its_names() {
        let (room, id) = among_files();
        let home = room.home().to_string_lossy().into_owned();
        for (line, name) in [
            ("rm -rf ${HOME}".to_owned(), "${HOME}"),
            ("rm -rf \"${HOME}\"".to_owned(), "${HOME}"),
            ("rm -rf /home/someone".to_owned(), "/home/someone"),
            ("rm -rf /home/someone/".to_owned(), "/home/someone"),
            ("rm -rf ~/.*".to_owned(), "~"),
            ("rm -rf /root".to_owned(), "/root"),
            (format!("rm -rf {home}"), home.as_str()),
            (format!("rm -rf {home}/*"), home.as_str()),
            ("cd ~ && rm -rf *".to_owned(), "~"),
        ] {
            let everything =
                format!("This deletes everything in {name}, and the computer may stop working.");
            assert_eq!(warned(&room, id, &line), (true, None, everything), "{line}");
        }
        assert_eq!(
            warned(&room, id, "rm -rf keep ~").2,
            "This deletes everything in ~, and the computer may stop working. \
             It also deletes 2 files and 1 folder for good."
        );
    }

    #[test]
    fn cutting_a_file_is_told_from_making_it_longer() {
        let (room, id) = among_files();
        for line in [
            "truncate -s 0 notes.txt",
            "truncate --size=0 notes.txt",
            "truncate -s -2 notes.txt",
        ] {
            let told = room.desk.danger_of(
                SessionId(id),
                line,
                Tongue::Bash,
                explain::Language::English,
            );
            let (_, _, title, about) = told.expect(line);
            assert!(title.contains("notes.txt"), "{line}: {title}");
            assert!(!about.contains(">>"), "{line}: {about}");
        }
        for line in [
            "truncate -s +1M notes.txt",
            "truncate -s 1M notes.txt",
            "truncate -s 0 missing.txt",
        ] {
            assert_eq!(warned(&room, id, line).2, "", "{line}");
        }
    }

    #[test]
    fn copying_over_a_file_is_noticed_on_the_disk() {
        let (room, id) = among_files();
        let title = |line: &str| {
            let (grave, safer, title) = warned(&room, id, line);
            assert_eq!((grave, safer), (false, None), "{line}");
            title
        };
        for (line, expected) in [
            (
                "cp old/a.txt other.txt",
                "This replaces the file other.txt.",
            ),
            (
                "mv *.txt old && cp keep/b.txt old/a.txt",
                "This replaces the file old/a.txt.",
            ),
            ("cp -r keep/. keep2 && cp -r keep/* old", ""),
            (
                "cp keep/b.txt keep/c.txt",
                "This replaces the file keep/c.txt.",
            ),
            ("cp other.txt new.txt", ""),
            ("cp other.txt old/", ""),
        ] {
            assert_eq!(title(line), expected, "{line}");
        }
        let folder = room.home().join("موقعي");
        std::fs::create_dir_all(folder.join("copy/keep")).expect("a folder");
        std::fs::write(folder.join("copy/keep/b.txt"), "b").expect("a file");
        assert_eq!(
            title("cp -r keep copy"),
            "This replaces the file copy/keep/b.txt."
        );
        assert_eq!(title("mv keep copy"), "");
        assert_eq!(
            title("bash -c 'cd old && cp ../notes.txt a.txt'"),
            "This replaces the file a.txt."
        );
    }

    #[test]
    fn the_last_lesson_promises_only_what_happens() {
        for (settings, asked) in [
            ("guide = true", false),
            ("guide = true\ncareful = true", true),
        ] {
            let (mut room, id) = beginner(settings);
            let folder = room.desk.begin_practice(false);
            room.type_in(id, &format!("cd {folder}\n"));
            room.until("it is there", |room| {
                let shell = room.live(id).session.shell();
                shell.at_prompt && shell.folder.as_deref() == Some(Path::new(&folder))
            });
            room.desk.learned.put(PRACTICE, 9);
            let told = room.desk.guide(id, "", false, &WishData::default(), false);
            assert!(told.words.starts_with("Lesson 10 "), "{}", told.words);
            assert_eq!(
                told.words.contains("You are asked"),
                asked,
                "{}",
                told.words
            );
        }
    }

    #[test]
    fn a_new_person_is_asked_once() {
        let mut room = Room::new();
        assert!(room.desk.is_first());
        assert!(!room.desk.begin("expert") && room.desk.is_first());
        assert!(room.desk.begin("learn"));
        assert!(!room.desk.is_first());
        let extras = room.desk.settings().extras;
        assert_eq!(extras, ["guide", "careful", "easy_copy", "tasks"]);
        let room = room.again();
        assert!(!room.desk.is_first());
    }

    #[test]
    fn the_lessons_go_on_with_what_is_done() {
        let (mut room, id) = beginner("guide = true\ntasks = true");
        let folder = room.desk.begin_practice(false);
        assert!(folder.ends_with(explain::lessons::FOLDER));
        let asked = WishData::default();
        let words = |room: &mut Room| room.desk.guide(id, "", false, &asked, false).words;
        assert!(!words(&mut room).starts_with("Lesson"));
        for (line, lesson) in [
            (format!("cd {folder}"), "Lesson 1 "),
            ("true".to_owned(), "Lesson 1 "),
            ("ls".to_owned(), "Lesson 2 "),
            ("cat story.txt".to_owned(), "Lesson 3 "),
            ("cd letters".to_owned(), "Lesson 4 "),
        ] {
            let before = room.live(id).session.shell().ended;
            room.type_in(id, &format!("{line}\n"));
            room.until(&line, |room| {
                let shell = room.live(id).session.shell();
                shell.ended > before && shell.at_prompt && room.live(id).outcome.is_some()
            });
            room.until("it is counted", |_| true);
            assert!(
                words(&mut room).starts_with(lesson),
                "{line}: {}",
                words(&mut room)
            );
        }
        // While something is typed, both stay in sight.
        let guide = room.desk.guide(id, "cd ..", false, &asked, false);
        assert!(guide.words.starts_with("Lesson 4 ") && guide.parts.len() == 2);
    }

    #[test]
    fn tasks_are_only_for_those_who_want_them() {
        let (room, _) = beginner("guide = true\ntasks = true");
        assert_eq!(
            room.desk.tasks("unzip", false)[0].title,
            "Unpack a zip file"
        );
        let (room, _) = beginner("guide = true");
        assert!(room.desk.tasks("unzip", false).is_empty());
    }

    #[test]
    fn the_way_to_claude_begins_with_a_folder() {
        let mut room = Room::new();
        assert!(room.desk.begin("claude"));
        assert_eq!(room.desk.beginning(), "claude");
        assert!(room.desk.has_claude() || std::env::var_os("PATH").is_some());
        let id = room.desk.open_in_folder(&room.home().to_string_lossy());
        room.start(id);
        room.until("the folder", |room| room.desk.is_at_home(id));
        let asked = WishData::default();
        assert!(room.desk.guide(id, "", false, &asked, false).way == crate::ffi::WayKind::Claude);
        let folder = room.desk.make_folder("مشروعي الأول");
        assert!(Path::new(&folder).is_dir());
        assert_eq!(room.desk.make_folder("مشروعي الأول"), folder);
        for name in ["", "../x", "a/b", "/tmp/x"] {
            assert_eq!(room.desk.make_folder(name), "", "{name}");
        }
    }
}
