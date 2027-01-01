//! Runs real programs in a session.

// These start the programs of Linux. For Windows, see `windows.rs`.
#![cfg(unix)]

mod common;

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use common::{LIMIT, line, options, start, wait_for, wait_for_ending};
use grid::{Bar, State};
use rustix::event::{PollFd, PollFlags, poll};
use term::{
    Asked, At, Colours, Command, Copied, Ending, Found, KeyPress, Link, MouseButton, MouseEvent,
    MouseKind, Origin, Reason, Session, SessionOptions, Target,
};

fn ending_of(command: &[&str]) -> Ending {
    match Session::start(options(command)) {
        Ok(session) => wait_for_ending(&session),
        Err(error) => Ending::Failed(error.to_string()),
    }
}

#[test]
fn shows_what_the_program_prints() {
    let session = start(&["/bin/sh", "-c", "printf 'مرحبا'; sleep 5"]);
    wait_for(&session, |screen| line(screen, 0) == "مرحبا");
}

#[test]
fn typed_text_reaches_the_program() {
    let session = start(&["/bin/cat"]);
    session.send(Command::Input("سلام\n".into()));
    // The first line is the terminal's own echo, the second is `cat` answering.
    wait_for(&session, |screen| line(screen, 1) == "سلام");
}

#[test]
fn says_when_the_program_ends() {
    assert_eq!(ending_of(&["/bin/sh", "-c", "exit 3"]), Ending::Exited(3));
}

#[test]
fn shows_the_last_words_of_a_program_that_ends_at_once() {
    let session = start(&["/bin/sh", "-c", "echo وداعا"]);
    assert_eq!(wait_for_ending(&session), Ending::Exited(0));
    wait_for(&session, |screen| line(screen, 0) == "وداعا");
}

#[test]
fn ends_with_the_shell_even_if_something_keeps_running_behind_it() {
    assert_eq!(
        ending_of(&["/bin/sh", "-c", "trap '' HUP; sleep 20 & exit 0"]),
        Ending::Exited(0)
    );
}

#[test]
fn says_when_the_program_cannot_start() {
    let Ending::Failed(why) = ending_of(&["/no/such/program"]) else {
        panic!("a missing program cannot start");
    };
    assert!(why.contains("/no/such/program"), "{why}");
}

#[test]
fn says_when_the_folder_is_gone() {
    let mut options = options(&["/bin/sh"]);
    options.folder = "/no/such/folder".into();
    let error = Session::start(options)
        .err()
        .expect("the folder is missing");
    assert!(error.to_string().contains("/no/such/folder"), "{error}");
}

