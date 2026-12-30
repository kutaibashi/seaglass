//! Search in the output of a session.

// These start the programs of Linux. For Windows, see `windows.rs`.
#![cfg(unix)]

mod common;

use std::time::Instant;

use common::{LIMIT, options, start, wait_for};
use grid::{Found, Screen};
use term::{Command, Matches, Session};

fn find(session: &Session, text: &str, step: i32) {
    session.send(Command::Find {
        text: text.into(),
        pattern: false,
        step,
    });
}

/// Waits until the count is as expected.
fn counts(session: &Session, count: u32, current: u32) {
    let begin = Instant::now();
    let wanted = Some(Matches {
        count,
        current,
        wrong: false,
    });
    while session.matches() != wanted {
        assert!(
            begin.elapsed() < LIMIT,
            "{:?} and not {wanted:?}",
            session.matches()
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// The marked words, and the one the person is at in brackets.
fn marked(screen: &Screen) -> Vec<String> {
    let text = |found: &Found| -> String {
        let line = &screen.lines[usize::from(found.row)];
        let cells = usize::from(found.cells.start)..usize::from(found.cells.end);
        cells.map(|cell| line.text_of(cell)).collect()
    };
    let one = |found: &Found| {
        if found.current {
            format!("[{}]", text(found))
        } else {
            text(found)
        }
    };
    screen.found.iter().map(one).collect()
}

fn shows(session: &Session, line: &str) -> Screen {
    wait_for(session, |screen| {
        screen
            .lines
            .iter()
            .any(|known| known.text.trim_end() == line)
    })
}

const LONG: &str =
    "echo 'كتاب أحمد'; seq 200; echo 'إلى احمد وأحمد'; seq 300 303; echo end; exec sleep 9";

#[test]
fn every_place_is_found_and_shown() {
    let session = start(&["/bin/sh", "-c", LONG]);
    shows(&session, "end");
    find(&session, "أحمد", 0);
    counts(&session, 3, 3);
    let screen = wait_for(&session, |screen| !screen.found.is_empty());
    assert_eq!(marked(&screen), ["احمد", "[أحمد]"]);
    find(&session, "أحمد", -1);
    find(&session, "أحمد", -1);
    counts(&session, 3, 1);
    let screen = wait_for(&session, |screen| marked(screen) == ["[أحمد]"]);
    assert_eq!(
        screen.lines[usize::from(screen.found[0].row)]
            .text
            .trim_end(),
        "كتاب أحمد"
    );
    // Beyond the first one is the last.
    find(&session, "أحمد", -1);
    counts(&session, 3, 3);
    find(&session, "أحمد", 1);
    counts(&session, 3, 1);
    find(&session, "nowhere", 0);
    counts(&session, 0, 0);
    wait_for(&session, |screen| screen.found.is_empty());
    find(&session, "إلى", 0);
    counts(&session, 1, 1);
    session.send(Command::EndFind);
    wait_for(&session, |screen| screen.found.is_empty());
    assert_eq!(session.matches(), None);
}

#[test]
fn typing_on_stays_at_the_place() {
    let session = start(&[
        "/bin/sh",
        "-c",
        "echo cart; echo cat; echo car; echo end; exec sleep 9",
    ]);
    shows(&session, "end");
    find(&session, "ca", 0);
    counts(&session, 3, 3);
    find(&session, "ca", -1);
    find(&session, "ca", -1);
    counts(&session, 3, 1);
    find(&session, "car", 0);
    counts(&session, 2, 1);
    find(&session, "cart", 0);
    counts(&session, 1, 1);
}

#[test]
fn a_text_that_goes_on_in_the_next_row_is_found() {
    let mut options = options(&[
        "/bin/sh",
        "-c",
        "printf '0123456 ab cd ef\nend\n'; exec sleep 9",
    ]);
    options.cols = 10;
    let session = Session::start(options).expect("it starts");
    shows(&session, "end");
    find(&session, "ab cd", 0);
    counts(&session, 1, 1);
    let screen = wait_for(&session, |screen| !screen.found.is_empty());
    assert_eq!(marked(&screen), ["[ab]", "[ cd]"]);
}

#[test]
fn marks_go_with_the_text_while_more_is_printed() {
    let script = "echo needle; read go; seq 5; echo needle; exec sleep 9";
    let session = start(&["/bin/sh", "-c", script]);
    shows(&session, "needle");
    find(&session, "needle", 0);
    counts(&session, 1, 1);
    session.send(Command::Key(term::KeyPress {
        position: 28,
        text: "\r".into(),
        ..Default::default()
    }));
    // The person stays at the first one.
    counts(&session, 2, 1);
    let screen = wait_for(&session, |screen| marked(screen) == ["[needle]", "needle"]);
    assert_eq!(screen.found[0].row, 0);
}

#[test]
fn a_full_screen_program_is_searched_as_it_stands() {
    let script = "echo needle; printf '\\033[?1049hone needle here'; exec sleep 9";
    let session = start(&["/bin/sh", "-c", script]);
    shows(&session, "one needle here");
    find(&session, "NEEDLE", 0);
    counts(&session, 1, 1);
    let screen = wait_for(&session, |screen| !screen.found.is_empty());
    assert_eq!(marked(&screen), ["[needle]"]);
}

/// `cargo nextest run --release -p term --run-ignored only`
#[test]
#[ignore = "a measurement"]
fn ten_thousand_rows_are_searched_quickly() {
    let script = "for n in $(seq 10000); do echo \"$n قال أحمد إن الملف readme.md لا يظهر في القائمة\"; done; echo end; exec sleep 9";
    let session = start(&["/bin/bash", "-c", script]);
    shows(&session, "end");
    let begin = Instant::now();
    find(&session, "احمد", 0);
    while session.matches().is_none() {
        std::hint::spin_loop();
    }
    let took = begin.elapsed();
    eprintln!("{:?} for {:?}", took, session.matches());
    assert!(took.as_millis() < 50, "{took:?}");
}

#[test]
fn patterns_are_found_and_wrong_ones_told() {
    let session = start(&["/bin/sh", "-c", "echo 'E12 e7'; echo E345; exec sleep 9"]);
    shows(&session, "E345");
    let look = |text: &str| {
        session.send(Command::Find {
            text: text.into(),
            pattern: true,
            step: 0,
        });
    };
    look(r"E\d+");
    counts(&session, 2, 2);
    let screen = wait_for(&session, |screen| screen.found.len() == 2);
    assert_eq!(marked(&screen), ["E12", "[E345]"]);
    look(r"E(\d+");
    let begin = Instant::now();
    while !session.matches().is_some_and(|matches| matches.wrong) {
        assert!(begin.elapsed() < LIMIT, "nobody said that it is wrong");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn counting_shows_nothing() {
    let session = start(&["/bin/sh", "-c", "seq 300; exec sleep 9"]);
    shows(&session, "300");
    session.send(Command::Count {
        text: "7".into(),
        pattern: false,
        turn: 5,
    });
    let begin = Instant::now();
    // 7, 17, …, 297 and 70 to 79, 170 to 179, 270 to 279, of which two have both.
    while session.counted() != Some((5, 60)) {
        assert!(begin.elapsed() < LIMIT, "{:?}", session.counted());
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(session.matches(), None);
}
