//! Sessions on Windows, with both PowerShells and our script.
//!
//! `conpty.dll` and `OpenConsole.exe` of Microsoft must lie beside the program,
//! as they do in the finished one.

#![cfg(windows)]

mod common;

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use assistants::Assistant;
use common::{line, wait_for_ending};
use grid::Screen;
use tempfile::TempDir;
use term::{
    Command, Ending, Lasting, Session, SessionError, SessionOptions, end_lasting, find_lasting,
    shell_program,
};

/// These computers are slow to start a program.
const LIMIT: Duration = Duration::from_secs(40);

/// One session in a folder of its own. It never outlives the test.
struct Desk {
    session: Option<Session>,
    /// The last screen it showed.
    screen: RefCell<Option<Screen>>,
    folder: TempDir,
}

impl Drop for Desk {
    fn drop(&mut self) {
        drop(self.session.take());
        end_lasting(&self.lasting().socket);
    }
}

fn row_of(screen: &Screen, text: &str) -> Option<usize> {
    (0..screen.lines.len()).find(|row| line(screen, *row) == text)
}

fn both(test: impl Fn(&str)) {
    for shell in ["powershell.exe", "pwsh.exe"] {
        test(shell);
    }
}

impl Desk {
    fn empty() -> Self {
        Self {
            session: None,
            screen: RefCell::default(),
            folder: TempDir::new().expect("a folder"),
        }
    }

