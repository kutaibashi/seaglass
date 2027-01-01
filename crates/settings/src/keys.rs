//! Which keys do what. A key is known by its place, so it is the same one
//! whatever language the keyboard writes at the moment.

use crate::Extra;

/// Something the window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// Opens a session.
    NewSession,
    /// Opens a session beside this one.
    Split,
    /// Closes the session.
    Close,
    /// Goes to the session that waits longest, or to one that is done.
    NextWaiting,
    /// Shows or hides the sidebar.
    Sidebar,
    /// Looks for a session or project to go to.
    Switch,
    /// Shows the next session.
    Next,
    /// Shows the one before.
    Previous,
    /// Copies what is selected.
    Copy,
    /// Pastes.
    Paste,
    /// Shows a paragraph from its other side.
    Flip,
    /// Makes the letters bigger.
    Bigger,
    /// Makes them smaller.
    Smaller,
    /// Gives them the size of the settings.
    NormalSize,
    /// Looks for anything there is.
    Palette,
    /// Looks for a text in the session.
    Find,
    /// Opens the box for long messages to Claude.
    Write,
    /// Opens the page with what Claude replied.
    Read,
    /// Opens the settings.
    Settings,
    /// Goes to the session on the left.
    GoLeft,
    /// Goes to the session on the right.
    GoRight,
    /// Goes to the session above.
    GoUp,
    /// Goes to the session below.
    GoDown,
    /// Gives the session the whole place, or brings the others back.
    Whole,
    /// Brings back the session that was closed last.
    Reopen,
    /// Goes up to the command before.
    CommandBefore,
    /// Goes down to the next command.
    CommandAfter,
    /// Copies what the last command printed, or what Claude replied.
    CopyOutput,
    /// Shows what changed in the files.
    Changes,
    /// Lists the AIs that were called in the conversation.
    Calls,
    /// Shows the commands with their output folded away.
    Fold,
    /// Puts letters on the paths and links in sight.
    Hints,
    /// Lists what the person said in the conversation.
    Messages,
    /// Writes down what is said, while the keys are held or until they are
    /// pressed again.
    Speak,
    /// Goes to the session at this place in the sidebar, from 1 to 9. All nine
    /// have one entry in the settings, which names the keys of the first.
    GoTo(u8),
}

/// Every act, its name in the settings file and its usual keys.
const ACTS: [(Act, &str, &str); 35] = [
    (Act::NewSession, "new_session", "Ctrl+Shift+T"),
    (Act::Split, "split", "Ctrl+Shift+D"),
    (Act::Close, "close", "Ctrl+Shift+W"),
    (Act::NextWaiting, "next_waiting", "Ctrl+Shift+J"),
    (Act::Sidebar, "sidebar", "Ctrl+Shift+B"),
    (Act::Switch, "switch", "Ctrl+Shift+K"),
    (Act::Next, "next", "Ctrl+Tab"),
    (Act::Previous, "previous", "Ctrl+Shift+Tab"),
    (Act::Copy, "copy", "Ctrl+Shift+C"),
    (Act::Paste, "paste", "Ctrl+Shift+V"),
    (Act::Flip, "flip", "Ctrl+Shift+X"),
    (Act::Bigger, "bigger", "Ctrl+Plus"),
    (Act::Smaller, "smaller", "Ctrl+Minus"),
    (Act::NormalSize, "normal_size", "Ctrl+0"),
    (Act::Palette, "palette", "Ctrl+Shift+P"),
    (Act::Find, "find", "Ctrl+Shift+F"),
    (Act::Write, "write", "Ctrl+Shift+E"),
    (Act::Read, "read", "Ctrl+Shift+L"),
    (Act::Settings, "settings", "Ctrl+Shift+Comma"),
    (Act::GoLeft, "go_left", "Ctrl+Alt+Left"),
    (Act::GoRight, "go_right", "Ctrl+Alt+Right"),
    (Act::GoUp, "go_up", "Ctrl+Alt+Up"),
    (Act::GoDown, "go_down", "Ctrl+Alt+Down"),
    (Act::Whole, "whole", "Ctrl+Shift+Enter"),
    (Act::Reopen, "reopen", "Ctrl+Shift+Z"),
    (Act::CommandBefore, "command_before", "Ctrl+Shift+Up"),
    (Act::CommandAfter, "command_after", "Ctrl+Shift+Down"),
    (Act::CopyOutput, "copy_output", "Ctrl+Shift+O"),
    (Act::Changes, "changes", "Ctrl+Shift+G"),
    (Act::Calls, "calls", "Ctrl+Shift+A"),
    (Act::Fold, "fold", "Ctrl+Shift+Y"),
    (Act::Hints, "show_hints", "Ctrl+Shift+H"),
    (Act::Messages, "messages", "Ctrl+Shift+M"),
    (Act::Speak, "speak", "Ctrl+Shift+Space"),
    (Act::GoTo(1), "go_to", "Ctrl+Shift+1"),
];