#[test]
fn closing_ends_the_program() {
    let session = start(&["/bin/sh", "-c", "echo $$; exec sleep 100"]);
    let screen = wait_for(&session, |screen| !line(screen, 0).is_empty());
    let process = Path::new("/proc").join(line(&screen, 0));
    assert!(process.exists());
    session.send(Command::Close);
    let begin = Instant::now();
    while process.exists() {
        assert!(begin.elapsed() < Duration::from_secs(2), "still running");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_new_size_reaches_the_program() {
    let session = start(&["/bin/sh", "-c", "read go; stty size; sleep 5"]);
    session.send(Command::Resize {
        cols: 61,
        rows: 17,
        cell_px: (10, 20),
    });
    session.send(Command::Input("\n".into()));
    let screen = wait_for(&session, |screen| line(screen, 1) == "17 61");
    assert_eq!((screen.cols, screen.lines.len()), (61, 17));
}

#[test]
fn a_frame_the_program_is_still_drawing_is_not_shown() {
    let script = r"stty -echo; printf 'old\033[?2026h\r'; printf half; read go; printf '\rnew!\033[?2026l'; sleep 5";
    let session = start(&["/bin/sh", "-c", script]);
    wait_for(&session, |screen| line(screen, 0) == "old");
    std::thread::sleep(Duration::from_millis(100));
    assert!(session.take_screen().is_none(), "half a frame was shown");
    session.send(Command::Input("\n".into()));
    let shown = wait_for(&session, |_| true);
    assert_eq!(line(&shown, 0), "new!");
}

#[test]
fn nobody_is_told_what_stood_before_a_frame_that_is_being_drawn() {
    let script = r"stty -echo; printf 'old'; read go; printf '\033[?2026h\rnew'; read go; printf '!\033[?2026l'; sleep 5";
    let session = start(&["/bin/sh", "-c", script]);
    wait_for(&session, |screen| line(screen, 0) == "old");
    let look = || session.look(Duration::from_millis(500));
    assert_eq!(look().expect("an answer").rows, ["old"]);
    session.send(Command::Input("\n".into()));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(look(), None);
    session.send(Command::Input("\n".into()));
    let shown = wait_for(&session, |_| true);
    assert_eq!(line(&shown, 0), "new!");
    assert_eq!(look().expect("an answer").rows, ["new!"]);
}

#[test]
fn a_program_that_forgets_to_finish_a_frame_is_shown_after_a_second() {
    let session = start(&["/bin/sh", "-c", r"printf '\033[?2026hstuck'; sleep 9"]);
    wait_for(&session, |screen| line(screen, 0) == "stuck");
}

#[test]
fn typing_gets_through_while_the_program_floods_and_never_reads() {
    // 4 MB of typing into a program that only prints: the session must go on.
    let session = start(&["/bin/sh", "-c", "yes مرحبا"]);
    session.send(Command::Input(vec![b'x'; 4 << 20]));
    wait_for(&session, |screen| line(screen, 3) == "مرحبا");
    wait_for(&session, |screen| line(screen, 5) == "مرحبا");
}

#[test]
fn backspace_removes_a_whole_arabic_letter_in_a_plain_program() {
    let session = start(&["/bin/cat"]);
    session.send(Command::Input("سلام\u{7f}م\n".into()));
    wait_for(&session, |screen| line(screen, 1) == "سلام");
}

#[test]
fn closing_never_runs_a_half_typed_command() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut options = options(&["/bin/sh", "-i"]);
    options.folder = folder.path().to_owned();
    let session = Session::start(options).expect("the shell starts");
    session.send(Command::Input("touch typed-but-not-entered".into()));
    wait_for(&session, |screen| line(screen, 0).ends_with("entered"));
    drop(session);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(folder.path().read_dir().expect("readable").count(), 0);
}

fn is_awake(session: &Session, wait: Duration) -> bool {
    let wake = session.wake();
    let mut fds = [PollFd::new(&wake, PollFlags::IN)];
    let wait = wait.try_into().expect("a short wait");
    poll(&mut fds, Some(&wait)).expect("poll works") == 1
}

#[test]
fn wakes_the_window_for_a_new_screen_and_then_rests() {
    let session = start(&["/bin/sh", "-c", "read go; printf b; sleep 5"]);
    session.send(Command::Input("\n".into()));
    wait_for(&session, |screen| line(screen, 1) == "b");
    session.hush();
    assert!(!is_awake(&session, Duration::from_millis(100)));
    session.send(Command::Input("x".into()));
    assert!(is_awake(&session, Duration::from_secs(5)));
}

#[test]
fn answers_what_it_understands_before_the_next_question() {
    let folder = tempfile::tempdir().expect("a folder");
    let answer = folder.path().join("answer");
    let expected = b"\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\\x1b[?";
    // Some kinds of `head` write only when they have all they were asked for.
    let script = format!(
        r"stty raw -echo; printf '\033]7501;?\033\\\033[c'; head -c {} > '{}'; sleep 5",
        expected.len(),
        answer.display()
    );
    let session = start(&["/bin/sh", "-c", &script]);
    let begin = Instant::now();
    while begin.elapsed() < common::LIMIT {
        let _screen = session.take_screen();
        if let Ok(found) = std::fs::read(&answer)
            && found.len() >= expected.len()
        {
            assert_eq!(
                String::from_utf8_lossy(&found[..expected.len()]),
                String::from_utf8_lossy(expected)
            );
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no answer came: {:?}", std::fs::read(&answer));
}

#[test]
fn a_report_alone_wakes_the_window() {
    let script = r"printf 'ready'; sleep 0.2; printf '\033]7501;state=blocked:kind=permission:app=claude-code\033\\'; sleep 0.2; printf '\033]133;A\007'; sleep 5";
    let session = start(&["/bin/sh", "-c", script]);
    let screen = wait_for(&session, |screen| screen.status.is_some());
    let status = screen.status.as_ref().expect("a report");
    assert_eq!(
        (status.state, &*status.app),
        (State::Blocked, "claude-code")
    );
    assert_eq!(line(&screen, 0), "ready");
    wait_for(&session, |screen| screen.status.is_none());
    assert_eq!(session.worked(), None);
}

#[test]
fn when_a_program_began_to_work_is_known() {
    let says =
        |state: &str| format!("printf '\\033]7501;state={state}:app=codex\\033\\\\'; read -r x; ");
    let script = ["working", "working", "done", "working"].map(says).concat();
    let session = start(&["/bin/sh", "-c", &script]);
    let now = |state| {
        wait_for(&session, |screen| {
            (screen.status.as_ref()).is_some_and(|status| status.state == state)
        });
        session.worked().expect("a time")
    };
    let begin = std::time::SystemTime::now();
    let first = now(State::Working);
    assert!(first.duration_since(begin).is_ok_and(|later| later < LIMIT) || first <= begin);
    std::thread::sleep(Duration::from_millis(20));
    // It says the same again, and then that it is done.
    session.send(Command::Input("\n".into()));
    std::thread::sleep(Duration::from_millis(20));
    session.send(Command::Input("\n".into()));
    assert_eq!(now(State::Done), first);
    session.send(Command::Input("\n".into()));
    assert!(now(State::Working) > first);
}

#[test]
fn an_answer_to_its_question_is_no_new_beginning() {
    let says =
        |state: &str| format!("printf '\\033]7501;state={state}:app=codex\\033\\\\'; read -r x; ");
    let script = ["working", "blocked", "working", "done", "working"].map(says);
    let session = start(&["/bin/sh", "-c", &script.concat()]);
    let now = |state| {
        wait_for(&session, |screen| {
            (screen.status.as_ref()).is_some_and(|status| status.state == state)
        });
        session.worked().expect("a time")
    };
    let first = now(State::Working);
    for state in [State::Blocked, State::Working, State::Done] {
        std::thread::sleep(Duration::from_millis(20));
        session.send(Command::Input("\n".into()));
        assert_eq!(now(state), first, "{state:?}");
    }
    session.send(Command::Input("\n".into()));
    assert!(now(State::Working) > first);
}

#[test]
fn a_status_arrives_though_no_screen_is_taken() {
    let session = start(&[
        "/bin/sh",
        "-c",
        "sleep 0.2; printf '\\033]7501;state=blocked:app=claude-code\\033\\\\\\033]2;the topic\\007'; sleep 9",
    ]);
    // The first screen waits, as it does for a hidden session.
    assert!(is_awake(&session, LIMIT));
    session.hush();
    let begin = Instant::now();
    while session.status().is_none() || session.title().is_empty() {
        assert!(begin.elapsed() < LIMIT, "no news came");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(is_awake(&session, LIMIT), "nobody was told");
    assert_eq!(
        session.status().map(|status| status.state),
        Some(State::Blocked)
    );
    assert_eq!(session.title(), "the topic");
}

#[test]
fn hushing_leaves_the_screen_waiting() {
    let session = start(&["/bin/sh", "-c", "printf hello; sleep 9"]);
    assert!(is_awake(&session, LIMIT));
    session.hush();
    assert!(!is_awake(&session, Duration::from_millis(100)));
    assert!(session.take_screen().is_some());
}

#[test]
fn a_flood_nobody_looks_at_wakes_nobody() {
    let session = start(&[
        "sh",
        "-c",
        "printf a; read -r x; seq 1 50000; printf '\\033]2;done\\007'; sleep 9",
    ]);
    assert!(is_awake(&session, LIMIT));
    session.hush();
    session.send(Command::Input("\n".into()));
    let mut wakes = 0;
    let begin = Instant::now();
    while session.title() != "done" {
        assert!(begin.elapsed() < LIMIT);
        if is_awake(&session, Duration::from_millis(1)) {
            session.hush();
            wakes += 1;
        }
    }
    assert!(wakes <= 2, "{wakes}");
}

#[test]
fn work_is_over_when_the_program_is() {
    let script = r"printf '\033]7501;state=working\007'; sleep 0.2";
    let session = start(&["/bin/sh", "-c", script]);
    wait_for(&session, |screen| screen.status.is_some());
    wait_for(&session, |screen| screen.status.is_none());
}

#[test]
fn a_program_may_order_its_text_itself() {
    let script = r"printf '\033[8l'; sleep 0.2; printf '\033c'; sleep 5";
    let session = start(&["/bin/sh", "-c", script]);
    wait_for(&session, |screen| screen.as_received);
    wait_for(&session, |screen| !screen.as_received);
}

#[test]
fn text_that_a_program_turned_around_is_put_right() {
    // As Claude Code writes it on Windows, with the cursor behind the last letter.
    let script = "printf '● .Windows ىلع لمعت ةيبرعلا\\n────\\n❯ x\\n────\\n'; sleep 20";
    let session = start(&["/bin/sh", "-c", script]);
    wait_for(&session, |screen| line(screen, 3) == "────");
    session.send(Command::TurnsText(true));
    wait_for(&session, |screen| {
        line(screen, 0) == "● العربية تعمل على Windows."
    });
    // The first word is taken where it is read.
    let press = button(MouseButton::Left, 2);
    session.send(Command::Mouse(MouseEvent { clicks: 2, ..press }));
    wait_for(&session, |screen| screen.selected[0] == Some(2..9));
    session.send(Command::Copy(CTRL_SHIFT_C));
    let copied = wait_for_copied(&session).expect("it was copied");
    assert_eq!(copied.text, "العربية");
    session.send(Command::Find {
        text: "العربية".to_owned(),
        pattern: false,
        step: 0,
    });
    let screen = wait_for(&session, |screen| !screen.found.is_empty());
    let found = &screen.found[0];
    assert_eq!(
        (found.row, found.cells.clone(), found.current),
        (0, 2..9, true)
    );
    // The words say so, too, when that program has gone.
    session.send(Command::TurnsText(false));
    std::thread::sleep(Duration::from_millis(100));
    session.send(Command::EndFind);
    let screen = wait_for(&session, |screen| screen.found.is_empty());
    assert_eq!(line(&screen, 0), "● العربية تعمل على Windows.");
}

#[test]
fn only_what_that_program_printed_is_put_right() {
    // The folder's name reads as a word both ways. Only the last one was turned.
    let script = r#"mark() { printf '\033]133;%s\033\\' "$1"; }
        echo مشروع; mark A; printf 'C:/مشروع> '; mark B; echo 'claude مشروع'; mark C
        printf '● عورشم\n'; sleep 20"#;
    let session = start(&["/bin/sh", "-c", script]);
    wait_for(&session, |screen| line(screen, 2) == "● عورشم");
    session.send(Command::TurnsText(true));
    let screen = wait_for(&session, |screen| line(screen, 2) == "● مشروع");
    assert_eq!(line(&screen, 0), "مشروع");
    assert_eq!(line(&screen, 1), "C:/مشروع> claude مشروع");
    for (row, clicks, text) in [
        (0, 3, "مشروع"),
        (1, 3, "C:/مشروع> claude مشروع"),
        (2, 3, "● مشروع"),
    ] {
        let mut press = button(MouseButton::Left, 0);
        press.at.row = row;
        session.send(Command::Mouse(MouseEvent { clicks, ..press }));
        session.send(Command::Mouse(MouseEvent {
            kind: MouseKind::Release,
            clicks,
            ..press
        }));
        session.send(Command::Copy(CTRL_SHIFT_C));
        let copied = wait_for_copied(&session).expect("it was copied");
        assert_eq!(copied.text, text);
    }
}

fn wait_for_copied(session: &Session) -> Option<Copied> {
    wait_for_news(session, Session::take_copied)
}

fn wait_for_news<T>(session: &Session, take: impl Fn(&Session) -> Option<T>) -> Option<T> {
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_secs(5) {
        if let Some(news) = take(session) {
            return Some(news);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

const CTRL_SHIFT_C: KeyPress = KeyPress {
    position: 46,
    shift: true,
    ctrl: true,
    alt: false,
    meta: false,
    repeat: false,
    release: false,
    text: String::new(),
};

#[test]
fn selected_text_is_copied() {
    let session = start(&["/bin/sh", "-c", "printf 'one two'; sleep 5"]);
    wait_for(&session, |screen| line(screen, 0) == "one two");
    let press = MouseEvent {
        button: Some(MouseButton::Left),
        clicks: 1,
        ..MouseEvent::default()
    };
    session.send(Command::Mouse(press));
    session.send(Command::Mouse(MouseEvent {
        kind: MouseKind::Move,
        at: At { row: 0, cell: 2 },
        ..press
    }));
    wait_for(&session, |screen| screen.selected[0] == Some(0..3));
    session.send(Command::Copy(CTRL_SHIFT_C));
    let copied = Copied {
        text: "one".to_owned(),
        origin: Origin::Selection,
    };
    assert_eq!(wait_for_copied(&session), Some(copied));
}

fn button(button: MouseButton, cell: u16) -> MouseEvent {
    MouseEvent {
        button: Some(button),
        at: At { row: 0, cell },
        clicks: 1,
        ..MouseEvent::default()
    }
}

#[test]
fn what_was_selected_is_told_when_the_button_goes_up() {
    let session = start(&["/bin/sh", "-c", "printf 'one two'; sleep 5"]);
    wait_for(&session, |screen| line(screen, 0) == "one two");
    let press = button(MouseButton::Left, 0);
    session.send(Command::Mouse(press));
    let moved = MouseEvent {
        kind: MouseKind::Move,
        at: At { row: 0, cell: 2 },
        ..press
    };
    session.send(Command::Mouse(moved));
    wait_for(&session, |screen| screen.selected[0] == Some(0..3));
    assert_eq!(session.take_chosen(), None);
    session.send(Command::Mouse(MouseEvent {
        kind: MouseKind::Release,
        ..moved
    }));
    let chosen = wait_for_news(&session, Session::take_chosen);
    assert_eq!(chosen.as_deref(), Some("one"));
}

#[test]
fn the_middle_and_the_right_button_ask_for_a_paste_and_a_menu() {
    let session = start(&["/bin/sh", "-c", "printf 'https://a.example/ no'; sleep 5"]);
    wait_for(&session, |screen| line(screen, 0).ends_with("no"));
    session.send(Command::Mouse(button(MouseButton::Middle, 3)));
    let asked = wait_for_news(&session, Session::take_asked);
    assert_eq!(asked, Some(Asked::Paste));
    session.send(Command::Mouse(MouseEvent {
        kind: MouseKind::Release,
        ..button(MouseButton::Middle, 3)
    }));
    let link = Link {
        target: Target::Web("https://a.example/".to_owned()),
        text_differs: false,
    };
    for (cell, link) in [(3, Some(link)), (20, None)] {
        session.send(Command::Mouse(button(MouseButton::Right, cell)));
        let asked = wait_for_news(&session, Session::take_asked);
        let selected = false;
        assert_eq!(asked, Some(Asked::Menu { link, selected }));
        session.send(Command::Mouse(MouseEvent {
            kind: MouseKind::Release,
            ..button(MouseButton::Right, cell)
        }));
    }
    // With something selected, it can be copied.
    session.send(Command::Mouse(MouseEvent {
        clicks: 2,
        ..button(MouseButton::Left, 20)
    }));
    session.send(Command::Mouse(MouseEvent {
        kind: MouseKind::Release,
        ..button(MouseButton::Left, 20)
    }));
    session.send(Command::Mouse(button(MouseButton::Right, 20)));
    let asked = wait_for_news(&session, Session::take_asked);
    let (link, selected) = (None, true);
    assert_eq!(asked, Some(Asked::Menu { link, selected }));
}

#[test]
fn a_program_that_wants_the_buttons_gets_them_unless_shift_is_held() {
    let script = r"stty raw -echo; printf '\033[?1000h\033[?1006hready'; exec cat -v";
    let session = start(&["/bin/sh", "-c", script]);
    wait_for(&session, |screen| line(screen, 0) == "ready");
    session.send(Command::Mouse(button(MouseButton::Right, 0)));
    wait_for(&session, |screen| line(screen, 0) == "ready^[[<2;1;1M");
    session.send(Command::Mouse(MouseEvent {
        kind: MouseKind::Release,
        ..button(MouseButton::Right, 0)
    }));
    wait_for(&session, |screen| line(screen, 0).ends_with("m"));
    assert_eq!(session.take_asked(), None);
    session.send(Command::Mouse(MouseEvent {
        shift: true,
        ..button(MouseButton::Middle, 0)
    }));
    let asked = wait_for_news(&session, Session::take_asked);
    assert_eq!(asked, Some(Asked::Paste));
}

#[test]
fn the_place_in_the_output_is_known_and_can_be_chosen() {
    let session = start(&["/bin/sh", "-c", "seq 100; exec cat"]);
    let bar = |above| Bar { total: 101, above };
    wait_for(&session, |screen| screen.bar == bar(77));
    session.send(Command::ScrollTo(10));
    let screen = wait_for(&session, |screen| screen.bar == bar(10));
    assert_eq!(line(&screen, 0), "11");
    // There is nothing below the end.
    session.send(Command::ScrollTo(5000));
    wait_for(&session, |screen| screen.bar == bar(77));
}

#[test]
fn copying_nothing_never_interrupts_a_program() {
    // `cat -v` shows the keys it gets. The first program can't tell the key
    // from Ctrl+C, the second one asked to.
    let script = |setup: &str| format!("stty raw -echo; printf '{setup}ready'; exec cat -v");
    for (setup, answer) in [("", "ready!"), (r"\033[>1u", "ready^[[99;6u!")] {
        let session = start(&["/bin/sh", "-c", &script(setup)]);
        wait_for(&session, |screen| line(screen, 0) == "ready");
        session.send(Command::Copy(CTRL_SHIFT_C));
        session.send(Command::Input(b"!".into()));
        wait_for(&session, |screen| line(screen, 0) == answer);
    }
}

#[test]
fn where_no_command_is_marked_nothing_is_taken_for_one() {
    let session = start(&["/bin/sh", "-c", "seq 100; exec cat"]);
    wait_for(&session, |screen| {
        screen.lines.iter().any(|line| line.text.starts_with("100"))
    });
    session.send(Command::CopyOutput);
    let nothing = Copied {
        text: String::new(),
        origin: Origin::LastOutput,
    };
    assert_eq!(wait_for_copied(&session), Some(nothing));
}

#[test]
fn typing_goes_back_to_the_end() {
    let session = start(&["/bin/sh", "-c", "seq 100; exec cat"]);
    wait_for(&session, |screen| {
        screen.lines.iter().any(|line| line.text.starts_with("100"))
    });
    session.send(Command::Wheel(-90, MouseEvent::default()));
    wait_for(&session, |screen| {
        !screen.lines.iter().any(|line| line.text.starts_with("100"))
    });
    session.send(Command::Key(KeyPress {
        position: 30,
        text: "a".to_owned(),
        ..KeyPress::default()
    }));
    wait_for(&session, |screen| {
        screen.lines.iter().any(|line| line.text.starts_with("100"))
    });
}

#[test]
fn a_program_may_write_the_clipboard_but_not_read_it() {
    let script = r"printf '\033]52;c;2YXYsdit2KjYpw==\007'; stty raw -echo min 0 time 5; printf '\033]52;c;?\007'; n=$(cat | wc -c); printf 'got %s' $n; sleep 5";
    let session = start(&["/bin/sh", "-c", script]);
    let copied = wait_for_copied(&session).expect("a copy");
    assert_eq!(copied.origin, Origin::Program);
    assert_eq!(copied.text, "مرحبا");
    wait_for(&session, |screen| line(screen, 0) == "got 0");
}

#[test]
fn a_paste_is_marked_for_programs_that_want_it() {
    let session = start(&[
        "/bin/sh",
        "-c",
        r"stty raw -echo; printf '\033[?2004hready'; exec cat -v",
    ]);
    wait_for(&session, |screen| line(screen, 0) == "ready");
    session.send(Command::Paste("one\ttwo".to_owned()));
    wait_for(&session, |screen| {
        line(screen, 0).starts_with("ready^[[200~one") && line(screen, 0).ends_with("two^[[201~")
    });
}

#[test]
fn a_doubtful_paste_waits_for_a_word() {
    let session = start(&["/bin/sh", "-c", "stty raw -echo; printf ready; exec cat -v"]);
    wait_for(&session, |screen| line(screen, 0) == "ready");
    session.send(Command::Paste("a\u{202E}b".to_owned()));
    let question = wait_for_news(&session, Session::take_question).expect("a question");
    assert_eq!(question.reason, Reason::HiddenControls);
    assert_eq!(question.shown, "a<U+202E>b");
    session.send(Command::PasteAnyway(question.shown));
    wait_for(&session, |screen| line(screen, 0) == "readya<U+202E>b");
}

#[test]
fn a_click_on_a_link_survives_the_next_move() {
    let session = start(&["/bin/sh", "-c", "printf 'https://a.example/ no'; sleep 5"]);
    wait_for(&session, |screen| line(screen, 0).ends_with("no"));
    for (cell, open) in [(3, true), (20, false)] {
        session.send(Command::FindLink {
            at: At { row: 0, cell },
            open,
        });
    }
    // Both answers are there before anybody looks.
    thread::sleep(Duration::from_millis(200));
    let found = session.take_link().expect("an answer");
    assert!(found.open);
    assert!(found.link.is_some());
}

#[test]
fn links_are_found_on_the_screen() {
    // The first address is longer than a row. The second hides another one.
    let long = format!("https://example.com/{}", "a".repeat(90));
    let output = format!(
        r"printf 'x {long}\r\n\033]8;;https://evil.example/\033\\bank.com\033]8;;\033\\ no /tmp'; sleep 5"
    );
    let session = start(&["/bin/sh", "-c", &output]);
    wait_for(&session, |screen| line(screen, 2).ends_with("/tmp"));
    let find = |row, cell| {
        session.send(Command::FindLink {
            at: At { row, cell },
            open: true,
        });
        let found: Found = wait_for_news(&session, Session::take_link).expect("an answer");
        assert!(found.open);
        found.link
    };
    let link = |target, text_differs| {
        Some(Link {
            target,
            text_differs,
        })
    };
    assert_eq!(find(0, 0), None);
    assert_eq!(find(0, 5), link(Target::Web(long.clone()), false));
    assert_eq!(find(1, 5), link(Target::Web(long.clone()), false));
    let evil = Target::Web("https://evil.example/".to_owned());
    assert_eq!(find(2, 1), link(evil, true));
    assert_eq!(find(2, 9), None);
    let folder = Target::File {
        path: "/tmp".into(),
        line: None,
    };
    assert_eq!(find(2, 14), link(folder, false));
}

fn colours(red: [u8; 3], night: bool) -> Command {
    let mut sixteen = [[0; 3]; 16];
    sixteen[1] = red;
    Command::Colours(Box::new(Colours {
        text: [0xe9, 0xf0, 0xf1],
        ground: [0x0c, 0x18, 0x1d],
        cursor: [0x8b, 0xe3, 0xf0],
        sixteen,
        night,
    }))
}

#[test]
fn programs_learn_the_colours() {
    let session = start(&[
        "/bin/sh",
        "-c",
        r"stty raw -echo; printf ready; head -c1 > /dev/null
          printf '\033[2J\033[H\033]11;?\007\033[?996n\033[?2031h'; exec cat -v",
    ]);
    wait_for(&session, |screen| line(screen, 0) == "ready");
    session.send(colours([1, 2, 3], true));
    session.send(Command::Input("x".into()));
    wait_for(&session, |screen| {
        let line = line(screen, 0);
        line.contains("]11;rgb:0c0c/1818/1d1d") && line.ends_with("^[[?997;1n")
    });
    // Who asked to hear of it is told when day comes.
    session.send(colours([1, 2, 3], false));
    wait_for(&session, |screen| line(screen, 0).ends_with("^[[?997;2n"));
}

#[test]
fn new_colours_reach_what_is_on_the_screen() {
    let session = start(&["/bin/sh", "-c", r"printf '\033[31mred'; sleep 5"]);
    let red = |colour: [u8; 3]| {
        move |screen: &grid::Screen| {
            line(screen, 0) == "red" && screen.lines[0].look_of(0).fg == Some(colour)
        }
    };
    session.send(colours([1, 2, 3], true));
    wait_for(&session, red([1, 2, 3]));
    session.send(colours([4, 5, 6], true));
    wait_for(&session, red([4, 5, 6]));
}

#[test]
fn the_title_is_one_plain_line() {
    let session = start(&[
        "/bin/sh",
        "-c",
        "printf '\\033]2;مشروع \u{202E}x\\033\\\\ok'; sleep 5",
    ]);
    let screen = wait_for(&session, |screen| line(screen, 0) == "ok");
    assert_eq!(screen.title, "مشروع x");
}

#[test]
fn a_title_that_is_cut_inside_a_letter_ends_nothing() {
    // The engine keeps 1024 bytes of a title, wherever that cuts it.
    let title = format!("x{}", "ب".repeat(600));
    let script = format!(
        "printf '\\033]2;before\\007one'; sleep 0.2; printf '\\033]2;{title}\\007 two'; read answer; echo $answer"
    );
    let session = start(&["/bin/sh", "-c", &script]);
    let screen = wait_for(&session, |screen| line(screen, 0) == "one two");
    assert_eq!(screen.title, "before");
    session.send(Command::Input(b"three\r".into()));
    wait_for(&session, |screen| {
        screen
            .lines
            .iter()
            .any(|line| line.text.starts_with("three"))
    });
}

#[test]
fn every_link_in_sight_is_found_once() {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("ملف.txt"), "").expect("written");
    let text = "see https://a.b/c and ملف.txt:7 .\\r\\n\
                \\033]8;;https://c.d\\033\\\\two words\\033]8;;\\033\\\\ (http://e.f)";
    let line = format!("printf '{text}'; exec sleep 9");
    let session = Session::start(SessionOptions {
        folder: folder.path().to_owned(),
        ..options(&["/bin/sh", "-c", &line])
    })
    .expect("a session");
    wait_for(&session, |screen| screen.lines[1].text.contains("e.f"));
    session.send(Command::FindHints);
    let hints = wait_for_news(&session, Session::take_hints).expect("an answer");
    let web = |address: &str| Target::Web(address.into());
    let file = Target::File {
        path: folder.path().join("ملف.txt"),
        line: Some(7),
    };
    let found: Vec<_> = (hints.into_iter())
        .map(|hint| (hint.at.row, hint.at.cell, hint.link.target))
        .collect();
    assert_eq!(
        found,
        [
            (0, 4, web("https://a.b/c")),
            (0, 22, file),
            (1, 0, web("https://c.d")),
            (1, 10, web("http://e.f")),
        ]
    );
}
