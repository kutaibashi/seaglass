//! Turns pressed keys into the bytes programs expect.

use ghostty_vt::key::{Action, Encoder, Event, Key, Mods};
use ghostty_vt::{Error, Terminal};

/// A key going down or up, as the window saw it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a key that is held or not"
)]
pub struct KeyPress {
    /// The key's place on the keyboard, as Linux numbers it (`KEY_C` is 46).
    pub position: u32,
    /// Shift is held.
    pub shift: bool,
    /// Ctrl is held.
    pub ctrl: bool,
    /// Alt is held.
    pub alt: bool,
    /// The key with the logo is held.
    pub meta: bool,
    /// The key was held down long enough to repeat.
    pub repeat: bool,
    /// The key goes up.
    pub release: bool,
    /// What the active layout writes with it. May be several letters.
    pub text: String,
}

impl KeyPress {
    /// Whether the key only changes others: Ctrl, Shift, Alt, a logo key or a lock.
    #[must_use]
    pub fn is_modifier(&self) -> bool {
        matches!(
            self.position,
            29 | 42 | 54 | 56 | 58 | 69 | 70 | 97 | 100 | 125 | 126
        )
    }
}

/// The bytes for a key, in the way the program has asked for.
///
/// # Errors
///
/// When the engine has no memory left.
pub fn encode(press: &KeyPress, terminal: &Terminal) -> Result<Vec<u8>, Error> {
    let known = known(press.position);
    let mut mods = Mods::empty();
    for (held, modifier) in [
        (press.shift, Mods::SHIFT),
        (press.ctrl, Mods::CTRL),
        (press.alt, Mods::ALT),
        (press.meta, Mods::SUPER),
    ] {
        mods.set(modifier, held);
    }
    let writes = !press.text.is_empty() && !press.text.contains(char::is_control);
    let mut event = Event::new()?;
    event.set_action(match (press.release, press.repeat) {
        (true, _) => Action::Release,
        (false, true) => Action::Repeat,
        (false, false) => Action::Press,
    });
    match known {
        Known::Letter(key, plain, shifted) => {
            event.set_key(key).set_unshifted_codepoint(plain);
            // Shortcuts belong to the place of a key, not to its Arabic letter.
            if press.ctrl || press.alt {
                let letter = if press.shift { shifted } else { plain };
                event.set_utf8(Some(letter));
            }
        }
        Known::Number(key, digit, _) if writes => {
            event.set_key(key).set_unshifted_codepoint(digit);
            mods.insert(Mods::NUM_LOCK);
        }
        Known::Number(_, _, key) | Known::Other(key) => {
            event.set_key(key);
        }
    }
    if writes && !press.ctrl && !press.alt && !press.meta {
        event.set_utf8(Some(press.text.as_str()));
        // Shift has done its work: it is in the letter.
        event.set_consumed_mods(mods & Mods::SHIFT);
    }
    event.set_mods(mods);
    let mut bytes = Vec::with_capacity(16);
    Encoder::new()?
        .set_options_from_terminal(terminal)
        .encode_to_vec(&event, &mut bytes)?;
    Ok(bytes)
}

/// A key of a US keyboard.
enum Known {
    /// Writes one letter alone, and another with Shift.
    Letter(Key, char, char),
    /// On the number block: a digit or sign, and what it is without the lock.
    Number(Key, char, Key),
    /// Writes nothing.
    Other(Key),
}