impl Act {
    /// All there are.
    pub fn all() -> impl Iterator<Item = Self> {
        ACTS.iter().map(|(act, ..)| *act)
    }

    fn row(self) -> Option<&'static (Self, &'static str, &'static str)> {
        ACTS.iter().find(|(act, ..)| *act == self)
    }

    /// What it is called in the settings file.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.row().map_or("", |(_, name, _)| name)
    }

    /// The advanced feature it belongs to. While that is off, its keys go to the
    /// program.
    #[must_use]
    pub fn extra(self) -> Option<Extra> {
        match self {
            Self::Fold => Some(Extra::FoldOutput),
            Self::Hints => Some(Extra::Hints),
            Self::Speak => Some(Extra::Voice),
            _ => None,
        }
    }

    /// Whether it can have these keys, as people write them.
    #[must_use]
    pub fn takes(self, keys: &str) -> bool {
        let counts = matches!(self, Self::GoTo(_));
        Press::read(keys).is_some_and(|press| !counts || press.digit().is_some())
    }

    /// Its keys when the person chose no others.
    #[must_use]
    pub fn usual_keys(self) -> &'static str {
        self.row().map_or("", |(.., usual)| usual)
    }
}

/// The letter on a key of an English keyboard, whatever it writes now.
#[must_use]
pub fn letter_at(place: u32) -> Option<char> {
    let (name, ..) = PLACES.iter().find(|(_, usual, _)| *usual == place)?;
    let letter = name.chars().next().filter(char::is_ascii_uppercase)?;
    (name.len() == 1).then_some(letter)
}

/// Names of keys, and their places as Linux counts them. The second place is
/// the one on the number pad.
const PLACES: &[(&str, u32, u32)] = &[
    ("A", 30, 0),
    ("B", 48, 0),
    ("C", 46, 0),
    ("D", 32, 0),
    ("E", 18, 0),
    ("F", 33, 0),
    ("G", 34, 0),
    ("H", 35, 0),
    ("I", 23, 0),
    ("J", 36, 0),
    ("K", 37, 0),
    ("L", 38, 0),
    ("M", 50, 0),
    ("N", 49, 0),
    ("O", 24, 0),
    ("P", 25, 0),
    ("Q", 16, 0),
    ("R", 19, 0),
    ("S", 31, 0),
    ("T", 20, 0),
    ("U", 22, 0),
    ("V", 47, 0),
    ("W", 17, 0),
    ("X", 45, 0),
    ("Y", 21, 0),
    ("Z", 44, 0),
    ("0", 11, 82),
    ("1", 2, 79),
    ("2", 3, 80),
    ("3", 4, 81),
    ("4", 5, 75),
    ("5", 6, 76),
    ("6", 7, 77),
    ("7", 8, 71),
    ("8", 9, 72),
    ("9", 10, 73),
    ("Plus", 13, 78),
    ("Minus", 12, 74),
    ("F1", 59, 0),
    ("F2", 60, 0),
    ("F3", 61, 0),
    ("F4", 62, 0),
    ("F5", 63, 0),
    ("F6", 64, 0),
    ("F7", 65, 0),
    ("F8", 66, 0),
    ("F9", 67, 0),
    ("F10", 68, 0),
    ("F11", 87, 0),
    ("F12", 88, 0),
    ("Tab", 15, 0),
    ("Space", 57, 0),
    ("Enter", 28, 96),
    ("Home", 102, 0),
    ("End", 107, 0),
    ("PageUp", 104, 0),
    ("PageDown", 109, 0),
    ("Insert", 110, 0),
    ("Delete", 111, 0),
    ("Left", 105, 0),
    ("Right", 106, 0),
    ("Up", 103, 0),
    ("Down", 108, 0),
    ("Comma", 51, 0),
    ("Period", 52, 0),
    ("Slash", 53, 98),
    ("Backslash", 43, 0),
    ("Semicolon", 39, 0),
    ("Quote", 40, 0),
    ("BracketLeft", 26, 0),
    ("BracketRight", 27, 0),
    ("Backquote", 41, 0),
];

