//! Sessions that go on while no window shows them.

// These start the programs of Linux. For Windows, see `windows.rs`.
#![cfg(unix)]

mod common;

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{LIMIT, line, options, wait_for, wait_for_ending};
use tempfile::TempDir;
use term::{Command, Ending, Lasting, Session, SessionError, end_lasting, find_lasting};

/// A folder with one session in it, which never outlives the test.
struct Room {
    folder: TempDir,
}

impl Drop for Room {
    fn drop(&mut self) {
        end_lasting(&self.lasting().socket);
    }
}

impl Room {
    fn new() -> Self {
        Self {
            folder: TempDir::new().expect("a folder"),
        }
    }

    fn lasting(&self) -> Lasting {
        Lasting {
            program: env!("CARGO_BIN_EXE_seaglass-keeper").into(),
            socket: self.folder.path().join("sockets/7"),
        }
    }

    fn start(&self, command: &[&str]) -> Session {
        let mut options = options(command);
        options.folder = self.folder.path().to_owned();
        Session::start_lasting(options, &self.lasting()).expect("the program starts")
    }

    /// Bash with our script, once it waits for a command.
    fn bash(&self) -> Session {
        std::fs::write(self.file(".bashrc"), "PS1='me> '\n").expect("written");
        let mut options = options(&["/usr/bin/env"]);
        let mut home = std::ffi::OsString::from("HOME=");
        home.push(self.folder.path());
        options.program.push(home);
        (options.program).extend(term::shell_program("/bin/bash".into(), self.folder.path()));
        options.folder = self.folder.path().to_owned();
        let session = Session::start_lasting(options, &self.lasting()).expect("Bash starts");
        until("the prompt", || session.shell().at_prompt);
        session
    }

