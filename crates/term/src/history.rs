//! What happened in a session so far, for a window that comes later.

use std::io::Write;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ghostty_vt::screen::TrackedGridRef;
use ghostty_vt::{Terminal, TerminalOptions, snapshot};

use crate::keep::dimmed;
use crate::listings::{cursor, track};
use crate::messages::Progress;
use crate::pictures::keep_pictures;
use crate::session::{begins_with_a_blank, room_for};
use crate::signals::{Scanner, Signal};
use crate::status::Records;
use crate::wire::{Frame, HEAD, OUTPUT, head, write};

/// So much is kept as it came. Then it is folded into one snapshot.
const MOST: usize = 4 * 1024 * 1024;
/// Moments closer together are not told apart.
const MOMENT: Duration = Duration::from_millis(100);
/// Beyond this, what can't be folded is forgotten.
const TOO_MUCH: usize = 16 * MOST;
/// The longest sequence that a fold may cut through.
const UNFINISHED: usize = 1024 * 1024;

/// Frames that show a window the same as if it had been there.
pub(crate) struct History {
    frames: Vec<u8>,
    /// Where the last frame begins, if output can still be added to it.
    open: Option<usize>,
    /// A window has seen everything before this place.
    seen: usize,
    /// When the last frame was.
    time: SystemTime,
    size: Frame,
    secret: String,
    /// How many lines above the screen are worth keeping.
    lines: u32,
    /// When it has grown to this, it is folded.
    fold_at: usize,
}

impl History {
    pub(crate) fn new(cols: u16, rows: u16, lines: u32, secret: String) -> Self {
        let size = Frame::Size(cols, rows, (0, 0));
        let mut history = Self {
            size: size.clone(),
            frames: Vec::new(),
            open: None,
            seen: 0,
            time: UNIX_EPOCH,
            secret,
            lines,
            fold_at: MOST,
        };
        history.add(&size);
        history
    }

    pub(crate) fn add(&mut self, frame: &Frame) {
        self.open = None;
        // Nothing fails on the way into memory.
        let _failed = frame.write(&mut self.frames).is_err();
        if matches!(frame, Frame::Size(..)) {
            self.size = frame.clone();
        }
    }

    pub(crate) fn output(&mut self, bytes: &[u8], now: SystemTime) {
        let since = now.duration_since(self.time);
        if since.is_err() || since.is_ok_and(|since| since >= MOMENT) {
            self.time = now;
            self.add(&Frame::Time(now));
        }
        match self.open {
            Some(begin) => {
                self.frames.extend(bytes);
                let length = self.frames.len() - begin - HEAD;
                if let Ok(head) = head(OUTPUT, length) {
                    self.frames[begin..begin + HEAD].copy_from_slice(&head);
                }
            }
            None => {
                self.open = Some(self.frames.len());
                let _failed = write(&mut self.frames, OUTPUT, bytes).is_err();
            }
        }
        if self.frames.len() >= self.fold_at {
            self.fold();
        }
    }

    /// The window that saw everything is gone.
    pub(crate) fn seen(&mut self) {
        self.open = None;
        self.seen = self.frames.len();
    }

    /// Tells everything. What follows is live.
    pub(crate) fn tell(&self, to: &mut impl Write) -> std::io::Result<()> {
        let (seen, unseen) = self.frames.split_at(self.seen);
        to.write_all(seen)?;
        Frame::Seen.write(to)?;
        to.write_all(unseen)?;
        Frame::Live.write(to)
    }

    fn fold(&mut self) {
        match fold(&self.frames, &self.secret, self.lines, self.time) {
            Some(frames) => {
                // The longer it is, the longer folding takes.
                self.fold_at = frames.len() + MOST.max(frames.len() / 2);
                self.frames = frames;
                self.open = None;
                // What happened unseen before is on the screen all the same.
                self.seen = self.frames.len();
            }
            // In the middle of a long picture, perhaps. The next time may do.
            None if self.frames.len() < TOO_MUCH => self.fold_at = self.frames.len() + MOST,
            None => {
                self.fold_at = MOST;
                self.frames.clear();
                self.add(&self.size.clone());
                self.seen = self.frames.len();
            }
        }
    }
}

