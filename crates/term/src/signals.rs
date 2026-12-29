//! Finds, in a program's output, the signals the engine does not pass on.
//!
//! - `OSC 7501`: what a program says about its work
//!   (<https://www.superlogical.com/rex/docs/build/program-status>, revision 0.4).
//! - `OSC 133`: the shell's marks around prompts and commands.
//! - `OSC 9`, `OSC 99` and `OSC 777`: messages and progress of any program.
//! - `CSI 8 l` and `CSI 8 h`: whether the program orders mixed text itself.

use base64::Engine as _;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use grid::{Kind, Report, State};

use crate::messages::{Message, Nine, Parts, Progress, nine, ninety_nine, seven};

/// What a program told the terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    /// It asks whether we understand reports.
    StatusQuery,
    /// It reports on its work.
    Status(Report),
    /// It takes back a report and those below it. Empty means all.
    StatusClear {
        /// The piece of work.
        id: String,
    },
    /// Whether it puts mixed Arabic and English in order itself.
    ProgramOrdersText(bool),
    /// The shell starts a command. The text is empty when the shell didn't say.
    CommandStarted(String),
    /// The command ended with this code.
    CommandEnded(Option<i32>),
    /// The shell shows its prompt.
    PromptStarted,
    /// A message for the person.
    Message(Message),
    /// How far a program is, or that it no longer says so.
    Progress(Option<Progress>),
    /// Everything starts anew.
    Reset,
}

impl Signal {
    /// The sequence that says the same. The secret is that of our script, if
    /// it speaks here.
    pub(crate) fn encode(&self, secret: Option<&str>) -> Vec<u8> {
        let mark = secret.map_or_else(String::new, |secret| format!(";mark={secret}"));
        let words = match self {
            Self::StatusQuery => "7501;?".to_owned(),
            Self::Status(report) => encode_report(report),
            Self::StatusClear { id } => format!("7501;state=clear:id={id}"),
            Self::ProgramOrdersText(true) => return b"\x1b[8l".to_vec(),
            Self::ProgramOrdersText(false) => return b"\x1b[8h".to_vec(),
            Self::CommandStarted(command) => {
                let all = percent_encoding::NON_ALPHANUMERIC;
                let command = percent_encoding::utf8_percent_encode(command, all);
                format!("133;C;cmdline_url={command}{mark}")
            }
            Self::CommandEnded(Some(code)) => format!("133;D;{code}{mark}"),
            Self::CommandEnded(None) => format!("133;D{mark}"),
            Self::PromptStarted => format!("133;A{mark}"),
            Self::Message(message) => return message.encode(),
            Self::Progress(None) => "9;4;0;0".to_owned(),
            Self::Progress(Some(progress)) => {
                let state = if progress.failed { 2 } else { 1 };
                format!("9;4;{state};{}", progress.share)
            }
            Self::Reset => return b"\x1bc".to_vec(),
        };
        format!("\x1b]{words}\x1b\\").into_bytes()
    }
}

fn encode_report(report: &Report) -> String {
    let state = match report.state {
        State::Idle => "idle",
        State::Working => "working",
        State::Done => "done",
        State::Blocked => "blocked",
        State::Error => "error",
    };
    let mut words = format!("7501;state={state}");
    let kind = report.kind.map(|kind| match kind {
        Kind::Permission => "permission",
        Kind::Question => "question",
        Kind::Auth => "auth",
    });
    let encoded = |text: &str| base64::engine::general_purpose::STANDARD.encode(text);
    for (key, value) in [
        ("kind", kind.unwrap_or_default()),
        ("id", &report.id),
        ("app", &report.app),
        ("title", &encoded(&report.title)),
        ("msg", &encoded(&report.message)),
    ] {
        if !value.is_empty() {
            words.push_str(&format!(":{key}={value}"));
        }
    }
    words
}

/// The answer to [`Signal::StatusQuery`].
pub const STATUS_ANSWER: &[u8] =
    b"\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";

/// Longer signals are not kept whole.
const LONGEST: usize = 16 * 1024;
/// The protocol's own limit for a report, with its first and last letters.
const LONGEST_REPORT: usize = 4096;