/// The keys held down with another one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Held {
    /// Either Shift key.
    pub shift: bool,
    /// Either Ctrl key.
    pub ctrl: bool,
    /// The left Alt key.
    pub alt: bool,
    /// The key with the logo.
    pub meta: bool,
}

/// One key with those held down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Press {
    /// Its place in [`PLACES`].
    key: usize,
    held: Held,
}

impl Press {
    fn read(text: &str) -> Option<Self> {
        let mut held = Held::default();
        let mut words = text.split('+').map(str::trim).rev();
        let name = words.next()?;
        for word in words {
            let key = match word.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => &mut held.ctrl,
                "shift" => &mut held.shift,
                "alt" => &mut held.alt,
                "meta" | "super" => &mut held.meta,
                _ => return None,
            };
            *key = true;
        }
        let key = PLACES
            .iter()
            .position(|(known, ..)| known.eq_ignore_ascii_case(name))?;
        // Anything else is needed for writing.
        let is_function = PLACES[key].0.len() > 1 && PLACES[key].0.starts_with('F');
        (held.ctrl || held.alt || held.meta || is_function).then_some(Self { key, held }.plain())
    }

    /// Plus needs Shift on most keyboards, so Shift says nothing there.
    fn plain(mut self) -> Self {
        if PLACES[self.key].0 == "Plus" {
            self.held.shift = false;
        }
        self
    }
}

impl Press {
    /// Which of the number keys from 1 to 9 it is.
    fn digit(self) -> Option<u8> {
        let digit = PLACES[self.key].0.parse().ok()?;
        (1..=9).contains(&digit).then_some(digit)
    }

    /// The first of the number keys with the same keys held.
    fn first_digit(self) -> Option<Self> {
        self.digit()?;
        let key = PLACES.iter().position(|(name, ..)| *name == "1")?;
        Some(Self { key, ..self })
    }
}

/// Which keys do what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// In the order of [`ACTS`].
    presses: [Option<Press>; ACTS.len()],
}

impl Default for Keys {
    fn default() -> Self {
        Self::choose(&[]).0
    }
}

impl Keys {
    /// Takes what the person chose for some acts, with the lines it stood in,
    /// and the usual keys for the rest. Empty text takes the keys away. Also
    /// returns the lines that can't be used.
    pub(crate) fn choose(chosen: &[(u32, &str, &str)]) -> (Self, Vec<u32>) {
        let mut presses = [None; ACTS.len()];
        let mut lines = [None; ACTS.len()];
        let mut wrong = Vec::new();
        for (line, name, text) in chosen {
            let act = ACTS.iter().position(|(_, known, _)| known == name);
            let mut press = Press::read(text);
            if act.is_some_and(|act| ACTS[act].0 == Act::GoTo(1)) {
                press = press.and_then(Press::first_digit);
            }
            let taken = press.is_some() && presses.contains(&press);
            match act {
                Some(act) if (press.is_some() || text.trim().is_empty()) && !taken => {
                    presses[act] = press;
                    lines[act] = Some(*line);
                }
                _ => wrong.push(*line),
            }
        }
        for (act, (_, _, usual)) in ACTS.iter().enumerate() {
            if lines[act].is_some() {
                continue;
            }
            let usual = Press::read(usual);
            match presses.iter().position(|press| *press == usual) {
                // The person's choice wins, and they should know what it took.
                Some(taker) => wrong.extend(lines[taker]),
                None => presses[act] = usual,
            }
        }
        wrong.sort_unstable();
        (Self { presses }, wrong)
    }

