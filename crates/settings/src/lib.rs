//! The settings file: plain text the person can read and change.
//!
//! It is read line by line, so that one mistake costs one setting and no more.

mod change;
mod extras;
mod keys;

use std::collections::BTreeSet;

use toml::{Table, Value};

pub use change::{change, change_keys};
pub use extras::Extra;
pub use keys::{Act, Held, Keys, letter_at};

/// The size of the letters, in points, and what it may be.
const TEXT_SIZE: f64 = 17.0;
const SMALLEST: f64 = 6.0;
const LARGEST: f64 = 72.0;

/// The letters of everything but Arabic, the room of a line as a share of
/// their size, and the colours of this program.
const LATIN_FONT: &str = "IBM Plex Mono";
const LINE_SPACE: f64 = 1.45;
const COLOURS: &str = "glass";

/// How many lines of output a session keeps, about, and what that may be. The
/// most take 700 MB in each session that prints so much.
const LINES: u32 = 14_000;
const FEWEST_LINES: u32 = 1_000;
const MOST_LINES: u32 = 1_000_000;

/// How many lines a session has in the sidebar, and at most.
const ROW_LINES: u8 = 2;
const MOST_ROW_LINES: u8 = 3;

/// The words of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    /// Those of the desktop.
    #[default]
    System,
    /// Always Arabic.
    Arabic,
    /// Always English.
    English,
}

/// Light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// As the desktop.
    #[default]
    System,
    /// Always light.
    Day,
    /// Always dark.
    Night,
}

/// What the glass of the window is tinted with. Each one has a night and a day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Glass {
    /// Warm grey.
    #[default]
    Smoke,
    /// Deep blue, like the icon.
    Blue,
    /// The green blue of the first version.
    Teal,
}

/// What the person said when asked whether they know terminals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Beginning {
    /// Nothing yet.
    #[default]
    Unasked,
    /// They came for Claude Code.
    Claude,
    /// They want to learn it.
    Learn,
    /// They know it.
    Known,
}

impl Beginning {
    /// How it stands in the settings file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Unasked => "",
            Self::Claude => "claude",
            Self::Learn => "learn",
            Self::Known => "known",
        }
    }

    fn named(name: &str) -> Option<Self> {
        let all = [Self::Unasked, Self::Claude, Self::Learn, Self::Known];
        all.into_iter().find(|one| one.name() == name)
    }

    /// The help it turns on.
    #[must_use]
    pub fn extras(self) -> &'static [Extra] {
        match self {
            Self::Unasked | Self::Known => &[],
            Self::Claude => &[Extra::Guide, Extra::Careful, Extra::EasyCopy],
            Self::Learn => &[Extra::Guide, Extra::Careful, Extra::EasyCopy, Extra::Tasks],
        }
    }
}

/// Which language is spoken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speech {
    /// Either. It is found out each time.
    #[default]
    Both,
    /// Always English.
    English,
    /// Always Arabic.
    Arabic,
}

/// The letters of Arabic text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArabicFont {
    /// IBM Plex Sans Arabic, which fits the Latin letters.
    #[default]
    Plex,
    /// Noto Naskh Arabic, as in books.
    Naskh,
}

/// So long the words for voice typing may be, in bytes.
const MOST_WORDS: usize = 4000;

/// The usual place where the helper asks, and the usual model.
const AI_ADDRESS: &str = "https://api.anthropic.com";
const AI_MODEL: &str = "claude-opus-5-6";

/// How a file opens at one of its lines.
const EDITOR: &str = "code --goto {file}:{line}";