/// Where in a sequence the output was cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Place {
    /// Ordinary text.
    #[default]
    Text,
    /// Just after ESC.
    Escape,
    /// In a two-part escape sequence, such as `ESC ( B`.
    EscapeRest,
    /// After `ESC [`.
    Control,
    /// After `ESC ]`.
    Command,
    /// In a picture or device string, whose content is not for us.
    Foreign,
    /// After an ESC that may end a [`Place::Command`].
    CommandEscape,
}

/// Reads output piece by piece. A signal may be cut anywhere.
#[derive(Debug, Default)]
pub struct Scanner {
    place: Place,
    /// What the sequence carries so far.
    held: Vec<u8>,
    /// More came than `held` keeps.
    cut: bool,
    secret: Vec<u8>,
    /// Our own script speaks here.
    ours: bool,
    parts: Parts,
}

impl Scanner {
    /// Knows the marks of our own script by a secret. Once it has seen one,
    /// those of other shells, such as one behind `ssh`, count for nothing.
    #[must_use]
    pub fn new(secret: &str) -> Self {
        Self {
            secret: secret.into(),
            ..Self::default()
        }
    }

    /// The signals in the next piece of output, each with the position just
    /// after it.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<(usize, Signal)> {
        let mut found = Vec::new();
        let mut at = 0;
        while let Some(rest) = bytes.get(at..).filter(|rest| !rest.is_empty()) {
            if self.place == Place::Text {
                match memchr::memchr(0x1b, rest) {
                    Some(skip) => at += skip + 1,
                    None => break,
                }
                self.place = Place::Escape;
            } else {
                at += 1;
                if let Some(signal) = self.step(rest[0]) {
                    found.push((at, signal));
                }
            }
        }
        found
    }

    /// Whether our own script speaks here.
    pub(crate) fn is_ours(&self) -> bool {
        self.ours
    }

    /// The sequence that has begun and not ended, for another scanner. What
    /// would not be kept is not in it.
    pub(crate) fn unfinished(&self) -> Vec<u8> {
        let (begin, end): (&[u8], &[u8]) = match self.place {
            Place::Text => return Vec::new(),
            Place::Escape => return b"\x1b".to_vec(),
            Place::EscapeRest => return b"\x1b(".to_vec(),
            Place::Foreign => return b"\x1bP".to_vec(),
            Place::Control => (b"\x1b[", b""),
            Place::Command => (b"\x1b]", b""),
            Place::CommandEscape => (b"\x1b]", b"\x1b"),
        };
        // One letter more than what is kept says that it was cut.
        let cut: &[u8] = if self.cut { b"0" } else { b"" };
        [begin, &self.held, cut, end].concat()
    }

    /// One byte inside a sequence.
    fn step(&mut self, byte: u8) -> Option<Signal> {
        // These end every sequence without carrying it out.
        if matches!(byte, 0x18 | 0x1a) {
            self.place = Place::Text;
            return None;
        }
        match self.place {
            Place::Text => {}
            Place::Escape => return self.after_escape(byte),
            Place::EscapeRest => match byte {
                0x1b => self.place = Place::Escape,
                0x30..=0x7e => self.place = Place::Text,
                _ => {}
            },
            Place::Control => match byte {
                0x1b => self.place = Place::Escape,
                0x40..=0x7e => {
                    self.place = Place::Text;
                    return self.control(byte);
                }
                0x20..=0x3f => self.hold(byte),
                _ => {}
            },
            Place::Command => match byte {
                0x07 => {
                    self.place = Place::Text;
                    return self.command();
                }
                0x1b => self.place = Place::CommandEscape,
                _ => self.hold(byte),
            },
            Place::CommandEscape => {
                if byte == b'\\' {
                    self.place = Place::Text;
                    return self.command();
                }
                return self.after_escape(byte);
            }
            Place::Foreign => {
                if byte == 0x1b {
                    self.place = Place::Escape;
                }
            }
        }
        None
    }

    fn after_escape(&mut self, byte: u8) -> Option<Signal> {
        self.held.clear();
        self.cut = false;
        self.place = match byte {
            0x1b => Place::Escape,
            b'[' => Place::Control,
            b']' => Place::Command,
            b'P' | b'_' | b'^' | b'X' => Place::Foreign,
            0x20..=0x2f => Place::EscapeRest,
            _ => Place::Text,
        };
        (byte == b'c').then_some(Signal::Reset)
    }

    fn hold(&mut self, byte: u8) {
        if self.held.len() < LONGEST {
            self.held.push(byte);
        } else {
            self.cut = true;
        }
    }

    /// A finished `CSI` sequence.
    fn control(&self, last: u8) -> Option<Signal> {
        let itself = match last {
            b'l' => true,
            b'h' => false,
            _ => return None,
        };
        let plain = self
            .held
            .iter()
            .all(|byte| byte.is_ascii_digit() || *byte == b';');
        let named = self
            .held
            .split(|byte| *byte == b';')
            .any(|mode| mode == b"8");
        (plain && named).then_some(Signal::ProgramOrdersText(itself))
    }

    /// A finished `OSC` sequence.
    fn command(&mut self) -> Option<Signal> {
        if let Some(pairs) = self.held.strip_prefix(b"7501;") {
            // `ESC ]` and `ESC \` count too.
            let fits = !self.cut && self.held.len() + 4 <= LONGEST_REPORT;
            fits.then(|| report(pairs)).flatten()
        } else if let Some(rest) = self.held.strip_prefix(b"9;") {
            nine(rest).map(|said| match said {
                Nine::Message(message) => Signal::Message(message),
                Nine::Progress(progress) => Signal::Progress(progress),
            })
        } else if let Some(rest) = self.held.strip_prefix(b"99;") {
            ninety_nine(rest, &mut self.parts).map(Signal::Message)
        } else if let Some(rest) = self.held.strip_prefix(b"777;") {
            seven(rest).map(Signal::Message)
        } else {
            let mark = self.held.strip_prefix(b"133;")?;
            let secret = mark
                .split(|byte| *byte == b';')
                .find_map(|part| part.strip_prefix(b"mark="));
            let ours = !self.secret.is_empty() && secret == Some(&*self.secret);
            self.ours |= ours;
            (ours == self.ours).then(|| shell_mark(mark)).flatten()
        }
    }
}