    fn resume(&self) -> Session {
        let found = find_lasting(&self.lasting().socket).expect("it can be asked");
        let session = Session::resume(found.expect("it goes on"), None, term::USUAL_LINES)
            .expect("it comes back");
        until("everything is there", || session.is_back());
        session
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.file(name)).unwrap_or_default()
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let begin = Instant::now();
    while !done() {
        assert!(begin.elapsed() < LIMIT * 2, "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn type_in(session: &Session, text: &str) {
    session.send(Command::Input(text.into()));
}

fn run(session: &Session, command: &str) {
    let before = session.shell().ended;
    type_in(session, &format!("{command}\n"));
    until(command, || {
        let shell = session.shell();
        shell.ended > before && shell.at_prompt
    });
}

#[test]
fn it_goes_on_and_shows_the_same_again() {
    let room = Room::new();
    let session = room.start(&["/bin/sh", "-c", "echo $$; echo مرحبا; exec cat"]);
    let before = wait_for(&session, |screen| line(screen, 1) == "مرحبا");
    assert!(session.lasts());
    assert!(session.leave(LIMIT));
    drop(session);
    let process = line(&before, 0).to_owned();
    assert!(PathBuf::from(format!("/proc/{process}")).exists());

    let session = room.resume();
    let after = wait_for(&session, |screen| line(screen, 1) == "مرحبا");
    assert_eq!(line(&after, 0), process);
    type_in(&session, "سلام\n");
    wait_for(&session, |screen| line(screen, 3) == "سلام");
}

#[test]
fn what_was_printed_meanwhile_is_there() {
    let room = Room::new();
    let session = room.start(&[
        "/bin/sh",
        "-c",
        "read -r x; echo later > done; echo later; cat",
    ]);
    type_in(&session, "\n");
    assert!(session.leave(LIMIT));
    drop(session);
    until("it was printed", || room.read("done") == "later\n");
    let session = room.resume();
    wait_for(&session, |screen| line(screen, 1) == "later");
}

#[test]
fn a_window_that_dies_ends_nothing() {
    let room = Room::new();
    let session = room.start(&["/bin/sh", "-c", "echo here; exec cat"]);
    wait_for(&session, |screen| line(screen, 0) == "here");
    // Another window takes it, and the first one is as good as dead.
    let second = room.resume();
    wait_for(&second, |screen| line(screen, 0) == "here");
    assert!(matches!(wait_for_ending(&session), Ending::Failed(_)));
    drop(session);
    type_in(&second, "still\n");
    wait_for(&second, |screen| line(screen, 2) == "still");
}

#[test]
fn closing_it_ends_the_program() {
    let room = Room::new();
    let session = room.start(&["/bin/sh", "-c", "echo $$; exec sleep 100"]);
    let screen = wait_for(&session, |screen| !line(screen, 0).is_empty());
    let process = PathBuf::from("/proc").join(line(&screen, 0));
    let socket = room.lasting().socket;
    assert!(socket.exists());
    assert!(session.finish(LIMIT));
    until("the program ended", || !process.exists());
    until("nothing is left", || !socket.exists());
    assert!(matches!(find_lasting(&socket), Ok(None)));
}

#[test]
fn ending_it_from_outside_is_done_when_it_returns() {
    let room = Room::new();
    let session = room.start(&["/bin/sh", "-c", "exec sleep 100"]);
    assert!(session.leave(LIMIT));
    let socket = room.lasting().socket;
    end_lasting(&socket);
    assert!(!socket.exists());
    assert!(matches!(find_lasting(&socket), Ok(None)));
}

#[test]
fn how_it_ended_is_told_later() {
    let room = Room::new();
    let session = room.start(&["/bin/sh", "-c", "read -r x; echo bye; exit 3"]);
    type_in(&session, "\n");
    assert!(session.leave(LIMIT));
    drop(session);
    std::thread::sleep(Duration::from_millis(200));
    let session = room.resume();
    assert_eq!(wait_for_ending(&session), Ending::Exited(3));
    wait_for(&session, |screen| line(screen, 1) == "bye");
}

#[test]
fn old_questions_are_not_answered_again() {
    let room = Room::new();
    let session = room.start(&[
        "/bin/sh",
        "-c",
        "stty raw -echo; printf 'asked\\033[c\\033]7501;?\\033\\\\'; cat > answers",
    ]);
    until("both answers", || room.read("answers").contains("7501"));
    let answers = room.read("answers");
    assert!(session.leave(LIMIT));
    drop(session);
    let session = room.resume();
    wait_for(&session, |screen| line(screen, 0) == "asked");
    type_in(&session, "end");
    until("typed text comes", || room.read("answers").contains("end"));
    assert_eq!(room.read("answers"), format!("{answers}end"));
}

#[test]
fn only_what_nobody_saw_is_told() {
    let room = Room::new();
    let session = room.bash();
    run(&session, "echo one");
    run(&session, "printf '\\033]52;c;b2xk\\a'");
    until("the copy", || session.take_copied().is_some());
    assert_eq!(session.take_runs().len(), 2);
    type_in(&session, "read -rt 0.5 x; echo two; false\n");
    until("it runs", || session.shell().running.is_some());
    assert!(session.leave(LIMIT));
    drop(session);
    std::thread::sleep(Duration::from_millis(900));

    let session = room.resume();
    let shell = session.shell();
    assert!(shell.at_prompt && shell.marked);
    assert_eq!((shell.ended, shell.known), (3, 2));
    assert_eq!(shell.last_code, Some(1));
    assert_eq!(shell.folder.as_deref(), Some(room.folder.path()));
    let runs = session.take_runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].line, "read -rt 0.5 x; echo two; false");
    assert!(runs[0].took >= Duration::from_millis(400), "{runs:?}");
    assert!(session.take_copied().is_none());
}

#[test]
fn a_running_command_knows_since_when() {
    let room = Room::new();
    let session = room.bash();
    type_in(&session, "read -r x\n");
    until("it runs", || session.shell().running.is_some());
    assert!(session.leave(LIMIT));
    drop(session);
    std::thread::sleep(Duration::from_millis(2100));
    let session = room.resume();
    assert_eq!(session.shell().running.as_deref(), Some("read -r x"));
    type_in(&session, "\n");
    until("it ended", || session.shell().ended == 1);
    let took = session.shell().took;
    assert!(took >= Duration::from_secs(1), "{took:?}");
}

#[test]
fn it_comes_back_in_the_size_it_had() {
    let room = Room::new();
    let session = room.start(&[
        "/bin/sh",
        "-c",
        "trap 'stty size' WINCH; echo ready; while :; do sleep 0.05; done",
    ]);
    let size = |cols, rows| Command::Resize {
        cols,
        rows,
        cell_px: (9, 18),
    };
    // Before it listens, a new size would pass unheard.
    wait_for(&session, |screen| line(screen, 0) == "ready");
    session.send(size(50, 10));
    wait_for(&session, |screen| line(screen, 1) == "10 50");
    assert!(session.leave(LIMIT));
    drop(session);
    let session = room.resume();
    let screen = wait_for(&session, |screen| line(screen, 1) == "10 50");
    assert_eq!(screen.lines.len(), 10);
    session.send(size(60, 12));
    wait_for(&session, |screen| line(screen, 2) == "12 60");
}

