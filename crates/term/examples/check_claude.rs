//! Tries the terminal with the real Claude Code, on its cheapest model.
//! `tools/check-claude.sh` runs it. It never approves what Claude asks.

use std::fmt::Display;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use grid::{Kind, Screen, State};
use term::{
    At, Command, Copied, KeyPress, MouseButton, MouseEvent, MouseKind, Origin, Session,
    SessionOptions,
};

const SENTENCE: &str = "الملف جاهز في src/app.ts الآن";
const COPY: KeyPress = KeyPress {
    position: 46,
    shift: true,
    ctrl: true,
    alt: false,
    meta: false,
    repeat: false,
    release: false,
    text: String::new(),
};

/// Everything the session showed, one screen at a time.
struct Watch {
    session: Session,
    screen: Screen,
    begin: Instant,
    failed: bool,
}

impl Watch {
    /// Waits for a screen that `done` accepts.
    fn until(&mut self, seconds: u64, done: impl Fn(&Screen) -> bool) -> bool {
        let begin = Instant::now();
        loop {
            if done(&self.screen) {
                return true;
            }
            if begin.elapsed() > Duration::from_secs(seconds) || self.session.ending().is_some() {
                return false;
            }
            match self.session.take_screen() {
                Some(screen) => self.screen = screen,
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    fn state(&mut self, seconds: u64, state: State, kind: Option<Kind>) -> bool {
        self.until(seconds, |screen| {
            screen.status.as_ref().is_some_and(|status| {
                status.state == state && (kind.is_none() || status.kind == kind)
            })
        })
    }

    fn rest(&mut self, seconds: u64) -> bool {
        self.until(seconds, |screen| {
            let state = screen.status.as_ref().map(|status| status.state);
            matches!(state, Some(State::Idle | State::Done))
        })
    }

    fn say(&mut self, what: impl Display, good: bool) {
        let seconds = self.begin.elapsed().as_secs();
        println!(
            "{} {what} ({seconds} s)",
            if good { "ok    " } else { "FAILED" }
        );
        if !good {
            self.failed = true;
            for line in &self.screen.lines {
                println!("       | {}", line.text.trim_end());
            }
            println!("       {:?}", self.screen.status);
        }
    }

    fn ask(&mut self, text: &str) {
        self.session.send(Command::Input(text.into()));
        std::thread::sleep(Duration::from_millis(600));
        self.session.send(Command::Input(b"\r".into()));
    }

    /// Drags over the sentence, from its first letter to its last.
    fn copy(&mut self, shift: bool) -> Option<Copied> {
        let (row, line) = (self.screen.lines.iter().enumerate())
            .rev()
            .find(|(_, line)| line.text.contains(SENTENCE))?;
        let start = line.text.find(SENTENCE)?;
        let place = |byte: usize| {
            let cell = (0..line.cells.len()).find(|cell| line.bytes_of(*cell).contains(&byte))?;
            Some(At {
                row: u16::try_from(row).ok()?,
                cell: u16::try_from(cell).ok()?,
            })
        };
        // Claude may copy twice for one drag. The second is not an answer to the next.
        std::thread::sleep(Duration::from_millis(500));
        while self.session.take_copied().is_some() {}
        let last = SENTENCE.char_indices().next_back()?.0;
        let (from, to) = (place(start)?, place(start + last)?);
        for (kind, at) in [
            (MouseKind::Press, from),
            (MouseKind::Move, to),
            (MouseKind::Release, to),
        ] {
            self.session.send(Command::Mouse(MouseEvent {
                kind,
                button: Some(MouseButton::Left),
                at,
                clicks: 1,
                shift,
                ..MouseEvent::default()
            }));
            std::thread::sleep(Duration::from_millis(100));
        }
        self.session.send(Command::Copy(COPY));
        let begin = Instant::now();
        while begin.elapsed() < Duration::from_secs(3) {
            if let Some(copied) = self.session.take_copied() {
                return Some(copied);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }
}

fn main() -> ExitCode {
    let program = [
        "claude",
        "--model",
        "haiku",
        "--strict-mcp-config",
        "--permission-mode",
        "default",
        "--settings",
        r#"{"disableAllHooks":true}"#,
    ];
    // So that the conversation can be taken away afterwards.
    let known = std::env::var("SEAGLASS_CHECK_ENGINE").ok();
    let known = known.iter().flat_map(|id| ["--session-id", id]);
    let folder = match std::env::args_os().nth(1) {
        Some(folder) => Ok(folder.into()),
        None => std::env::current_dir(),
    };
    let started = folder
        .map_err(|error| error.to_string())
        .and_then(|folder| {
            Session::start(SessionOptions {
                program: program.into_iter().chain(known).map(Into::into).collect(),
                folder,
                cols: 100,
                rows: 45,
                before: String::new(),
                keep: None,
                variables: Vec::new(),
                lines: term::USUAL_LINES,
            })
            .map_err(|error| error.to_string())
        });
    let session = match started {
        Ok(session) => session,
        Err(error) => {
            println!("FAILED to start Claude Code: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut watch = Watch {
        session,
        screen: Screen::default(),
        begin: Instant::now(),
        failed: false,
    };

    let good = watch.rest(20);
    watch.say("Claude Code starts and says it is at rest", good);
    if !good {
        // Whether to trust a folder is for the person to say.
        println!("Claude Code may be asking something. Answer it yourself in this folder, or name");
        println!("a folder that you trust already: tools/check-claude.sh FOLDER");
        return ExitCode::FAILURE;
    }

    watch.ask(&format!(
        "Answer with this sentence and nothing else: {SENTENCE}"
    ));
    let good = watch.state(10, State::Working, None);
    watch.say("it says it is working", good);
    let good = watch.rest(30)
        && watch.until(3, |screen| {
            screen
                .lines
                .iter()
                .any(|line| line.text.contains('●') && line.text.contains(SENTENCE))
        });
    watch.say("Arabic letters arrive in the order they are read", good);

    // Claude copies by itself; with Shift the drag is the terminal's.
    for (how, shift) in [("a drag", false), ("a drag with Shift", true)] {
        let copied = watch.copy(shift);
        let good = copied.as_ref().is_some_and(|copied| {
            copied.text == SENTENCE && (copied.origin == Origin::Program) != shift
        });
        watch.say(format!("{how} over the reply copies it: {copied:?}"), good);
    }

    let forbidden = std::env::temp_dir().join("seaglass-must-not-exist");
    watch.ask(&format!(
        "Run this command with the Bash tool: touch {}",
        forbidden.display()
    ));
    let good = watch.state(30, State::Blocked, Some(Kind::Permission));
    watch.say("it says it waits for permission", good);
    watch.session.send(Command::Input(b"\x1b".into()));
    let good = watch.rest(20) && !forbidden.exists();
    watch.say("refused, it is at rest again and nothing was run", good);

    watch.session.send(Command::Close);
    if watch.failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