    /// What a key does with those held down, if anything.
    #[must_use]
    pub fn act(&self, place: u32, held: Held) -> Option<Act> {
        let is_there = |(_, usual, pad): &(&str, u32, u32)| *usual == place || *pad == place;
        let key = PLACES.iter().position(is_there).filter(|_| place != 0)?;
        let press = Press { key, held }.plain();
        let act = |press| self.presses.iter().position(|known| *known == Some(press));
        if let Some(act) = act(press) {
            return Some(ACTS[act].0);
        }
        let goes = ACTS[act(press.first_digit()?)?].0 == Act::GoTo(1);
        press.digit().filter(|_| goes).map(Act::GoTo)
    }

    /// A key and those held down as people write them. `None` when they are
    /// needed for writing, or the key has no name here.
    #[must_use]
    pub fn written(place: u32, held: Held) -> Option<String> {
        let is_there = |(_, usual, pad): &(&str, u32, u32)| *usual == place || *pad == place;
        let key = PLACES.iter().position(is_there).filter(|_| place != 0)?;
        let text = Press { key, held }.plain().text();
        Press::read(&text).is_some().then_some(text)
    }

    /// The keys of an act as people write them, or empty text.
    #[must_use]
    pub fn name(&self, act: Act) -> String {
        let place = ACTS.iter().position(|(known, ..)| *known == act);
        let press = place.and_then(|place| self.presses[place]);
        press.map_or_else(String::new, Press::text)
    }
}