/// What the engine doesn't write down itself.
#[derive(Default)]
struct State {
    records: Records,
    as_received: bool,
    /// How the last command ended, if one did.
    ended: Option<Option<i32>>,
    prompt: Option<TrackedGridRef>,
    /// The shell waits at a prompt.
    at_prompt: bool,
    marked: bool,
    running: Option<(String, SystemTime)>,
    progress: Option<Progress>,
}

impl State {
    fn heed(&mut self, signal: Signal, terminal: &Terminal, now: SystemTime) {
        self.records.apply(&signal);
        match signal {
            Signal::ProgramOrdersText(itself) => self.as_received = itself,
            Signal::Reset => {
                self.as_received = false;
                self.progress = None;
            }
            Signal::Progress(progress) => self.progress = progress,
            Signal::PromptStarted => {
                self.progress = None;
                self.marked = true;
                self.at_prompt = true;
                self.prompt = cursor(terminal)
                    .and_then(|(row, _)| track(terminal, row))
                    .ok();
            }
            Signal::CommandStarted(command) => {
                self.at_prompt = false;
                self.progress = None;
                let secret = self.prompt.as_ref().is_some_and(|prompt| {
                    begins_with_a_blank(terminal, prompt).unwrap_or_default()
                });
                let command = if secret { String::new() } else { command };
                self.running = Some((command, now));
            }
            Signal::CommandEnded(code) => {
                self.running = None;
                self.ended = Some(code);
            }
            Signal::StatusQuery
            | Signal::Status(_)
            | Signal::StatusClear { .. }
            | Signal::Message(_) => {}
        }
    }

    /// The signals that lead to this state, in an order that keeps it.
    fn signals(self) -> Vec<Signal> {
        let mut signals = vec![Signal::ProgramOrdersText(self.as_received)];
        signals.extend(self.ended.map(Signal::CommandEnded));
        // A command stands behind the prompt where it was typed.
        signals.extend(self.marked.then_some(Signal::PromptStarted));
        let running = self.running.map(|(command, _)| command);
        signals.extend(running.map(Signal::CommandStarted));
        signals.extend(self.records.own().map(Signal::Status));
        signals.extend(self.progress.map(|far| Signal::Progress(Some(far))));
        signals
    }
}

/// The same history, as one snapshot. `None` when that can't be done now.
fn fold(frames: &[u8], secret: &str, lines: u32, last: SystemTime) -> Option<Vec<u8>> {
    let mut rest = frames;
    let mut terminal: Option<Terminal> = None;
    let mut scanner = Scanner::new(secret);
    let mut state = State::default();
    let mut now = UNIX_EPOCH;
    let mut size = None;
    while let Some(frame) = Frame::read(&mut rest).ok()? {
        match (frame, &mut terminal) {
            (Frame::Size(cols, rows, cell_px), known) => {
                size = Some(Frame::Size(cols, rows, cell_px));
                if known.is_none() {
                    let mut new = Terminal::new(TerminalOptions {
                        cols,
                        rows,
                        max_scrollback: room_for(lines),
                    })
                    .ok()?;
                    new.set_continuation_max_bytes(UNFINISHED).ok()?;
                    keep_pictures(&mut new).ok()?;
                    *known = Some(new);
                }
                let known = known.as_mut()?;
                known.resize(cols, rows, cell_px.0, cell_px.1).ok()?;
            }
            (Frame::Snapshot(bytes), known) => {
                let mut decoder = snapshot::Decoder::from_slice(&bytes);
                decoder.set_retain_continuation(true).ok()?;
                let mut old = decoder.decode().ok()?;
                old.set_scrollback_max_bytes(Some(room_for(lines))).ok()?;
                keep_pictures(&mut old).ok()?;
                *known = Some(old);
            }
            (Frame::Above(text), Some(terminal)) => terminal.vt_write(&dimmed(&text)),
            (Frame::Time(time), _) => now = time,
            (Frame::Marks(bytes), Some(terminal)) => {
                for (_, signal) in scanner.feed(&bytes) {
                    state.heed(signal, terminal, now);
                }
            }
            (Frame::Output(bytes), Some(terminal)) => {
                let mut done = 0;
                for (end, signal) in scanner.feed(&bytes) {
                    terminal.vt_write(&bytes[done..end]);
                    state.heed(signal, terminal, now);
                    done = end;
                }
                terminal.vt_write(&bytes[done..]);
            }
            _ => {}
        }
        if let Some(terminal) = &mut terminal {
            // Nobody waits for these answers any more.
            drop(terminal.events());
        }
    }
    let snapshot = snapshot::encode(&terminal?).ok()?;
    let since = state.running.as_ref().map(|(_, since)| *since);
    let secret = scanner.is_ours().then_some(secret);
    let unfinished = scanner.unfinished();
    let mut marks: Vec<u8> = (state.signals().iter())
        .flat_map(|signal| signal.encode(secret))
        .collect();
    marks.extend(unfinished);
    let mut folded = Vec::with_capacity(snapshot.len() + marks.len() + 100);
    for frame in [
        size?,
        Frame::Snapshot(snapshot.to_vec()),
        Frame::Time(since.unwrap_or(last)),
        Frame::Marks(marks),
        Frame::Time(last),
    ] {
        frame.write(&mut folded).ok()?;
    }
    Some(folded)
}

