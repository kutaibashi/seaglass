//! What any program can tell the person: a short message, and how far it is.
//!
//! - `OSC 9 ; text`, as iTerm2 has it.
//! - `OSC 9 ; 4 ; state ; percent`: progress, as ConEmu has it.
//! - `OSC 777 ; notify ; title ; text`, as urxvt has it.
//! - `OSC 99 ; keys ; text`, as kitty has it.

use base64::Engine as _;

/// The most letters of a title or a text.
const MOST: usize = 300;

/// A short message from a program, plain text on one line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    /// May be empty.
    pub title: String,
    /// May be empty if there is a title.
    pub text: String,
}

/// How far a program is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// In percent.
    pub share: u8,
    /// Something went wrong.
    pub failed: bool,
}

/// One that comes in parts.
#[derive(Debug, Default)]
pub(crate) struct Parts {
    id: String,
    message: Message,
}

/// What the rest of `OSC 9 ;` says.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Nine {
    Message(Message),
    Progress(Option<Progress>),
}

pub(crate) fn nine(rest: &[u8]) -> Option<Nine> {
    let mut parts = rest.split(|byte| *byte == b';');
    let first = parts.next()?;
    if first == b"4" {
        let mut number = || std::str::from_utf8(parts.next()?).ok()?.parse::<u32>().ok();
        let state = number()?;
        let share = number().unwrap_or_default().min(100);
        let share = u8::try_from(share).unwrap_or(100);
        return Some(Nine::Progress(match state {
            1 | 4 => Some(Progress {
                share,
                failed: false,
            }),
            2 => Some(Progress {
                share,
                failed: true,
            }),
            // Busy without saying how far is what every command is.
            _ => None,
        }));
    }
    // ConEmu has more of these, all with a number first.
    if !first.is_empty() && first.iter().all(u8::is_ascii_digit) {
        return None;
    }
    whole(Message {
        title: String::new(),
        text: clean(rest),
    })
    .map(Nine::Message)
}

/// What the rest of `OSC 777 ;` says.
pub(crate) fn seven(rest: &[u8]) -> Option<Message> {
    let rest = rest.strip_prefix(b"notify;")?;
    let mut parts = rest.splitn(2, |byte| *byte == b';');
    whole(Message {
        title: clean(parts.next()?),
        text: clean(parts.next().unwrap_or_default()),
    })
}

/// What the rest of `OSC 99 ;` says, once its last part is there.
pub(crate) fn ninety_nine(rest: &[u8], parts: &mut Parts) -> Option<Message> {
    let at = rest.iter().position(|byte| *byte == b';')?;
    let (keys, text) = (std::str::from_utf8(&rest[..at]).ok()?, &rest[at + 1..]);
    let key = |name: &str| {
        let mut keys = keys.split(':').filter_map(|pair| pair.split_once('='));
        keys.find_map(|(key, value)| (key == name).then_some(value))
    };
    let id = key("i").unwrap_or_default();
    if parts.id != id || id.is_empty() {
        *parts = Parts {
            id: id.chars().take(64).collect(),
            message: Message::default(),
        };
    }
    let decoded = match key("e") {
        Some("1") => Some(
            base64::engine::general_purpose::STANDARD
                .decode(text)
                .ok()?,
        ),
        _ => None,
    };
    let text = clean(decoded.as_deref().unwrap_or(text));
    let into = match key("p").unwrap_or("title") {
        "title" => &mut parts.message.title,
        "body" => &mut parts.message.text,
        // Pictures, buttons, and what is asked of the terminal.
        _ => return None,
    };
    if into.chars().count() + text.chars().count() <= MOST + 1 {
        into.push_str(&text);
    }
    if key("d") == Some("0") {
        return None;
    }
    whole(std::mem::take(parts).message)
}

fn whole(message: Message) -> Option<Message> {
    (!message.title.is_empty() || !message.text.is_empty()).then_some(message)
}

/// One line without signs that could disguise it.
fn clean(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let line = text
        .chars()
        .map(|sign| if sign.is_control() { ' ' } else { sign });
    line.filter(|sign| !crate::signals::turns(*sign))
        .take(MOST)
        .collect()
}

impl Message {
    /// The sequences that say the same.
    pub(crate) fn encode(&self) -> Vec<u8> {
        let encoded = |text: &str| base64::engine::general_purpose::STANDARD.encode(text);
        let (title, text) = (encoded(&self.title), encoded(&self.text));
        format!("\x1b]99;i=1:e=1:d=0;{title}\x1b\\\x1b]99;i=1:e=1:p=body;{text}\x1b\\").into_bytes()
    }
}