    fn lasting(&self) -> Lasting {
        Lasting {
            program: env!("CARGO_BIN_EXE_seaglass-keeper").into(),
            socket: self.path("sockets/7"),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn options(&self, program: Vec<OsString>) -> SessionOptions {
        let account = self.path("account").into_os_string();
        SessionOptions {
            program,
            folder: self.folder.path().to_owned(),
            cols: 100,
            rows: 24,
            before: String::new(),
            keep: None,
            lines: term::USUAL_LINES,
            variables: vec![
                ("SEAGLASS_ACCOUNT".into(), Some(account)),
                ("CLAUDE_CONFIG_DIR".into(), None),
                // As on a computer nobody has changed: no script file is allowed.
                (
                    "PSExecutionPolicyPreference".into(),
                    Some("Restricted".into()),
                ),
            ],
        }
    }

    fn shell(&self, shell: &str) -> SessionOptions {
        self.options(shell_program(shell.into(), &self.path("ours")))
    }

    fn new(shell: &str) -> Self {
        let mut desk = Self::empty();
        desk.session = Some(Session::start(desk.shell(shell)).expect("PowerShell starts"));
        desk.until("a prompt", |session| session.shell().at_prompt);
        desk
    }

    fn lasting_shell(shell: &str) -> Self {
        let mut desk = Self::empty();
        let session = Session::start_lasting(desk.shell(shell), &desk.lasting());
        desk.session = Some(session.expect("PowerShell starts"));
        desk.until("a prompt", |session| session.shell().at_prompt);
        desk
    }

    fn session(&self) -> &Session {
        self.session.as_ref().expect("a session")
    }

    fn until(&self, what: &str, mut done: impl FnMut(&Session) -> bool) {
        let session = self.session();
        let begin = Instant::now();
        while !done(session) {
            if begin.elapsed() >= LIMIT {
                // The first one may be old: a new one comes when it was taken.
                for _ in 0..5 {
                    if let Some(new) = session.take_screen() {
                        *self.screen.borrow_mut() = Some(new);
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            assert!(
                begin.elapsed() < LIMIT,
                "never: {what}; {:?}\n{}",
                session.shell(),
                self.shown()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn type_in(&self, text: &str) {
        self.session().send(Command::Input(text.into()));
    }

    /// Runs a command, waits for the next prompt, and says how it ended.
    fn run(&self, command: &str) -> Option<i32> {
        let before = self.session().shell().ended;
        self.type_in(&format!("{command}\r"));
        self.until(command, |session| {
            let shell = session.shell();
            shell.ended > before && shell.at_prompt
        });
        self.session().shell().last_code
    }

    /// Waits for a screen, and tells what is on the last one if it never comes.
    fn sees(&self, what: &str, done: impl Fn(&Screen) -> bool) {
        self.until(what, |session| {
            let mut last = self.screen.borrow_mut();
            if let Some(new) = session.take_screen() {
                *last = Some(new);
            }
            last.as_ref().is_some_and(&done)
        });
    }

    /// Waits for a row with exactly this text.
    fn shows(&self, text: &str) {
        self.sees(text, |screen| row_of(screen, text).is_some());
    }

    fn shown(&self) -> String {
        let last = self.screen.borrow();
        let lines = last.iter().flat_map(|screen| &screen.lines);
        let lines: Vec<_> = lines.map(|line| line.text.trim_end()).collect();
        lines.join("\n").trim_end().to_owned()
    }

    fn resume(&mut self) {
        let found = find_lasting(&self.lasting().socket).expect("it can be asked");
        let session = Session::resume(found.expect("it goes on"), None, term::USUAL_LINES);
        self.session = Some(session.expect("it comes back"));
        self.until("everything is there", Session::is_back);
    }

    fn leave(&mut self) {
        assert!(self.session().leave(LIMIT));
        drop(self.session.take());
    }
}

#[test]
fn arabic_arrives_and_goes_as_it_is() {
    both(|shell| {
        let desk = Desk::new(shell);
        assert_eq!(desk.run("echo 'مرحبا بالعالم'"), Some(0));
        desk.shows("مرحبا بالعالم");
    });
}

#[test]
fn the_shell_says_how_commands_end() {
    both(|shell| {
        let desk = Desk::new(shell);
        assert_eq!(desk.run("cmd /c exit 7"), Some(7), "{shell}");
        assert_eq!(desk.run("echo ok"), Some(0), "{shell}");
        assert_eq!(desk.run("Get-Item nothing-here"), Some(1), "{shell}");
        assert_eq!(desk.run("gti status"), Some(127), "{shell}");
        // The number of the last program stays, and says nothing about this one.
        assert_eq!(desk.run("echo again"), Some(0), "{shell}");
        let runs = desk.session().take_runs();
        let lines: Vec<_> = runs.iter().map(|run| run.line.as_str()).collect();
        let expected = [
            "cmd /c exit 7",
            "echo ok",
            "Get-Item nothing-here",
            "gti status",
            "echo again",
        ];
        assert_eq!(lines, expected, "{shell}");
    });
}

#[test]
fn an_empty_line_is_no_command_and_a_blank_keeps_one_private() {
    both(|shell| {
        let desk = Desk::new(shell);
        let prompts = desk.session().shell().prompts;
        desk.type_in("\r");
        desk.until("another prompt", |session| {
            session.shell().prompts > prompts
        });
        assert_eq!(desk.session().shell().ended, 0);
        desk.run(" echo secret");
        assert!(
            desk.session()
                .take_runs()
                .iter()
                .all(|run| run.line.is_empty())
        );
    });
}

#[test]
fn the_folder_is_known() {
    both(|shell| {
        let desk = Desk::new(shell);
        let same = |folder: Option<PathBuf>, expected: &Path| {
            let whole = |path: &Path| path.canonicalize().expect("a folder");
            assert_eq!(
                whole(&folder.expect("a folder")),
                whole(expected),
                "{shell}"
            );
        };
        same(desk.session().shell().folder, desk.folder.path());
        desk.run("mkdir 'مشروع أول' | Out-Null; cd 'مشروع أول'");
        same(desk.session().shell().folder, &desk.path("مشروع أول"));
    });
}

#[test]
fn another_account_is_taken_with_the_next_command() {
    both(|shell| {
        let desk = Desk::new(shell);
        desk.run("\"<$env:CLAUDE_CONFIG_DIR>\"");
        desk.shows("<>");
        std::fs::write(desk.path("account"), "C:\\حساب آخر\0").expect("written");
        desk.session().account_changed();
        desk.run("\"<$env:CLAUDE_CONFIG_DIR>\"");
        desk.shows("<C:\\حساب آخر>");
        std::fs::write(desk.path("account"), "").expect("written");
        desk.run("\"($env:CLAUDE_CONFIG_DIR)\"");
        desk.shows("()");
        desk.run("\"[$env:SEAGLASS_MARK$env:SEAGLASS_ACCOUNT]\"");
        desk.shows("[]");
    });
}

#[test]
fn the_program_in_front_is_known() {
    let desk = Desk::new("powershell.exe");
    let in_front = |name: &str, assistant: Option<Assistant>| {
        desk.until(name, |session| {
            let program = session.foreground();
            program.is_some_and(|program| program.name == name && program.assistant == assistant)
        });
    };
    in_front("powershell", None);
    let folder = desk.path("node_modules/@anthropic-ai/claude-code");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(
        folder.join("cli.js"),
        "process.stdin.on('data', () => process.exit(3))",
    )
    .expect("written");
    desk.type_in("node node_modules/@anthropic-ai/claude-code/cli.js\r");
    in_front("claude", Some(Assistant::Claude));
    desk.type_in("\r");
    desk.until("it ended", |session| session.shell().at_prompt);
    assert_eq!(desk.session().shell().last_code, Some(3));
    in_front("powershell", None);
}

#[test]
fn a_program_is_stopped_from_the_keyboard() {
    both(|shell| {
        let desk = Desk::new(shell);
        desk.type_in("ping -t 127.0.0.1\r");
        desk.until("it runs", |session| session.shell().running.is_some());
        std::thread::sleep(Duration::from_millis(500));
        desk.type_in("\x03");
        desk.until("it ended", |session| session.shell().at_prompt);
        desk.run("echo after");
        desk.shows("after");
    });
}

#[test]
fn a_new_size_reaches_the_program() {
    both(|shell| {
        let desk = Desk::new(shell);
        desk.session().send(Command::Resize {
            cols: 61,
            rows: 17,
            cell_px: (9, 18),
        });
        desk.run("\"$([Console]::WindowWidth) x $([Console]::WindowHeight)\"");
        desk.shows("61 x 17");
    });
}

/// One red pixel.
const PICTURE: &str = "$e=[char]27; [Console]::Write(\"$($e)_Ga=T,q=2,f=32,s=1,v=1;/wAA/w==$e\\\")";

#[test]
fn pictures_get_through() {
    let desk = Desk::new("powershell.exe");
    desk.session().send(Command::Resize {
        cols: 100,
        rows: 24,
        cell_px: (10, 20),
    });
    desk.run(PICTURE);
    desk.sees("a picture", |screen| {
        let pictures = &screen.pictures;
        pictures.len() == 1 && pictures[0].image.pixels == [255, 0, 0, 255]
    });
}

/// What Claude Code 2.1.358 writes for a picture in its box, in a terminal of
/// 100 by 30: the picture, and signs in the text that stand for its parts.
const IN_THE_TEXT: &str = "G1s/MTA0OWgbWzJKG1s/MjVoG19HYT1ULFU9MSxxPTIsZj0xMDAsaT0yNTIxODU2LGM9OCxyPTIscD0xO2lWQk9SdzBLR2dvQUFBQU5TVWhFVWdBQUFEd0FBQUFvQ0FZQUFBQ2l1NW4vQUFBQVNVbEVRVlI0bk8zUHNSRUFJQWdBTVdBUlJtUTY1OU56Q1J2enhmZkpuclhqbytvT0dCZ1lHQmdZR0JnWUdCZ1lHQmdZR0JnWUdCZ1lHQmdZR0JnWUdCZ1lHQmdZR0JqNFhRY0xkUUtTaEt6VmxRQUFBQUJKUlU1RXJrSmdnZz09G1wbWzIyOzkwSBtbMzg7MjszODsxMjM7MG30jruuzIXMhfSOu67MhcyN9I67rsyFzI70jruuzIXMkPSOu67MhcyS9I67rsyFzL30jruuzIXMvvSOu67Mhcy/G1syMzs5MEj0jruuzI3MhfSOu67MjcyN9I67rsyNzI70jruuzI3MkPSOu67MjcyS9I67rsyNzL30jruuzI3MvvSOu67Mjcy/G1ttG1syODsxM0gbWz8yNWgbWzI2SBtbSxtbMjg7MTNIG1s/MjVo";

#[test]
fn pictures_in_the_text_get_through() {
    let desk = Desk::new("powershell.exe");
    desk.session().send(Command::Resize {
        cols: 100,
        rows: 30,
        cell_px: (10, 20),
    });
    desk.run("[Console]::OutputEncoding = [Text.Encoding]::UTF8");
    desk.type_in(&format!(
        "$b = [Convert]::FromBase64String('{IN_THE_TEXT}'); $o = [Console]::OpenStandardOutput(); $o.Write($b, 0, $b.Length); $o.Flush(); Start-Sleep 60\r"
    ));
    desk.sees("a picture in the text", |screen| {
        eprintln!("{} pictures {:?} cursor {:?}", screen.pictures.len(), screen.pictures.iter().map(|picture| format!("{:?}", picture).chars().take(300).collect::<String>()).collect::<Vec<_>>(), screen.cursor);
        for line in screen.lines.iter().filter(|line| !line.text.trim().is_empty()) {
            eprintln!("|{:?} looks {:?}", line.text.trim_end(), line.looks);
        }
        screen.pictures.len() == 1
    });
}

#[test]
fn it_says_when_a_program_ends_or_never_began() {
    let mut desk = Desk::empty();
    let words = ["cmd.exe", "/c", "chcp 65001 >nul & echo مع السلامة& exit 5"];
    let program = words.iter().map(OsString::from).collect();
    desk.session = Some(Session::start(desk.options(program)).expect("it starts"));
    desk.shows("مع السلامة");
    assert_eq!(wait_for_ending(desk.session()), Ending::Exited(5));

    let desk = Desk::empty();
    let missing = || desk.options(vec!["no-such-program".into()]);
    for failed in [
        Session::start(missing()),
        Session::start_lasting(missing(), &desk.lasting()),
    ] {
        let failed = failed.err();
        assert!(
            matches!(failed, Some(SessionError::Start { .. })),
            "{failed:?}"
        );
    }
}

#[test]
fn a_session_goes_on_and_shows_the_same_again() {
    both(|shell| {
        let mut desk = Desk::lasting_shell(shell);
        assert!(desk.session().lasts());
        desk.run("$kept = 'سلام'; echo 'قبل'");
        desk.type_in("Start-Sleep 2; echo \"later $(1+1)\"\r");
        desk.until("it runs", |session| session.shell().running.is_some());
        desk.leave();
        std::thread::sleep(Duration::from_secs(3));

        desk.resume();
        desk.shows("قبل");
        desk.shows("later 2");
        desk.until("a prompt", |session| session.shell().at_prompt);
        assert_eq!(desk.run("echo \"$kept again\""), Some(0));
        desk.shows("سلام again");
    });
}

#[test]
fn a_session_may_be_silent_for_long() {
    let desk = Desk::lasting_shell("powershell.exe");
    assert_eq!(desk.session().title(), "");
    // Longer than a window waits for a keeper's first word.
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(desk.session().ending(), None);
    assert_eq!(desk.run("echo 'still here'"), Some(0));
}

#[test]
fn ending_a_session_ends_its_programs() {
    let mut desk = Desk::lasting_shell("powershell.exe");
    let shell = desk.session().foreground().expect("a shell").process;
    desk.leave();
    assert!(processes::name(shell).is_some());
    end_lasting(&desk.lasting().socket);
    let begin = Instant::now();
    while processes::name(shell).is_some() {
        assert!(begin.elapsed() < LIMIT, "it goes on");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        find_lasting(&desk.lasting().socket)
            .expect("asked")
            .is_none()
    );
}