#[expect(clippy::too_many_lines, reason = "one line for each key")]
fn known(position: u32) -> Known {
    use Known::{Letter, Number, Other};
    match position {
        1 => Other(Key::Escape),
        2 => Letter(Key::Digit1, '1', '!'),
        3 => Letter(Key::Digit2, '2', '@'),
        4 => Letter(Key::Digit3, '3', '#'),
        5 => Letter(Key::Digit4, '4', '$'),
        6 => Letter(Key::Digit5, '5', '%'),
        7 => Letter(Key::Digit6, '6', '^'),
        8 => Letter(Key::Digit7, '7', '&'),
        9 => Letter(Key::Digit8, '8', '*'),
        10 => Letter(Key::Digit9, '9', '('),
        11 => Letter(Key::Digit0, '0', ')'),
        12 => Letter(Key::Minus, '-', '_'),
        13 => Letter(Key::Equal, '=', '+'),
        14 => Other(Key::Backspace),
        15 => Other(Key::Tab),
        16 => Letter(Key::Q, 'q', 'Q'),
        17 => Letter(Key::W, 'w', 'W'),
        18 => Letter(Key::E, 'e', 'E'),
        19 => Letter(Key::R, 'r', 'R'),
        20 => Letter(Key::T, 't', 'T'),
        21 => Letter(Key::Y, 'y', 'Y'),
        22 => Letter(Key::U, 'u', 'U'),
        23 => Letter(Key::I, 'i', 'I'),
        24 => Letter(Key::O, 'o', 'O'),
        25 => Letter(Key::P, 'p', 'P'),
        26 => Letter(Key::BracketLeft, '[', '{'),
        27 => Letter(Key::BracketRight, ']', '}'),
        28 => Other(Key::Enter),
        29 => Other(Key::ControlLeft),
        30 => Letter(Key::A, 'a', 'A'),
        31 => Letter(Key::S, 's', 'S'),
        32 => Letter(Key::D, 'd', 'D'),
        33 => Letter(Key::F, 'f', 'F'),
        34 => Letter(Key::G, 'g', 'G'),
        35 => Letter(Key::H, 'h', 'H'),
        36 => Letter(Key::J, 'j', 'J'),
        37 => Letter(Key::K, 'k', 'K'),
        38 => Letter(Key::L, 'l', 'L'),
        39 => Letter(Key::Semicolon, ';', ':'),
        40 => Letter(Key::Quote, '\'', '"'),
        41 => Letter(Key::Backquote, '`', '~'),
        42 => Other(Key::ShiftLeft),
        43 => Letter(Key::Backslash, '\\', '|'),
        44 => Letter(Key::Z, 'z', 'Z'),
        45 => Letter(Key::X, 'x', 'X'),
        46 => Letter(Key::C, 'c', 'C'),
        47 => Letter(Key::V, 'v', 'V'),
        48 => Letter(Key::B, 'b', 'B'),
        49 => Letter(Key::N, 'n', 'N'),
        50 => Letter(Key::M, 'm', 'M'),
        51 => Letter(Key::Comma, ',', '<'),
        52 => Letter(Key::Period, '.', '>'),
        53 => Letter(Key::Slash, '/', '?'),
        54 => Other(Key::ShiftRight),
        55 => Number(Key::NumpadMultiply, '*', Key::NumpadMultiply),
        56 => Other(Key::AltLeft),
        57 => Letter(Key::Space, ' ', ' '),
        58 => Other(Key::CapsLock),
        59 => Other(Key::F1),
        60 => Other(Key::F2),
        61 => Other(Key::F3),
        62 => Other(Key::F4),
        63 => Other(Key::F5),
        64 => Other(Key::F6),
        65 => Other(Key::F7),
        66 => Other(Key::F8),
        67 => Other(Key::F9),
        68 => Other(Key::F10),
        69 => Other(Key::NumLock),
        70 => Other(Key::ScrollLock),
        71 => Number(Key::Numpad7, '7', Key::Home),
        72 => Number(Key::Numpad8, '8', Key::ArrowUp),
        73 => Number(Key::Numpad9, '9', Key::PageUp),
        74 => Number(Key::NumpadSubtract, '-', Key::NumpadSubtract),
        75 => Number(Key::Numpad4, '4', Key::ArrowLeft),
        76 => Number(Key::Numpad5, '5', Key::NumpadBegin),
        77 => Number(Key::Numpad6, '6', Key::ArrowRight),
        78 => Number(Key::NumpadAdd, '+', Key::NumpadAdd),
        79 => Number(Key::Numpad1, '1', Key::End),
        80 => Number(Key::Numpad2, '2', Key::ArrowDown),
        81 => Number(Key::Numpad3, '3', Key::PageDown),
        82 => Number(Key::Numpad0, '0', Key::Insert),
        83 => Number(Key::NumpadDecimal, '.', Key::Delete),
        86 => Letter(Key::IntlBackslash, '<', '>'),
        87 => Other(Key::F11),
        88 => Other(Key::F12),
        // Programs know one Enter.
        96 => Other(Key::Enter),
        97 => Other(Key::ControlRight),
        98 => Number(Key::NumpadDivide, '/', Key::NumpadDivide),
        99 => Other(Key::PrintScreen),
        100 => Other(Key::AltRight),
        102 => Other(Key::Home),
        103 => Other(Key::ArrowUp),
        104 => Other(Key::PageUp),
        105 => Other(Key::ArrowLeft),
        106 => Other(Key::ArrowRight),
        107 => Other(Key::End),
        108 => Other(Key::ArrowDown),
        109 => Other(Key::PageDown),
        110 => Other(Key::Insert),
        111 => Other(Key::Delete),
        119 => Other(Key::Pause),
        125 => Other(Key::MetaLeft),
        126 => Other(Key::MetaRight),
        127 => Other(Key::ContextMenu),
        183 => Other(Key::F13),
        184 => Other(Key::F14),
        185 => Other(Key::F15),
        186 => Other(Key::F16),
        187 => Other(Key::F17),
        188 => Other(Key::F18),
        189 => Other(Key::F19),
        190 => Other(Key::F20),
        191 => Other(Key::F21),
        192 => Other(Key::F22),
        193 => Other(Key::F23),
        194 => Other(Key::F24),
        _ => Other(Key::Unidentified),
    }
}

