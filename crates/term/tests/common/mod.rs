//! Helpers shared by the tests that run real programs.
#![allow(dead_code, reason = "each test file uses its own part")]
#![allow(clippy::panic, reason = "this is how a test fails")]

use std::ffi::OsString;
use std::time::{Duration, Instant};

use grid::Screen;
use term::{Ending, Session, SessionOptions};

pub const LIMIT: Duration = Duration::from_secs(5);

pub fn options(command: &[&str]) -> SessionOptions {
    SessionOptions {
        program: command.iter().map(OsString::from).collect(),
        folder: std::env::temp_dir(),
        cols: 80,
        rows: 24,
        before: String::new(),
        keep: None,
        variables: Vec::new(),
        lines: term::USUAL_LINES,
    }
}

pub fn start(command: &[&str]) -> Session {
    Session::start(options(command)).expect("the program starts")
}

/// Waits until `done` accepts a screen, and returns that screen.
pub fn wait_for(session: &Session, mut done: impl FnMut(&Screen) -> bool) -> Screen {
    let begin = Instant::now();
    let mut last = None;
    while begin.elapsed() < LIMIT {
        if let Some(screen) = session.take_screen() {
            if done(&screen) {
                return screen;
            }
            last = Some(screen);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let shown: Vec<String> = last
        .iter()
        .flat_map(|screen: &Screen| &screen.lines)
        .map(|line| line.text.trim_end().to_owned())
        .filter(|text| !text.is_empty())
        .collect();
    panic!("the expected screen never came; the last one was {shown:#?}");
}

pub fn line(screen: &Screen, row: usize) -> &str {
    screen.lines[row].text.trim_end()
}

pub fn wait_for_ending(session: &Session) -> Ending {
    let begin = Instant::now();
    while begin.elapsed() < LIMIT {
        if let Some(ending) = session.ending() {
            return ending;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("the session never ended");
}