fn shell_mark(mark: &[u8]) -> Option<Signal> {
    let mut parts = mark.split(|byte| *byte == b';');
    match parts.next()? {
        b"A" => Some(Signal::PromptStarted),
        b"C" => {
            let command = parts.find_map(|part| part.strip_prefix(b"cmdline_url="));
            let command = percent_encoding::percent_decode(command.unwrap_or_default());
            Some(Signal::CommandStarted(
                command.decode_utf8_lossy().into_owned(),
            ))
        }
        b"D" => {
            let code = parts.next().and_then(|code| std::str::from_utf8(code).ok());
            Some(Signal::CommandEnded(
                code.and_then(|code| code.parse().ok()),
            ))
        }
        _ => None,
    }
}

/// Reads what follows `OSC 7501 ;`.
fn report(pairs: &[u8]) -> Option<Signal> {
    if pairs == b"?" {
        return Some(Signal::StatusQuery);
    }
    let mut state = None;
    let (mut id, mut kind, mut app, mut title, mut message) = ("", "", "", "", "");
    for pair in pairs.split(|byte| *byte == b':') {
        let Ok(pair) = std::str::from_utf8(pair) else {
            continue;
        };
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if key.len() > 16 {
            return None;
        }
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"_.,+/=-".contains(&byte);
        if !value.bytes().all(allowed) {
            continue;
        }
        match key {
            "state" => state = Some(value),
            "id" => id = value,
            "kind" => kind = value,
            "app" => app = value,
            "title" => title = value,
            "msg" => message = value,
            _ => {}
        }
    }
    if !is_id(id) || title.len() > 256 || message.len() > 2732 {
        return None;
    }
    let state = match state? {
        "idle" => State::Idle,
        "working" => State::Working,
        "done" => State::Done,
        "blocked" => State::Blocked,
        "error" => State::Error,
        "clear" => return Some(Signal::StatusClear { id: id.to_owned() }),
        _ => return None,
    };
    let kind = match kind {
        "permission" => Some(Kind::Permission),
        "question" => Some(Kind::Question),
        "auth" => Some(Kind::Auth),
        _ => None,
    };
    Some(Signal::Status(Report {
        id: id.to_owned(),
        state,
        kind: kind.filter(|_| state == State::Blocked),
        app: if is_name(app) { app } else { "" }.to_owned(),
        title: readable(title)?,
        message: readable(message)?,
    }))
}