#[cfg(test)]
mod tests {
    use ghostty_vt::TerminalOptions;

    use super::*;

    const UP: u32 = 103;
    const ENTER: u32 = 28;

    /// What a key sends after the program has printed `setup`.
    fn sent(setup: &str, press: &KeyPress) -> String {
        let mut terminal = Terminal::new(TerminalOptions {
            cols: 10,
            rows: 2,
            ..Default::default()
        })
        .expect("an engine");
        terminal.vt_write(setup.as_bytes());
        let bytes = encode(press, &terminal).expect("a key");
        String::from_utf8(bytes).expect("text")
    }

    fn key(position: u32, text: &str) -> KeyPress {
        KeyPress {
            position,
            text: text.to_owned(),
            ..KeyPress::default()
        }
    }

    fn ctrl(position: u32, text: &str) -> KeyPress {
        KeyPress {
            ctrl: true,
            ..key(position, text)
        }
    }

    #[test]
    fn control_keys_work_in_the_arabic_layout() {
        assert_eq!(sent("", &ctrl(46, "ؤ")), "\x03");
        assert_eq!(sent("", &ctrl(32, "ي")), "\x04");
        assert_eq!(sent("", &ctrl(19, "ق")), "\x12");
        // The same, for a program that wants every key told apart.
        assert_eq!(sent("\x1b[>1u", &ctrl(46, "ؤ")), "\x1b[99;5u");
        // Back one word, and undo in Bash.
        let word = KeyPress {
            alt: true,
            ..key(48, "لا")
        };
        assert_eq!(sent("", &word), "\x1bb");
        let undo = KeyPress {
            shift: true,
            ..ctrl(12, "_")
        };
        assert_eq!(sent("", &undo), "\x1f");
        assert_eq!(sent("", &ctrl(57, " ")), "\0");
    }

    #[test]
    fn typing_sends_what_the_layout_writes() {
        assert_eq!(sent("", &key(48, "لا")), "لا");
        assert_eq!(sent("", &key(35, "ا")), "ا");
        assert_eq!(sent("\x1b[>1u", &key(35, "ا")), "ا");
        let capital = KeyPress {
            shift: true,
            ..key(35, "أ")
        };
        assert_eq!(sent("", &capital), "أ");
        assert_eq!(sent("\x1b[>1u", &capital), "أ");
        // A key we do not know still writes.
        assert_eq!(sent("", &key(0, "é")), "é");
    }

    #[test]
    fn keys_without_text_follow_the_program() {
        assert_eq!(sent("", &key(UP, "")), "\x1b[A");
        assert_eq!(sent("\x1b[?1h", &key(UP, "")), "\x1bOA");
        assert_eq!(sent("", &key(14, "\x08")), "\x7f");
        assert_eq!(sent("", &key(1, "\x1b")), "\x1b");
        assert_eq!(sent("", &key(63, "")), "\x1b[15~");
        // The number block, with and without its lock.
        assert_eq!(sent("", &key(72, "8")), "8");
        assert_eq!(sent("", &key(72, "")), "\x1b[A");
        assert_eq!(sent("", &key(96, "\r")), "\r");
    }

    #[test]
    fn shift_enter_differs_where_the_program_asks() {
        let shifted = KeyPress {
            shift: true,
            ..key(ENTER, "\r")
        };
        assert_eq!(sent("", &key(ENTER, "\r")), "\r");
        assert_eq!(sent("\x1b[>1u", &key(ENTER, "\r")), "\r");
        assert_eq!(sent("\x1b[>1u", &shifted), "\x1b[13;2u");
    }

    #[test]
    fn keys_going_up_are_told_only_on_request() {
        let up = KeyPress {
            release: true,
            ..key(30, "a")
        };
        assert_eq!(sent("", &up), "");
        assert_eq!(sent("\x1b[>11u", &up), "\x1b[97;1:3u");
    }
}