#[cfg(test)]
mod tests {
    use ghostty_vt::fmt::{Format, Formatter, FormatterOptions};

    use super::*;

    const SECRET: &str = "s";
    const OUTPUT: &str = "\x1b]7;file:///tmp\x1b\\\x1b]133;A;mark=s\x07me> \x1b]133;B\x07ls مشروع\r\n\
        \x1b]133;C;cmdline_url=ls%20-l;mark=s\x07\x1b[1;38;2;200;10;10mأحمر\x1b[0m \x1b]8;;https://a.b\x07رابط\x1b]8;;\x07\r\n\
        \x1b]7501;state=blocked:kind=question:app=claude-code:msg=2YXYsdit2KjYpw==\x1b\\\
        \x1b[8l\x1b[?1049h\x1b[2J\x1b[3;4Hفي الشاشة\x1b[?25l\x1b[?2004h\x1bPqabc\x1b\\👩‍👩‍👧 e\u{301}";

    fn whole(output: &[u8]) -> History {
        let mut history = History::new(40, 6, 1000, SECRET.to_owned());
        history.output(output, UNIX_EPOCH);
        history
    }

    /// What a window would show and know.
    fn shown(frames: &[u8]) -> (String, Vec<u8>) {
        let mut rest = frames;
        let (mut text, mut marks) = (String::new(), Vec::new());
        while let Some(frame) = Frame::read(&mut rest).expect("a frame") {
            match frame {
                Frame::Snapshot(bytes) => {
                    let terminal = snapshot::Decoder::from_slice(&bytes);
                    let terminal = terminal.decode().expect("a terminal");
                    let options = FormatterOptions::new()
                        .with_format(Format::Vt)
                        .with_modes(true)
                        .with_cursor(true)
                        .with_style(true)
                        .with_pwd(true);
                    let mut formatter = Formatter::new(&terminal, options).expect("a formatter");
                    let bytes = formatter.format_alloc().expect("its text");
                    text = String::from_utf8_lossy(&bytes).into_owned();
                }
                Frame::Marks(bytes) => marks = bytes,
                _ => {}
            }
        }
        (text, marks)
    }

    #[test]
    fn it_can_be_folded_anywhere() {
        let output = OUTPUT.as_bytes();
        let folded = |history: &History| {
            fold(&history.frames, SECRET, history.lines, history.time).expect("it can be folded")
        };
        let expected = shown(&folded(&whole(output)));
        assert!(expected.0.contains("في الشاشة"), "{expected:?}");
        assert!(!expected.1.is_empty());
        for cut in 0..=output.len() {
            let mut history = whole(&output[..cut]);
            history.frames = folded(&history);
            history.open = None;
            history.output(&output[cut..], UNIX_EPOCH);
            assert_eq!(shown(&folded(&history)), expected, "{cut}");
        }
    }

    #[test]
    fn what_can_not_be_folded_does_not_grow_without_end() {
        let mut history = whole(b"\x1b_Gf=100,m=1;");
        let picture = vec![b'A'; 1024 * 1024];
        for _ in 0..80 {
            history.output(&picture, UNIX_EPOCH);
            assert!(history.frames.len() <= TOO_MUCH + 2 * MOST);
        }
    }
}