/// What the person chose.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Whether the person knows terminals.
    pub beginning: Beginning,
    /// The words of the window.
    pub language: Language,
    /// Light or dark.
    pub theme: Theme,
    /// The tint of the window, and of sessions without colours of their own.
    pub glass: Glass,
    /// The size of the letters in points.
    pub text_size: f64,
    /// The letters of Arabic text.
    pub arabic_font: ArabicFont,
    /// The letters of everything else in sessions.
    pub latin_font: String,
    /// The height of a line as a share of the size of its letters.
    pub line_space: f64,
    /// The colours of sessions at night and by day: ready ones by their name,
    /// or a file of Konsole.
    pub night_colours: String,
    /// See `night_colours`.
    pub day_colours: String,
    /// Panels one can't see through.
    pub solid_panels: bool,
    /// Desktop alerts for sessions out of sight.
    pub alerts: bool,
    /// A question that nobody has seen for a while is told once more.
    pub remind: bool,
    /// Left and Right follow the text on the screen.
    pub arrows_follow_text: bool,
    /// The output of sessions is kept for the next time.
    pub keep_output: bool,
    /// The computer doesn't go to sleep by itself while Claude works.
    pub stay_awake: bool,
    /// How much of the limits is used is shown, and when a conversation is
    /// nearly full.
    pub claude_limits: bool,
    /// Which chat called which AI is shown.
    pub calls: bool,
    /// Say what happened in a session while the person was away.
    pub tell_away: bool,
    /// Sessions go on when the window closes.
    pub keep_running: bool,
    /// Look once a day whether there is a newer version.
    pub check_updates: bool,
    /// What is copied from an AI has no margin and no broken lines.
    pub clean_copy: bool,
    /// Say once that there is a shorter way.
    pub shorter_ways: bool,
    /// About how many lines of output a session keeps.
    pub scrollback: u32,
    /// How many lines each session has in the sidebar.
    pub row_lines: u8,
    /// The advanced features that are on.
    extras: BTreeSet<Extra>,
    /// Where the helper asks, and which model.
    pub ai_address: String,
    pub ai_model: String,
    /// The language of voice typing.
    pub voice_language: Speech,
    /// Names and words that it should know, with commas between them. "heard =
    /// written" replaces one by another.
    pub voice_words: String,
    /// The command that opens a file, with `{file}` and `{line}`. Empty for the
    /// program of the desktop.
    pub editor: String,
    /// Which keys do what.
    pub keys: Keys,
}

/// Takes a name over: some text on one line.
fn name_in(value: &Value, place: &mut String) -> bool {
    let name = value.as_str().filter(|name| {
        !name.trim().is_empty() && name.len() <= 200 && !name.contains(char::is_control)
    });
    name.map(|name| name.clone_into(place)).is_some()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            beginning: Beginning::Unasked,
            language: Language::System,
            theme: Theme::System,
            glass: Glass::Smoke,
            text_size: TEXT_SIZE,
            arabic_font: ArabicFont::Plex,
            latin_font: LATIN_FONT.to_owned(),
            line_space: LINE_SPACE,
            night_colours: COLOURS.to_owned(),
            day_colours: COLOURS.to_owned(),
            solid_panels: false,
            alerts: true,
            remind: true,
            clean_copy: true,
            shorter_ways: true,
            arrows_follow_text: true,
            keep_output: true,
            stay_awake: true,
            claude_limits: true,
            calls: true,
            tell_away: true,
            keep_running: true,
            check_updates: true,
            scrollback: LINES,
            row_lines: ROW_LINES,
            extras: BTreeSet::new(),
            ai_address: AI_ADDRESS.to_owned(),
            ai_model: AI_MODEL.to_owned(),
            voice_language: Speech::Both,
            voice_words: String::new(),
            editor: EDITOR.to_owned(),
            keys: Keys::default(),
        }
    }
}

impl Settings {
    /// Reads a settings file. Whatever it doesn't say is as usual. Also returns
    /// the numbers of the lines that can't be used.
    #[must_use]
    pub fn read(text: &str) -> (Self, Vec<u32>) {
        let mut settings = Self::default();
        let mut wrong = Vec::new();
        let mut keys: Vec<(u32, String, String)> = Vec::new();
        let mut part = String::new();
        // What the third line was called until version 0.3.0.
        let (mut details, mut has_lines) = (false, false);
        let text = text.trim_start_matches('\u{feff}');
        for (number, line) in (1..).zip(text.lines()) {
            let Ok(table) = line.parse::<Table>() else {
                wrong.push(number);
                continue;
            };
            let Some((name, value)) = table.into_iter().next() else {
                continue;
            };
            if line.trim_start().starts_with('[') {
                if name != "keys" {
                    wrong.push(number);
                }
                part = name;
                continue;
            }
            let good = match (part.as_str(), value) {
                ("", Value::Boolean(on)) if name == "row_details" => {
                    details = on;
                    true
                }
                ("", value) => {
                    has_lines |= name == "row_lines";
                    settings.set(&name, &value)
                }
                ("keys", Value::String(press)) => {
                    keys.push((number, name, press));
                    true
                }
                ("keys", _) => false,
                // The name of that part was wrong, and is told already.
                _ => true,
            };
            if !good {
                wrong.push(number);
            }
        }
        if details && !has_lines {
            settings.row_lines = MOST_ROW_LINES;
        }
        let chosen: Vec<_> = (keys.iter())
            .map(|(line, name, press)| (*line, name.as_str(), press.as_str()))
            .collect();
        let (keys, more) = Keys::choose(&chosen);
        settings.keys = keys;
        wrong.extend(more);
        wrong.sort_unstable();
        wrong.dedup();
        (settings, wrong)
    }