impl Press {
    fn text(self) -> String {
        let Self { key, held } = self;
        let words = [
            (held.meta, "Meta"),
            (held.ctrl, "Ctrl"),
            (held.alt, "Alt"),
            (held.shift, "Shift"),
            (true, PLACES[key].0),
        ];
        let words = words.into_iter().filter(|(is_held, _)| *is_held);
        words.map(|(_, word)| word).collect::<Vec<_>>().join("+")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: Held = Held {
        shift: false,
        ctrl: true,
        alt: false,
        meta: false,
    };
    const ARROW: Held = Held { alt: true, ..CTRL };
    const BOTH: Held = Held {
        shift: true,
        ..CTRL
    };

    #[test]
    fn the_example_names_every_act() {
        let example = crate::Settings::example();
        let keys = &example[example.find("[keys]").expect("there")..];
        for (_, name, usual) in ACTS {
            let line = format!("\n{name} = \"{usual}\"\n");
            assert!(keys.contains(&line), "{name}");
        }
    }

    #[test]
    fn the_usual_keys_are_those_of_the_design() {
        let keys = Keys::default();
        for (place, held, act) in [
            (20, BOTH, Act::NewSession),
            (32, BOTH, Act::Split),
            (17, BOTH, Act::Close),
            (36, BOTH, Act::NextWaiting),
            (48, BOTH, Act::Sidebar),
            (37, BOTH, Act::Switch),
            (15, CTRL, Act::Next),
            (15, BOTH, Act::Previous),
            (46, BOTH, Act::Copy),
            (47, BOTH, Act::Paste),
            (45, BOTH, Act::Flip),
            (13, CTRL, Act::Bigger),
            (13, BOTH, Act::Bigger),
            (78, CTRL, Act::Bigger),
            (12, CTRL, Act::Smaller),
            (74, CTRL, Act::Smaller),
            (11, CTRL, Act::NormalSize),
            (82, CTRL, Act::NormalSize),
            (25, BOTH, Act::Palette),
            (33, BOTH, Act::Find),
            (18, BOTH, Act::Write),
            (38, BOTH, Act::Read),
            (51, BOTH, Act::Settings),
            (105, ARROW, Act::GoLeft),
            (106, ARROW, Act::GoRight),
            (103, ARROW, Act::GoUp),
            (108, ARROW, Act::GoDown),
            (28, BOTH, Act::Whole),
            (44, BOTH, Act::Reopen),
            (103, BOTH, Act::CommandBefore),
            (108, BOTH, Act::CommandAfter),
            (24, BOTH, Act::CopyOutput),
            (34, BOTH, Act::Changes),
            (30, BOTH, Act::Calls),
        ] {
            assert_eq!(keys.act(place, held), Some(act), "{place}");
        }
        // Bash undoes with it, and stops programs with the other.
        assert_eq!(keys.act(12, BOTH), None);
        assert_eq!(keys.act(46, CTRL), None);
        assert_eq!(keys.act(0, BOTH), None);
        let all = Held { alt: true, ..BOTH };
        assert_eq!(keys.act(20, all), None);
    }

    #[test]
    fn keys_are_read_as_people_write_them() {
        for text in ["Ctrl+Shift+T", "ctrl + shift + t", "Shift+Control+T"] {
            let (keys, wrong) = Keys::choose(&[(3, "copy", text), (4, "new_session", "")]);
            assert_eq!(keys.act(20, BOTH), Some(Act::Copy), "{text}");
            assert_eq!(keys.act(46, BOTH), None);
            assert_eq!(keys.name(Act::Copy), "Ctrl+Shift+T");
            assert_eq!(keys.name(Act::NewSession), "");
            assert_eq!(wrong, [0; 0]);
        }
        let (keys, _) = Keys::choose(&[(1, "sidebar", "F9")]);
        assert_eq!(keys.act(67, Held::default()), Some(Act::Sidebar));
    }

    #[test]
    fn nine_numbers_go_to_the_sessions() {
        let usual = Keys::default();
        for (place, act) in [
            (2, Some(Act::GoTo(1))),
            (6, Some(Act::GoTo(5))),
            (10, Some(Act::GoTo(9))),
            // On the number pad.
            (80, Some(Act::GoTo(2))),
            (11, None),
        ] {
            assert_eq!(usual.act(place, BOTH), act, "{place}");
            assert_eq!(usual.act(place, ARROW), None, "{place}");
        }
        assert_eq!(usual.name(Act::GoTo(1)), "Ctrl+Shift+1");
        // Whichever number is named, all nine go with it.
        let (keys, wrong) = Keys::choose(&[(1, "go_to", "Alt+4"), (2, "find", "Alt+7")]);
        assert_eq!(wrong, [0; 0]);
        let alt = Held {
            alt: true,
            ..Held::default()
        };
        assert_eq!(keys.name(Act::GoTo(1)), "Alt+1");
        assert_eq!(keys.act(3, alt), Some(Act::GoTo(2)));
        assert_eq!(keys.act(3, BOTH), None);
        // What the person chose for one of them stays with that.
        assert_eq!(keys.act(8, alt), Some(Act::Find));
        // Without a number, nothing could be counted.
        let (keys, wrong) = Keys::choose(&[(1, "go_to", "Alt+K")]);
        assert_eq!((keys, wrong), (Keys::default(), vec![1]));
        let (keys, wrong) = Keys::choose(&[(1, "go_to", "")]);
        assert_eq!((keys.act(2, BOTH), wrong), (None, vec![]));
    }

    #[test]
    fn keys_needed_for_writing_are_refused() {
        for text in [
            "t",
            "Shift+T",
            "Enter",
            "Ctrl+",
            "Ctrl+Nothing",
            "Hyper+T",
            "+",
        ] {
            let (keys, wrong) = Keys::choose(&[(7, "copy", text)]);
            assert_eq!(keys, Keys::default(), "{text}");
            assert_eq!(wrong, [7], "{text}");
        }
        assert_eq!(Keys::choose(&[(7, "dance", "Ctrl+Y")]).1, [7]);
    }

    #[test]
    fn a_key_for_two_things_is_told() {
        let (keys, wrong) = Keys::choose(&[(5, "copy", "Ctrl+Y"), (6, "paste", "Ctrl+Y")]);
        assert_eq!(keys.act(21, CTRL), Some(Act::Copy));
        assert_eq!(keys.act(47, BOTH), Some(Act::Paste));
        assert_eq!(wrong, [6]);
        // Taken from something that kept its usual keys.
        let (keys, wrong) = Keys::choose(&[(5, "copy", "Ctrl+Shift+T")]);
        assert_eq!(keys.act(20, BOTH), Some(Act::Copy));
        assert_eq!(keys.name(Act::NewSession), "");
        assert_eq!(wrong, [5]);
    }
}