fn is_name(name: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"_.+-".contains(&byte);
    (1..=32).contains(&name.len()) && name.bytes().all(allowed)
}

fn is_id(id: &str) -> bool {
    id.is_empty() || (id.len() <= 128 && id.split('/').count() <= 8 && id.split('/').all(is_name))
}

/// The text in a base64 value. `None` when it is broken or could act on the
/// terminal. Letters that change the direction of text around it are left out.
fn readable(value: &str) -> Option<String> {
    let base64 = GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    let text = String::from_utf8(base64.decode(value).ok()?).ok()?;
    if text.chars().any(char::is_control) {
        return None;
    }
    Some(text.chars().filter(|c| !turns(*c)).collect())
}

/// Whether a sign that nobody sees changes the direction of text around it.
pub(crate) fn turns(sign: char) -> bool {
    matches!(
        sign,
        '\u{61C}' | '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{FEFF}'
    ) || matches!(sign, '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}')
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCKED: &str =
        "\x1b]7501;state=blocked:kind=permission:app=claude-code:msg=QXBwbHk/\x1b\\";

    fn all(output: &str) -> Vec<Signal> {
        Scanner::default()
            .feed(output.as_bytes())
            .into_iter()
            .map(|(_, signal)| signal)
            .collect()
    }

    fn status(pairs: &str) -> Option<Report> {
        match all(&format!("\x1b]7501;{pairs}\x07")).pop() {
            Some(Signal::Status(report)) => Some(report),
            _ => None,
        }
    }

    #[test]
    fn what_is_encoded_again_says_the_same() {
        let report = Report {
            id: "main/tests".to_owned(),
            title: "عنوان".to_owned(),
            ..blocked()
        };
        for signal in [
            Signal::StatusQuery,
            Signal::Status(blocked()),
            Signal::Status(report),
            Signal::StatusClear { id: String::new() },
            Signal::StatusClear {
                id: "main".to_owned(),
            },
            Signal::ProgramOrdersText(true),
            Signal::ProgramOrdersText(false),
            Signal::CommandStarted("echo 'a;b' مرحبا %41\n".to_owned()),
            Signal::CommandEnded(Some(130)),
            Signal::CommandEnded(None),
            Signal::PromptStarted,
            Signal::Message(Message {
                title: "a;b".to_owned(),
                text: "تم; البناء".to_owned(),
            }),
            Signal::Progress(None),
            Signal::Progress(Some(Progress {
                share: 40,
                failed: true,
            })),
            Signal::Reset,
        ] {
            for secret in [None, Some("secret")] {
                let mut scanner = Scanner::new("secret");
                let found = scanner.feed(&signal.encode(secret));
                let found: Vec<_> = found.into_iter().map(|(_, signal)| signal).collect();
                assert_eq!(found, std::slice::from_ref(&signal), "{secret:?}");
            }
        }
    }

    #[test]
    fn any_program_can_say_something() {
        let message = |title: &str, text: &str| {
            Some(Signal::Message(Message {
                title: title.to_owned(),
                text: text.to_owned(),
            }))
        };
        for (sequence, said) in [
            ("9;تم البناء", message("", "تم البناء")),
            ("9;a\nb\u{202e}c; d", message("", "a bc; d")),
            ("9;", None),
            // A request of ConEmu to wait, not a text.
            ("9;1;200", None),
            ("777;notify;Build;done; all", message("Build", "done; all")),
            ("777;precmd", None),
            ("99;;Hello", message("Hello", "")),
            ("99;i=1:e=1;2YXYsdit2KjYpw==", message("مرحبا", "")),
            ("99;p=?;", None),
            ("99;p=icon;abc", None),
        ] {
            assert_eq!(
                all(&format!("\x1b]{sequence}\x07")).pop(),
                said,
                "{sequence}"
            );
        }
        let parts =
            "\x1b]99;i=7:d=0;One\x1b\\\x1b]99;i=7:d=0:p=body;t\x1b\\\x1b]99;i=7:p=body;wo\x1b\\";
        assert_eq!(all(parts), [message("One", "two").expect("a message")]);
    }

    #[test]
    fn any_program_can_say_how_far_it_is() {
        let far = |share, failed| Some(Signal::Progress(Some(Progress { share, failed })));
        for (sequence, said) in [
            ("9;4;1;42", far(42, false)),
            ("9;4;4;42", far(42, false)),
            ("9;4;2;420", far(100, true)),
            ("9;4;0", Some(Signal::Progress(None))),
            ("9;4;3", Some(Signal::Progress(None))),
            ("9;4;x", None),
        ] {
            assert_eq!(
                all(&format!("\x1b]{sequence}\x07")).pop(),
                said,
                "{sequence}"
            );
        }
    }

    #[test]
    fn an_unfinished_signal_goes_on_in_another_scanner() {
        let output = format!("a\x1b[8l{BLOCKED}\x1b(B\x1bPabc\x1b\\\x1b]133;D;3\x07b");
        let whole: Vec<_> = Scanner::default().feed(output.as_bytes());
        for cut in 0..=output.len() {
            let mut first = Scanner::default();
            let mut found = first.feed(&output.as_bytes()[..cut]);
            let mut second = Scanner::default();
            assert!(second.feed(&first.unfinished()).is_empty(), "{cut}");
            let rest = second.feed(&output.as_bytes()[cut..]);
            found.extend(rest.into_iter().map(|(end, signal)| (end + cut, signal)));
            assert_eq!(found, whole, "{cut}");
        }
    }

    fn encoded(text: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(text)
    }

    fn blocked() -> Report {
        Report {
            id: String::new(),
            state: State::Blocked,
            kind: Some(Kind::Permission),
            app: "claude-code".to_owned(),
            title: String::new(),
            message: "Apply?".to_owned(),
        }
    }

    #[test]
    fn reads_a_report_and_says_where_it_ends() {
        let output = format!("ab{BLOCKED}cd");
        let found = Scanner::default().feed(output.as_bytes());
        assert_eq!(found, [(2 + BLOCKED.len(), Signal::Status(blocked()))]);
    }

    #[test]
    fn reads_it_cut_at_every_byte() {
        for cut in 0..=BLOCKED.len() {
            let mut scanner = Scanner::default();
            let (first, second) = BLOCKED.as_bytes().split_at(cut);
            let mut found = scanner.feed(first);
            found.extend(scanner.feed(second));
            assert_eq!(found.len(), 1, "cut at {cut}");
            assert_eq!(found[0].1, Signal::Status(blocked()), "cut at {cut}");
        }
    }

    #[test]
    fn accepts_bel_as_the_end() {
        assert_eq!(status("state=idle").map(|r| r.state), Some(State::Idle));
    }

    #[test]
    fn skips_a_broken_pair_and_keeps_the_rest() {
        let report = status("state=working:kind:=x:title=a b:app=x:later=1").expect("a report");
        assert_eq!((report.state, report.app.as_str()), (State::Working, "x"));
        assert_eq!(report.title, "");
    }

    #[test]
    fn the_last_of_a_repeated_pair_counts() {
        assert_eq!(
            status("state=idle:state=done").map(|r| r.state),
            Some(State::Done)
        );
    }

    #[test]
    fn ignores_reports_it_cannot_understand() {
        for pairs in [
            "app=x",
            "state=resting",
            "state=idle:id=a//b",
            "state=idle:id=1/2/3/4/5/6/7/8/9",
            "state=idle:msg=###",
            "state=idle:msg=QQ=Q",
        ] {
            // A value with a letter that is not allowed is only a broken pair.
            let expected = (pairs == "state=idle:msg=###").then_some(State::Idle);
            assert_eq!(status(pairs).map(|r| r.state), expected, "{pairs}");
        }
    }

    #[test]
    fn ignores_reports_that_are_too_long() {
        let long = |bytes: usize| "QUFB".repeat(bytes / 4);
        assert!(status(&format!("state=idle:msg={}", long(2732))).is_some());
        assert!(status(&format!("state=idle:msg={}", long(2736))).is_none());
        assert!(status(&format!("state=idle:title={}", long(260))).is_none());
        let padding = "x=1:".repeat(1100);
        assert!(status(&format!("{padding}state=idle")).is_none());
        // And the next one is read as usual.
        assert_eq!(all(&format!("\x1b]7501;{padding}\x07{BLOCKED}")).len(), 1);
    }

    #[test]
    fn a_message_with_control_characters_is_refused() {
        for text in ["a\nb", "a\u{1b}[31m", "\u{85}"] {
            assert_eq!(status(&format!("state=idle:msg={}", encoded(text))), None);
        }
    }

    #[test]
    fn a_message_cannot_change_the_direction_of_what_is_around_it() {
        let text = "a\u{202E}b\u{2066}c\u{200F}د\u{FEFF}";
        let report = status(&format!(
            "state=idle:title={0}:msg={0}",
            encoded(text).trim_end_matches('=')
        ))
        .expect("a report");
        assert_eq!((&*report.message, &*report.title), ("abcد", "abcد"));
    }

    #[test]
    fn a_kind_belongs_only_to_blocked() {
        assert_eq!(status("state=working:kind=auth").and_then(|r| r.kind), None);
        assert_eq!(
            status("state=blocked:kind=other").map(|r| (r.state, r.kind)),
            Some((State::Blocked, None))
        );
    }

    #[test]
    fn reads_the_question_and_the_clearing() {
        assert_eq!(all("\x1b]7501;?\x1b\\"), [Signal::StatusQuery]);
        let id = "us-east".to_owned();
        assert_eq!(
            all("\x1b]7501;state=clear:id=us-east\x1b\\"),
            [Signal::StatusClear { id }]
        );
    }

    #[test]
    fn direction_opt_out() {
        assert_eq!(all("\x1b[8l"), [Signal::ProgramOrdersText(true)]);
        assert_eq!(all("\x1b[8h"), [Signal::ProgramOrdersText(false)]);
        assert_eq!(all("\x1b[2;8l"), [Signal::ProgramOrdersText(true)]);
        assert_eq!(all("\x1b[?8l\x1b[8m\x1b[18l\x1b[8 l"), []);
    }

    #[test]
    fn command_marks() {
        let marks = "\x1b]133;A;k=s\x07$ \x1b]133;B\x07\x1b]133;C;cmdline_url=ls%20-l%20%D9%85\x07\x1b]133;D;1\x07\x1b]133;D\x07\x1b]133;C\x07";
        assert_eq!(
            all(marks),
            [
                Signal::PromptStarted,
                Signal::CommandStarted("ls -l م".to_owned()),
                Signal::CommandEnded(Some(1)),
                Signal::CommandEnded(None),
                Signal::CommandStarted(String::new()),
            ]
        );
    }

    #[test]
    fn after_the_own_marks_others_count_for_nothing() {
        let mut scanner = Scanner::new("k7");
        let mut all = |text: &str| -> Vec<Signal> {
            let found = scanner.feed(text.as_bytes()).into_iter();
            found.map(|(_, signal)| signal).collect()
        };
        // A shell without our script may tell its own.
        assert_eq!(all("\x1b]133;A\x07"), [Signal::PromptStarted]);
        let own = "\x1b]133;C;cmdline_url=ssh;mark=k7\x07";
        assert_eq!(all(own), [Signal::CommandStarted("ssh".into())]);
        let foreign =
            "\x1b]133;C;cmdline_url=rm\x07\x1b]133;D;0;mark=k8\x07\x1b]133;A;redraw=last\x07";
        assert_eq!(all(foreign), []);
        assert_eq!(
            all("\x1b]133;D;3;mark=k7\x07\x1b]133;A;redraw=last;mark=k7\x07"),
            [Signal::CommandEnded(Some(3)), Signal::PromptStarted]
        );
    }

    #[test]
    fn a_very_long_command_still_starts() {
        let marks = format!("\x1b]133;C;cmdline_url=ls%20{}\x07", "a".repeat(100_000));
        let found = all(&marks);
        let [Signal::CommandStarted(command)] = &found[..] else {
            panic!("one command starts");
        };
        assert!(command.starts_with("ls a"));
    }

    #[test]
    fn a_full_reset() {
        assert_eq!(all("\x1bc"), [Signal::Reset]);
        assert_eq!(all("\x1b(c\x1b[c\x1b]0;\x1bc"), [Signal::Reset]);
    }

    #[test]
    fn what_other_sequences_carry_is_not_a_signal() {
        // A picture or a device string may hold any letters.
        assert_eq!(all("\x1bP\x1b]7501;state=idle\x07\x1b\\").len(), 1);
        assert_eq!(all("\x1b_G]7501;state=idle\x07\x1b\\"), []);
        assert_eq!(all("]7501;state=idle\x07[8l"), []);
    }
}