    /// Whether a text is a settings file, perhaps with mistakes in it.
    #[must_use]
    pub fn is_file(text: &str) -> bool {
        let mut settings = Self::default();
        let lines = text.trim_start_matches('\u{feff}').lines();
        let mut said = lines.filter_map(|line| line.parse::<Table>().ok()?.into_iter().next());
        said.any(|(name, value)| settings.set(&name, &value))
    }

    /// Whether an advanced feature is on.
    #[must_use]
    pub fn has(&self, extra: Extra) -> bool {
        self.extras.contains(&extra)
    }

    /// The names of the advanced features that are on.
    pub fn extras(&self) -> impl Iterator<Item = &'static str> {
        self.extras.iter().map(|extra| extra.name())
    }

    /// Takes one setting over. Returns whether there is such a one.
    fn set(&mut self, name: &str, value: &Value) -> bool {
        if let Some(extra) = Extra::named(name) {
            return match value {
                Value::Boolean(true) => {
                    self.extras.insert(extra);
                    true
                }
                Value::Boolean(false) => {
                    self.extras.remove(&extra);
                    true
                }
                _ => false,
            };
        }
        let switch = match name {
            "solid_panels" => Some(&mut self.solid_panels),
            "alerts" => Some(&mut self.alerts),
            "remind" => Some(&mut self.remind),
            "clean_copy" => Some(&mut self.clean_copy),
            "shorter_ways" => Some(&mut self.shorter_ways),
            "arrows_follow_text" => Some(&mut self.arrows_follow_text),
            "keep_output" => Some(&mut self.keep_output),
            "stay_awake" => Some(&mut self.stay_awake),
            "claude_limits" => Some(&mut self.claude_limits),
            "calls" => Some(&mut self.calls),
            "tell_away" => Some(&mut self.tell_away),
            "keep_running" => Some(&mut self.keep_running),
            "check_updates" => Some(&mut self.check_updates),
            _ => None,
        };
        match (name, value) {
            (_, Value::Boolean(on)) => switch.map(|switch| *switch = *on).is_some(),
            ("language", Value::String(word)) => {
                self.language = match word.as_str() {
                    "system" => Language::System,
                    "ar" => Language::Arabic,
                    "en" => Language::English,
                    _ => return false,
                };
                true
            }
            ("beginning", Value::String(word)) => {
                let named = Beginning::named(word);
                named.map(|named| self.beginning = named).is_some()
            }
            ("theme", Value::String(word)) => {
                self.theme = match word.as_str() {
                    "system" => Theme::System,
                    "day" => Theme::Day,
                    "night" => Theme::Night,
                    _ => return false,
                };
                true
            }
            ("glass", Value::String(word)) => {
                self.glass = match word.as_str() {
                    "smoke" => Glass::Smoke,
                    "blue" => Glass::Blue,
                    "teal" => Glass::Teal,
                    _ => return false,
                };
                true
            }
            ("arabic_font", Value::String(word)) => {
                self.arabic_font = match word.as_str() {
                    "plex" => ArabicFont::Plex,
                    "naskh" => ArabicFont::Naskh,
                    _ => return false,
                };
                true
            }
            ("voice_language", Value::String(word)) => {
                self.voice_language = match word.as_str() {
                    "both" => Speech::Both,
                    "en" => Speech::English,
                    "ar" => Speech::Arabic,
                    _ => return false,
                };
                true
            }
            ("voice_words", Value::String(words)) => {
                let good = words.len() <= MOST_WORDS && !words.contains(char::is_control);
                if good {
                    self.voice_words.clone_from(words);
                }
                good
            }
            ("editor", Value::String(command)) => {
                self.editor.clone_from(command);
                true
            }
            ("text_size", value) => {
                let whole = |value: &Value| i32::try_from(value.as_integer()?).ok();
                let size = value.as_float().or_else(|| whole(value).map(f64::from));
                let size = size.filter(|size| (SMALLEST..=LARGEST).contains(size));
                size.map(|size| self.text_size = size).is_some()
            }
            ("ai_address", value) => name_in(value, &mut self.ai_address),
            ("ai_model", value) => name_in(value, &mut self.ai_model),
            ("latin_font", value) => name_in(value, &mut self.latin_font),
            ("night_colours", value) => name_in(value, &mut self.night_colours),
            ("day_colours", value) => name_in(value, &mut self.day_colours),
            ("line_space", value) => {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a small number, or it is refused"
                )]
                let space = value
                    .as_float()
                    .or_else(|| value.as_integer().map(|whole| whole as f64));
                let space = space.filter(|space| (1.0..=2.5).contains(space));
                space.map(|space| self.line_space = space).is_some()
            }
            ("scrollback", value) => {
                let lines = value
                    .as_integer()
                    .and_then(|lines| u32::try_from(lines).ok());
                let lines = lines.filter(|lines| (FEWEST_LINES..=MOST_LINES).contains(lines));
                lines.map(|lines| self.scrollback = lines).is_some()
            }
            ("row_lines", value) => {
                let lines = value
                    .as_integer()
                    .and_then(|lines| u8::try_from(lines).ok());
                let lines = lines.filter(|lines| (1..=MOST_ROW_LINES).contains(lines));
                lines.map(|lines| self.row_lines = lines).is_some()
            }
            _ => false,
        }
    }

    /// A settings file that says what is so anyway, for the person to change.
    #[must_use]
    pub fn example() -> &'static str {
        include_str!("example.toml")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_says_what_is_so_anyway() {
        let (settings, wrong) = Settings::read(Settings::example());
        assert_eq!((settings, wrong), (Settings::default(), vec![]));
        assert_eq!(Settings::read(""), (Settings::default(), vec![]));
    }

    #[test]
    fn the_example_names_every_setting() {
        // Each line, changed, must change something.
        let example = Settings::example();
        for (word, other) in [
            ("language = \"system\"", "language = \"ar\""),
            ("theme = \"system\"", "theme = \"night\""),
            ("beginning = \"\"", "beginning = \"learn\""),
            ("glass = \"smoke\"", "glass = \"teal\""),
            ("text_size = 17", "text_size = 12.5"),
            ("arabic_font = \"plex\"", "arabic_font = \"naskh\""),
            ("editor = \"code --goto {file}:{line}\"", "editor = \"\""),
            ("ai_model = \"claude-opus-5-6\"", "ai_model = \"qwen3\""),
            (
                "ai_address = \"https://api.anthropic.com\"",
                "ai_address = \"http://127.0.0.1:11434\"",
            ),
            ("solid_panels = false", "solid_panels = true"),
            ("voice_language = \"both\"", "voice_language = \"ar\""),
            (
                "voice_words = \"\"",
                "voice_words = \"Itqan, red me = README\"",
            ),
            ("alerts = true", "alerts = false"),
            ("remind = true", "remind = false"),
            ("clean_copy = true", "clean_copy = false"),
            ("shorter_ways = true", "shorter_ways = false"),
            ("arrows_follow_text = true", "arrows_follow_text = false"),
            ("keep_output = true", "keep_output = false"),
            ("stay_awake = true", "stay_awake = false"),
            ("claude_limits = true", "claude_limits = false"),
            ("calls = true", "calls = false"),
            ("tell_away = true", "tell_away = false"),
            ("keep_running = true", "keep_running = false"),
            ("check_updates = true", "check_updates = false"),
            ("scrollback = 14000", "scrollback = 50000"),
            ("row_lines = 2", "row_lines = 3"),
            ("latin_font = \"IBM Plex Mono\"", "latin_font = \"Hack\""),
            ("line_space = 1.45", "line_space = 1.2"),
            ("night_colours = \"glass\"", "night_colours = \"gruvbox\""),
            ("day_colours = \"glass\"", "day_colours = \"solarized\""),
            ("split = \"Ctrl+Shift+D\"", "split = \"Alt+D\""),
        ] {
            assert!(example.contains(word), "{word}");
            let (settings, wrong) = Settings::read(&example.replace(word, other));
            assert_ne!(settings, Settings::default(), "{other}");
            assert_eq!(wrong, [0; 0], "{other}");
        }
    }

    #[test]
    fn advanced_features_are_off_until_they_are_wanted() {
        let example = Settings::example();
        for extra in Extra::ALL {
            let name = extra.name();
            assert!(!Settings::default().has(extra), "{name}");
            let line = format!("{name} = false");
            assert!(example.contains(&line), "{name}");
            let on = example.replace(&line, &format!("{name} = true"));
            let (settings, wrong) = Settings::read(&on);
            assert_eq!(settings.extras().collect::<Vec<_>>(), [name]);
            assert!(settings.has(extra) && wrong.is_empty(), "{name}");
        }
        assert_eq!(Settings::read("copy_on_select = 1").1, [1]);
    }

    #[test]
    fn whoever_knows_terminals_gets_no_help_unasked() {
        assert_eq!(Beginning::Known.extras(), []);
        assert!(!Beginning::Claude.extras().contains(&Extra::Tasks));
        assert!(Beginning::Learn.extras().contains(&Extra::Tasks));
        assert_eq!(Settings::read("beginning = \"expert\"").1, [1]);
    }

    #[test]
    fn letters_and_colours_have_a_name_and_lines_some_room() {
        for wrong in [
            "latin_font = \"\"",
            "latin_font = 3",
            "night_colours = \"a\\u001bb\"",
            "line_space = 0.9",
            "line_space = 3",
            "line_space = nan",
            "voice_language = \"fr\"",
            "voice_words = \"a\\nb\"",
        ] {
            assert_eq!(
                Settings::read(wrong),
                (Settings::default(), vec![1]),
                "{wrong}"
            );
        }
        let (settings, wrong) =
            Settings::read("line_space = 2\nday_colours = \"Mine.colorscheme\"");
        assert!(wrong.is_empty() && (settings.line_space - 2.0).abs() < 1e-9);
        assert_eq!(settings.day_colours, "Mine.colorscheme");
    }

    #[test]
    fn output_has_an_end() {
        for (lines, good) in [
            ("999", false),
            ("1000", true),
            ("1000001", false),
            ("\"all\"", false),
        ] {
            let (settings, wrong) = Settings::read(&format!("scrollback = {lines}"));
            assert_eq!(wrong.is_empty(), good, "{lines}");
            assert_eq!(settings.scrollback == LINES, !good, "{lines}");
        }
    }

    #[test]
    fn a_wrong_line_costs_only_itself() {
        let text = "\u{feff}theme = \"night\"\r\n\
            text_size = \"big\"\n\
            text_size 12\n\
            colour = 3\n\
            alerts = false # quiet\n\
            language = \"fr\"\n\
            glass = \"red\"\n\
            [keys]\n\
            copy = 5\n\
            paste = \"Ctrl+Y\"\n\
            [games]\n\
            chess = true\n";
        let (settings, wrong) = Settings::read(text);
        assert_eq!(wrong, [2, 3, 4, 6, 7, 9, 11]);
        assert_eq!(settings.glass, Glass::Smoke);
        assert_eq!(settings.theme, Theme::Night);
        assert!(!settings.alerts);
        assert_eq!(settings.keys.name(Act::Paste), "Ctrl+Y");
        assert_eq!(settings.text_size, TEXT_SIZE);
    }

    #[test]
    fn a_row_has_one_to_three_lines() {
        for (text, lines, good) in [
            ("row_lines = 1", 1, true),
            ("row_lines = 3", 3, true),
            ("row_lines = 0", 2, false),
            ("row_lines = 4", 2, false),
            // As it was called before.
            ("row_details = true", 3, true),
            ("row_details = false", 2, true),
            ("row_details = true\nrow_lines = 2", 2, true),
            ("row_lines = 1\nrow_details = true", 1, true),
        ] {
            let (settings, wrong) = Settings::read(text);
            assert_eq!(
                (settings.row_lines, wrong.is_empty()),
                (lines, good),
                "{text}"
            );
        }
    }

    #[test]
    fn letters_have_a_readable_size() {
        for (text, size) in [
            ("5", None),
            ("73", None),
            ("nan", None),
            ("-9000000000", None),
            ("6", Some(6.0)),
            ("72.0", Some(72.0)),
        ] {
            let (settings, wrong) = Settings::read(&format!("text_size = {text}"));
            assert_eq!(settings.text_size, size.unwrap_or(TEXT_SIZE), "{text}");
            assert_eq!(wrong.is_empty(), size.is_some(), "{text}");
        }
    }
}