#[test]
fn pictures_stay_when_it_is_folded() {
    // One red pixel, as PNG and as it is.
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
    let room = Room::new();
    let session = room.bash();
    session.send(Command::Resize {
        cols: 80,
        rows: 24,
        cell_px: (10, 20),
    });
    let pictures =
        format!("\x1b_Ga=T,q=2,f=100;{PNG}\x1b\\\x1b_Ga=T,q=2,f=32,s=1,v=1;/wAA/w==\x1b\\");
    std::fs::write(room.file("pictures"), pictures).expect("written");
    run(&session, "cat pictures");
    // It is folded with the pictures in sight.
    run(&session, "seq 1 900000 | tr '\\n' '\\r'");
    let before = wait_for(&session, |screen| screen.pictures.len() == 2);
    assert!(session.leave(LIMIT * 2));
    drop(session);

    let session = room.resume();
    let after = wait_for(&session, |screen| screen.pictures.len() == 2);
    for (before, after) in before.pictures.iter().zip(&after.pictures) {
        assert_eq!(after.image.pixels, [255, 0, 0, 255]);
        assert_eq!((after.cell, after.row), (before.cell, before.row));
    }
}

#[test]
fn as_many_lines_come_back_as_were_wanted() {
    let room = Room::new();
    let mut options = options(&["/bin/sh", "-c", "seq 1 900000; echo end; read x"]);
    options.folder = room.folder.path().to_owned();
    options.lines = 60_000;
    let session = Session::start_lasting(options, &room.lasting()).expect("it starts");
    let ends = |screen: &grid::Screen| {
        screen
            .lines
            .iter()
            .any(|line| line.text.trim_end() == "end")
    };
    let before = wait_for(&session, ends).bar.total;
    assert!(before > 40_000, "{before}");
    assert!(session.leave(LIMIT * 2));
    drop(session);

    let found = find_lasting(&room.lasting().socket).expect("it can be asked");
    let found = found.expect("it goes on");
    let session = Session::resume(found, None, 60_000).expect("it comes back");
    let after = wait_for(&session, ends).bar.total;
    assert!(after > 40_000, "{after}");
}

#[test]
fn a_flood_is_folded_and_stays_the_same() {
    let room = Room::new();
    let session = room.bash();
    run(&session, "echo first");
    run(&session, "seq 1 1500000");
    run(&session, "echo middle");
    run(&session, "seq 60");
    // The shell says these things, and the engine doesn't know them.
    type_in(
        &session,
        "printf '\\033]7501;state=working:app=claude-code:msg=2YXYsdit2KjYpw==\\033\\\\\\033[8l\\033[31mred'; read -r x\n",
    );
    until("it works", || session.status().is_some());
    assert!(session.worked().is_some());
    let before = wait_for(&session, |screen| {
        screen.lines.iter().any(|line| line.text.starts_with("red"))
    });
    assert!(session.leave(LIMIT * 2));
    drop(session);

    let session = room.resume();
    let after = wait_for(&session, |screen| {
        screen.lines.iter().any(|line| line.text.starts_with("red"))
    });
    assert_eq!(after.lines, before.lines);
    assert_eq!(after.cursor, before.cursor);
    assert_eq!(after.as_received, before.as_received);
    assert_eq!(after.status, before.status);
    // That was before this window came.
    assert_eq!(session.worked(), None);
    assert_eq!(
        after.status.map(|status| status.message).as_deref(),
        Some("مرحبا")
    );
    let running = session.shell().running.expect("it still runs");
    assert!(running.starts_with("printf"), "{running}");
    type_in(&session, "\n");
    until("it ended", || session.shell().at_prompt);
    // From here, the last two commands can still be reached.
    session.send(Command::GoToCommand(-2));
    wait_for(&session, |screen| line(screen, 0) == "me> echo middle");
}

