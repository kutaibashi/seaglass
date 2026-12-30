//! Keeping a session's output, and showing it again above a new one.

// These start the programs of Linux. For Windows, see `windows.rs`.
#![cfg(unix)]

mod common;

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{LIMIT, line, wait_for};
use tempfile::TempDir;
use term::{Command, Keep, Session, SessionOptions, shell_program};

struct Desk {
    session: Session,
    folder: TempDir,
}

impl Desk {
    fn new(before: &str) -> Self {
        let folder = TempDir::new().expect("a folder");
        std::fs::write(folder.path().join(".bashrc"), "PS1='me> '\n").expect("written");
        std::fs::write(folder.path().join("older"), before).expect("written");
        let mut variable = OsString::from("HOME=");
        variable.push(folder.path());
        let mut program = vec!["/usr/bin/env".into(), variable];
        program.extend(shell_program("/bin/bash".into(), folder.path()));
        let session = Session::start(SessionOptions {
            program,
            folder: folder.path().to_owned(),
            cols: 80,
            rows: 24,
            before: before.to_owned(),
            variables: Vec::new(),
            lines: term::USUAL_LINES,
            keep: Some(Keep {
                file: folder.path().join("kept/new"),
                older: vec![folder.path().join("older")],
            }),
        })
        .expect("Bash starts");
        let desk = Self { session, folder };
        desk.until("the prompt", || desk.session.shell().at_prompt);
        desk
    }

    fn file(&self) -> PathBuf {
        self.folder.path().join("kept/new")
    }

    fn kept(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap_or_default()
    }

    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let begin = Instant::now();
        while !done() {
            assert!(begin.elapsed() < LIMIT, "{what}: {:?}", self.kept());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn type_in(&self, text: &str) {
        self.session.send(Command::Input(text.into()));
    }

    /// Runs a command and waits until the shell has said that it ended.
    fn run(&self, command: &str) {
        let before = self.session.shell().ended;
        self.type_in(&format!("{command}\n"));
        self.until(command, || {
            let shell = self.session.shell();
            shell.ended > before && shell.at_prompt
        });
    }
}

#[test]
fn old_output_stands_dimmed_above_the_prompt() {
    let desk = Desk::new("me> echo مرحبا\nمرحبا\n\u{1b}]0;x\u{7}odd\n");
    let screen = wait_for(&desk.session, |screen| line(screen, 3) == "me>");
    assert_eq!(line(&screen, 0), "me> echo مرحبا");
    assert_eq!(line(&screen, 1), "مرحبا");
    assert_eq!(line(&screen, 2), "]0;xodd", "nothing in it may act");
    assert!(screen.lines[1].look_of(0).dim);
    assert!(!screen.lines[3].look_of(0).dim);
}

#[test]
fn output_is_kept_when_a_command_ends() {
    let desk = Desk::new("");
    desk.run("echo مرحبا; echo 'two  blanks   '");
    desk.until("it is kept", || {
        desk.kept() == "me> echo مرحبا; echo 'two  blanks   '\nمرحبا\ntwo  blanks\n"
    });
    let mode = |path: PathBuf| std::fs::metadata(path).expect("there").permissions().mode() & 0o777;
    assert_eq!(mode(desk.file()), 0o600);
    assert_eq!(mode(desk.folder.path().join("kept")), 0o700);
}

#[test]
fn only_new_output_is_kept() {
    let desk = Desk::new("from last week\n");
    desk.run("echo new");
    desk.until("it is kept", || desk.kept() == "me> echo new\nnew\n");
    assert!(desk.folder.path().join("older").exists());
}

#[test]
fn a_long_line_is_kept_whole() {
    let desk = Desk::new("");
    desk.run("printf 'x%.0s' {1..300}; echo");
    let long = "x".repeat(300);
    desk.until("it is kept", || {
        desk.kept().lines().any(|line| line == long)
    });
}

#[test]
fn full_screen_programs_are_not_kept() {
    let desk = Desk::new("");
    desk.run("echo first");
    desk.type_in("printf '\\033[?1049h\\033[Hsecret page'; read -r x; printf '\\033[?1049l'\n");
    wait_for(&desk.session, |screen| line(screen, 0) == "secret page");
    assert!(desk.session.finish(LIMIT));
    assert!(desk.kept().contains("first"));
    assert!(!desk.kept().contains("secret page\n"));
}

#[test]
fn what_stands_at_the_prompt_is_not_kept() {
    let desk = Desk::new("");
    desk.run("echo first");
    desk.type_in("half a comm");
    wait_for(&desk.session, |screen| line(screen, 2) == "me> half a comm");
    assert!(desk.session.finish(LIMIT));
    assert_eq!(desk.kept(), "me> echo first\nfirst\n");
}

#[test]
fn clearing_the_screen_forgets_the_older_parts() {
    let desk = Desk::new("from last week\n");
    desk.run("echo before");
    desk.until("it is kept", || desk.kept().contains("before"));
    desk.run("printf '\\033[H\\033[2J\\033[3J'");
    desk.run("echo after");
    desk.until("only the rest is kept", || {
        desk.kept().contains("after") && !desk.kept().contains("before")
    });
    assert!(!desk.folder.path().join("older").exists());
}

#[test]
fn finishing_saves_a_running_commands_output() {
    let desk = Desk::new("");
    desk.type_in("echo started; sleep 50\n");
    wait_for(&desk.session, |screen| line(screen, 1) == "started");
    assert!(desk.session.finish(LIMIT));
    assert!(desk.kept().ends_with("\nstarted\n"), "{:?}", desk.kept());
}

#[test]
fn typed_passwords_are_not_kept() {
    let desk = Desk::new("");
    desk.type_in("read -rsp 'password: ' x; echo\n");
    wait_for(&desk.session, |screen| {
        line(screen, 1).starts_with("password:")
    });
    desk.type_in("hunter2\n");
    desk.until("it ended", || desk.session.shell().ended == 1);
    assert!(desk.session.finish(LIMIT));
    assert!(desk.kept().contains("password:"));
    assert!(!desk.kept().contains("hunter2"));
}

#[test]
fn keeping_can_stop_and_start() {
    let desk = Desk::new("");
    desk.session.send(Command::Keep(None));
    desk.run("echo unseen");
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(desk.kept(), "");
    desk.session.send(Command::Keep(Some(Keep {
        file: desk.file(),
        older: Vec::new(),
    })));
    desk.run("echo seen");
    desk.until("it is kept again", || desk.kept().contains("\nseen\n"));
    assert!(!desk.kept().contains("unseen"));
}

#[test]
fn a_flood_leaves_only_its_end() {
    let desk = Desk::new("");
    desk.run("seq 1 9000");
    desk.until("its end is kept", || desk.kept().ends_with("\n9000\n"));
    let lines = desk.kept().lines().count();
    assert!((2000..=3000).contains(&lines), "{lines}");
}

#[test]
fn old_output_is_not_that_of_the_last_command() {
    let desk = Desk::new("me> echo old\nold\n");
    let copied = || {
        desk.session.send(Command::CopyOutput);
        let begin = Instant::now();
        while begin.elapsed() < LIMIT {
            if let Some(copied) = desk.session.take_copied() {
                return Some(copied.text);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    };
    assert_eq!(copied().as_deref(), Some(""));
    desk.run("echo new");
    assert_eq!(copied().as_deref(), Some("new"));
}