#[test]
fn older_output_stands_above_it_again() {
    let room = Room::new();
    let mut wish = options(&["/bin/sh", "-c", "echo new; exec cat"]);
    wish.before = "from last week\n".to_owned();
    let session = Session::start_lasting(wish, &room.lasting()).expect("the program starts");
    wait_for(&session, |screen| line(screen, 1) == "new");
    assert!(session.leave(LIMIT));
    drop(session);
    let session = room.resume();
    let screen = wait_for(&session, |screen| line(screen, 1) == "new");
    assert_eq!(line(&screen, 0), "from last week");
    assert!(screen.lines[0].look_of(0).dim);
}

#[test]
fn it_remembers_where_its_output_is_kept() {
    let room = Room::new();
    let keep = |name: &str| term::Keep {
        file: room.file(name),
        older: Vec::new(),
    };
    let mut wish = options(&["/bin/sh", "-c", "echo new; exec cat"]);
    wish.keep = Some(keep("kept"));
    let session = Session::start_lasting(wish, &room.lasting()).expect("the program starts");
    wait_for(&session, |screen| line(screen, 0) == "new");
    assert!(session.leave(LIMIT));
    drop(session);
    assert_eq!(room.read("kept"), "new\n");

    let found = find_lasting(&room.lasting().socket).expect("it can be asked");
    let found = found.expect("it goes on");
    assert_eq!(found.kept, Some(room.file("kept")));
    let session =
        Session::resume(found, Some(keep("kept")), term::USUAL_LINES).expect("it comes back");
    type_in(&session, "more\n");
    wait_for(&session, |screen| line(screen, 2) == "more");
    session.send(Command::Keep(Some(keep("elsewhere"))));
    assert!(session.leave(LIMIT));
    drop(session);
    assert_eq!(room.read("kept"), "new\n");
    assert_eq!(room.read("elsewhere"), "new\nmore\nmore\n");
    let found = find_lasting(&room.lasting().socket).expect("it can be asked");
    assert_eq!(
        found.expect("it goes on").kept,
        Some(room.file("elsewhere"))
    );
}

#[test]
fn the_program_finds_the_same_surroundings() {
    let room = Room::new();
    let names = "env | cut -d= -f1 | grep -E '^[A-Z_]+$' | sort > names; echo done; exec cat";
    let session = room.start(&["/bin/sh", "-c", names]);
    wait_for(&session, |screen| line(screen, 0) == "done");
    let lasting = room.read("names");
    let mut plain = options(&["/bin/sh", "-c", names]);
    plain.folder = room.folder.path().to_owned();
    let session = Session::start(plain).expect("the program starts");
    wait_for(&session, |screen| line(screen, 0) == "done");
    assert_eq!(lasting, room.read("names"));
}

#[test]
fn what_can_not_start_says_so() {
    let room = Room::new();
    let start = |options| Session::start_lasting(options, &room.lasting()).err();
    let error = start(options(&["/no/such/program"])).expect("it is not there");
    assert!(matches!(&error, SessionError::Start { program, .. } if program == "/no/such/program"));
    let mut wish = options(&["/bin/sh"]);
    wish.folder = "/no/such/folder".into();
    assert!(matches!(start(wish), Some(SessionError::Folder(_))));
    assert!(!room.lasting().socket.exists());
}

#[test]
fn only_this_person_can_reach_it() {
    let room = Room::new();
    let _session = room.start(&["/bin/cat"]);
    let about = std::fs::metadata(room.file("sockets")).expect("the folder");
    assert_eq!(about.permissions().mode() & 0o777, 0o700);
}

#[test]
fn one_from_another_version_is_left_alone() {
    let room = Room::new();
    let socket = room.lasting().socket;
    std::fs::create_dir_all(room.file("sockets")).expect("a folder");
    let listener = UnixListener::bind(&socket).expect("a socket");
    let other = std::thread::spawn(move || {
        let (mut window, _) = listener.accept().expect("a window");
        // The beginning that every version has: a byte, the kind, the length
        // and its number.
        window
            .write_all(&[b'T', 1, 4, 0, 0, 0, 99, 0, 0, 0])
            .expect("told");
        let mut asked = Vec::new();
        window.read_to_end(&mut asked).expect("the rest");
        asked
    });
    let error = find_lasting(&socket).expect_err("it is another version");
    assert!(matches!(error, SessionError::OtherVersion));
    let asked = other.join().expect("it was asked");
    assert_eq!(asked, [2, 0, 0, 0, 0], "it only asked to see it");
    std::fs::remove_file(&socket).expect("it is still there");
}
