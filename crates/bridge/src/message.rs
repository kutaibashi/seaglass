//! Types a long message into the box of an AI, the way a person would.
//!
//! Before each piece it looks whether the one before has arrived, and it only
//! presses Enter when the box still ends with the message. So the message can
//! never answer a question that came up meanwhile.

use std::ops::RangeInclusive;
use std::path::Path;
use std::time::{Duration, Instant};

use arabic::letters::is_mark;
use assistants::Assistant;
use term::Shown;

/// Letters typed at once. They take much more for something pasted.
const PIECE: usize = 60;
/// How long a piece may take to appear.
const LONGEST: Duration = Duration::from_secs(2);
/// How long an AI may take to read a picture and make it smaller.
const LONGEST_PICTURE: Duration = Duration::from_secs(10);
/// Between the last letter and Enter. So soon after other keys, Codex takes it for a
/// new line.
const PAUSE: Duration = Duration::from_millis(150);
/// So many letters at the end tell one text from another.
const TAIL: usize = 8;

/// Why a message was not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The AI is busy or asks something.
    StateChanged,
    /// The letters did not appear in its box.
    NotShown,
    /// A picture did not become one there.
    NoPicture,
    /// The box held something before. The message stands behind it.
    HeldText,
    /// The AI is gone.
    Ended,
}

/// What to do next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Wait,
    Type(String),
    Enter,
    Stop(Why),
}

/// The box of an AI, as far as it can be seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Seen {
    words: InputBox,
    /// The last of the pictures that go with the words, by a name of its own.
    picture: Option<String>,
}

impl Seen {
    pub(crate) fn find(shown: &Shown, assistant: Assistant) -> Self {
        let words = InputBox::find(shown, assistant);
        let picture = match (&words, assistant) {
            (InputBox::Missing, _) => None,
            (_, Assistant::Antigravity) => attached(&shown.rows),
            _ => words.picture().map(str::to_owned),
        };
        Self { words, picture }
    }

    /// Nothing stands in it.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.words == InputBox::Empty && self.picture.is_none()
    }

    /// Whether a message stands in it, up to its end. `None` when there is no
    /// box to see.
    pub(crate) fn holds(&self, message: &str) -> Option<bool> {
        let tail = end_of(&letters(message));
        // Without a word, it was pictures only.
        let there = || match tail.as_str() {
            "" => self.picture.is_some(),
            tail => self.words.ends_with(tail),
        };
        (self.words != InputBox::Missing).then(there)
    }
}

/// How many pictures are with a message, as Antigravity says it above its box:
/// "📎 2 media attached". Below that stand their names, if somebody opened it.
fn attached(rows: &[String]) -> Option<String> {
    let above = rows.iter().rposition(|row| is_line(row))?;
    let mut near = (rows.get(..above)?.iter().rev()).take_while(|row| !row.trim().is_empty());
    let (_, about) = near.find_map(|row| row.split_once('📎'))?;
    let digits = about.trim_start().chars();
    Some(digits.take_while(char::is_ascii_digit).collect())
}

fn is_line(row: &str) -> bool {
    row.starts_with('─')
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum InputBox {
    /// There is none, or a question stands in its place.
    Missing,
    Empty,
    /// Its letters, without blanks, signs and vowel marks.
    Holds(String),
}

impl InputBox {
    /// Its sign stands right below a line across the window. Options to choose
    /// from have the same sign, but no line above it. Codex may draw a ground instead
    /// of the line, and hides the cursor while one can choose.
    fn find(shown: &Shown, assistant: Assistant) -> Self {
        let sign = match assistant {
            Assistant::Claude => '❯',
            Assistant::Codex => '›',
            Assistant::Antigravity => '>',
            _ => return Self::Missing,
        };
        if !shown.cursor {
            return Self::Missing;
        }
        let mut rows = Vec::new();
        let mut above = shown.rows.iter().rev();
        while let Some(row) = above.next() {
            if let Some(first) = row.strip_prefix(sign) {
                // Codex strews stars into the empty rows at first.
                let is_free = |row: &str| is_line(row) || letters(row).is_empty();
                let is_its = match (above.next(), assistant) {
                    (over, Assistant::Codex) => over.is_none_or(|row| is_free(row)),
                    (over, _) => over.is_some_and(|row| is_line(row)),
                };
                if !is_its {
                    return Self::Missing;
                }
                rows.push(first);
                break;
            }
            let goes_on = assistant == Assistant::Claude && row.contains('↑');
            if is_line(row) && goes_on && !rows.is_empty() {
                break;
            }
            // Further in, it stands before the answer to a question.
            if assistant == Assistant::Codex && row.trim_start().starts_with(sign) {
                return Self::Missing;
            }
            if !(row.trim().is_empty() || row.starts_with("  ")) {
                return Self::Missing;
            }
            rows.push(row);
        }
        rows.reverse();
        let text = rows.concat() + &shown.after;
        let is_nothing = |sign: char| {
            let is_star = assistant == Assistant::Codex && STARS.contains(&sign);
            sign.is_whitespace() || is_star
        };
        // The others draw their hint dimmed, and Antigravity in grey.
        let is_hint = assistant == Assistant::Antigravity && shown.greyed;
        let is_free = is_hint || shown.after.chars().all(is_nothing);
        if rows.is_empty() {
            Self::Missing
        } else if let [row] = &*rows
            && row.trim().is_empty()
            && is_free
        {
            Self::Empty
        } else {
            Self::Holds(letters(&text))
        }
    }

    fn ends_with(&self, tail: &str) -> bool {
        matches!(self, Self::Holds(text) if text.ends_with(tail))
    }

    /// The picture at its end, as Claude Code and Codex write it: "[Image #1]".
    fn picture(&self) -> Option<&str> {
        let Self::Holds(text) = self else {
            return None;
        };
        let name = text.trim_end_matches(|letter: char| letter.is_ascii_digit());
        let from = name.strip_suffix(PICTURE)?.len();
        (name.len() < text.len()).then(|| &text[from..])
    }
}

/// What Codex strews into the empty room around its box in the first seconds.
const STARS: RangeInclusive<char> = '\u{2800}'..='\u{28ff}';

/// What they call a picture in their box, without signs.
const PICTURE: &str = "Image";

/// So much of it that it is known again.
fn end_of(letters: &str) -> String {
    let more = letters.chars().count().saturating_sub(TAIL);
    letters.chars().skip(more).collect()
}

/// What stays the same wherever a line is broken and however marks are shown.
fn letters(text: &str) -> String {
    text.chars()
        .filter(|letter| letter.is_alphanumeric() && !is_mark(*letter))
        .collect()
}

/// What the box ends with once everything before has arrived.
enum End {
    /// Nothing was typed yet.
    Open,
    /// The last letters of what was typed.
    Words(String),
    /// A picture.
    Picture(String),
}

/// One message on its way.
pub(crate) struct Message {
    /// Who gets it.
    assistant: Assistant,
    /// The files of pictures that still have to go there, the last one first.
    pictures: Vec<String>,
    /// How the last picture before was called, while one is on its way.
    pasted: Option<String>,
    pieces: Vec<String>,
    /// So many were typed.
    typed: usize,
    end: End,
    /// When that was seen in the box the last time.
    since: Instant,
    /// Everything was typed.
    whole: bool,
    /// Since when all of it stands there.
    settled: Option<Instant>,
    /// The box was not empty before.
    behind: bool,
}

impl Message {
    /// The pictures go before the text. `None` when there is nothing to send.
    pub(crate) fn new(
        assistant: Assistant,
        text: &str,
        mut pictures: Vec<String>,
        now: Instant,
    ) -> Option<Self> {
        let text = cleaned(assistant, text);
        // A path with a control sign could end the paste.
        pictures.retain(|path| !path.contains(char::is_control));
        pictures.reverse();
        (!text.is_empty() || !pictures.is_empty()).then(|| Self {
            assistant,
            pieces: if text.is_empty() {
                Vec::new()
            } else {
                pieces(&text)
            },
            pictures,
            pasted: None,
            typed: 0,
            end: End::Open,
            since: now,
            whole: false,
            settled: None,
            behind: false,
        })
    }

    /// How many letters were typed, of how many.
    pub(crate) fn progress(&self) -> (usize, usize) {
        let count = |pieces: &[String]| pieces.iter().map(|piece| piece.chars().count()).sum();
        (count(&self.pieces[..self.typed]), count(&self.pieces))
    }

    /// Goes on, as far as the box allows. While the AI is at rest only.
    pub(crate) fn step(&mut self, shown: &Shown, now: Instant) -> Next {
        self.go_on(&Seen::find(shown, self.assistant), now)
    }

    /// Everything that was typed has arrived.
    fn stands_in(&self, seen: &Seen) -> bool {
        match &self.end {
            End::Open => seen.words != InputBox::Missing,
            End::Words(tail) => seen.words.ends_with(tail),
            End::Picture(name) => seen.picture.as_ref() == Some(name),
        }
    }

    fn go_on(&mut self, seen: &Seen, now: Instant) -> Next {
        let waited = now.saturating_duration_since(self.since);
        if self.whole {
            if !self.stands_in(seen) {
                // In a text that repeats itself, the end was taken for this one.
                self.settled = None;
                return if waited < LONGEST {
                    Next::Wait
                } else {
                    Next::Stop(Why::StateChanged)
                };
            }
            self.since = now;
            let settled = *self.settled.get_or_insert(now);
            return if now.saturating_duration_since(settled) < PAUSE {
                Next::Wait
            } else if self.behind {
                Next::Stop(Why::HeldText)
            } else {
                Next::Enter
            };
        }
        if let Some(before) = &self.pasted {
            match &seen.picture {
                Some(name) if name != before => self.end = End::Picture(name.clone()),
                _ if waited < LONGEST_PICTURE => return Next::Wait,
                _ => return Next::Stop(Why::NoPicture),
            }
            self.pasted = None;
            self.since = now;
        }
        if !self.stands_in(seen) {
            return match seen.words {
                _ if waited < LONGEST => Next::Wait,
                InputBox::Missing if self.typed > 0 => Next::Stop(Why::StateChanged),
                _ => Next::Stop(Why::NotShown),
            };
        }
        self.since = now;
        let first = matches!(self.end, End::Open);
        let is_empty = seen.words == InputBox::Empty && seen.picture.is_none();
        self.behind |= first && !is_empty;
        let line = if first && self.behind { "\n" } else { "" };
        if let Some(path) = self.pictures.pop() {
            self.pasted = Some(seen.picture.clone().unwrap_or_default());
            let path = pasted_path(self.assistant, &path);
            return Next::Type(format!("{line}\u{1b}[200~{path}\u{1b}[201~"));
        }
        let Some(piece) = self.pieces.get(self.typed) else {
            self.whole = true;
            self.settled = Some(now);
            return Next::Wait;
        };
        let before = match std::mem::replace(&mut self.end, End::Open) {
            End::Words(tail) => tail,
            // There it stands in the text.
            End::Picture(name) if self.assistant != Assistant::Antigravity => name,
            _ => String::new(),
        };
        self.end = End::Words(end_of(&(before + &letters(piece))));
        self.typed += 1;
        Next::Type(format!("{line}{piece}"))
    }
}

/// The path of a picture as an AI takes it. Claude Code wants it as it is, the others as
/// a shell would read it.
pub(crate) fn pasted_path(assistant: Assistant, path: &str) -> String {
    // Codex knows those of Windows, whatever is in them.
    let is_plain = assistant == Assistant::Claude || cfg!(windows);
    let quoted = || claude::quoted(Path::new(path));
    let quoted = (!is_plain).then(quoted).flatten();
    quoted.unwrap_or_else(|| path.to_owned())
}

/// A sign that takes no room, and that no program forgets as it does blanks.
const HIDDEN: char = '\u{200b}';

/// The text without anything that would do something in the box.
fn cleaned(assistant: Assistant, text: &str) -> String {
    let text: String = (text.replace("\r\n", "\n").replace('\r', "\n"))
        .replace('\t', "    ")
        .chars()
        .filter(|letter| *letter == '\n' || !letter.is_control())
        .collect();
    let text = text.trim_end().trim_start_matches('\n');
    let mut clean = String::with_capacity(text.len() + 2);
    // At the start, these change what the box does.
    if assistant == Assistant::Codex && text.trim_start().starts_with('!') {
        // It forgets blanks there, and would run the rest as a command.
        clean.push(HIDDEN);
    } else if text.starts_with(['!', '#', '?', '&']) {
        clean.push(' ');
    }
    // Behind one of these at the end, a list is open and takes the next key.
    let opens: &[char] = match assistant {
        Assistant::Codex => &['@', '$'],
        _ => &['@'],
    };
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            clean.push('\n');
        }
        clean += line;
        if line
            .split(' ')
            .next_back()
            .is_some_and(|word| word.starts_with(opens))
        {
            clean.push(' ');
        }
    }
    // Enter behind it makes a new line.
    if clean.ends_with('\\') {
        clean.push(' ');
    }
    clean
}

/// Cuts a text for typing. The first piece ends with the first letter that can
/// be seen, to know whether letters arrive at all.
fn pieces(text: &str) -> Vec<String> {
    let mut pieces = vec![String::new()];
    let mut many = 0;
    let mut joined = false;
    let mut seen = false;
    for letter in text.chars() {
        let joins = is_mark(letter) || matches!(letter, '\u{200d}' | '\u{fe00}'..='\u{fe0f}');
        let full = if pieces.len() == 1 {
            seen
        } else {
            many >= PIECE
        };
        if full && !joins && !joined {
            pieces.push(String::new());
            many = 0;
        }
        if let Some(piece) = pieces.last_mut() {
            piece.push(letter);
        }
        many += 1;
        seen |= !letter.is_whitespace() && letter != HIDDEN;
        joined = letter == '\u{200d}';
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(rows: &[&str], after: &str) -> Shown {
        Shown {
            rows: rows.iter().map(|row| (*row).to_owned()).collect(),
            after: after.to_owned(),
            greyed: false,
            cursor: true,
            typed: None,
        }
    }

    #[test]
    fn nothing_in_the_text_does_anything_by_itself() {
        for (text, expected) in [
            ("مرحبا", "مرحبا"),
            ("\r\n one\r\ntwo\rthree \n\n", " one\ntwo\nthree"),
            ("a\tb\u{1b}[31m\u{7}\u{3}c\u{9b}", "a    b[31mc"),
            // At the start they change what the box does.
            ("!ls", " !ls"),
            ("#note", " #note"),
            ("?", " ?"),
            ("&x", " &x"),
            ("/compact", "/compact"),
            // A list of files stays open behind a name and takes the Enter.
            ("see @main.rs", "see @main.rs "),
            ("see @main.rs\nand go", "see @main.rs \nand go"),
            ("mail me@x.org now", "mail me@x.org now"),
            // Enter behind it makes a new line.
            ("C:\\", "C:\\ "),
            (" \n\t ", ""),
        ] {
            assert_eq!(cleaned(Assistant::Claude, text), expected, "{text:?}");
        }
    }

    #[test]
    fn it_goes_in_small_pieces_and_the_first_is_one_letter() {
        let text = "بِسم الله ".repeat(30) + "👨\u{200d}👩\u{200d}👧\n\nend";
        let pieces = pieces(&text);
        assert_eq!(pieces.concat(), text);
        assert_eq!(pieces[0], "بِ");
        for piece in &pieces {
            assert!(piece.chars().count() <= PIECE + 6, "{piece:?}");
            assert!(!piece.starts_with(is_mark), "{piece:?}");
            assert!(!piece.starts_with('\u{200d}') && !piece.ends_with('\u{200d}'));
        }
        assert!(pieces.len() < 8);
    }

    #[test]
    fn the_box_is_known_by_its_sign() {
        let find =
            |rows: &[&str], after: &str| InputBox::find(&shown(rows, after), Assistant::Claude);
        let holds = |text: &str| InputBox::Holds(text.to_owned());
        assert_eq!(find(&["x", "────", "❯ "], ""), InputBox::Empty);
        assert_eq!(find(&["x", "────", "❯\u{a0}"], "   "), InputBox::Empty);
        assert_eq!(find(&["────", "❯ "], "text"), holds("text"));
        assert_eq!(find(&["────", "❯ مرحبًا بك"], ""), holds("مرحبابك"));
        assert_eq!(
            find(&["❯ old", "────", "❯ one", "", "  two, "], ""),
            holds("onetwo")
        );
        // Its first rows went out of sight.
        assert_eq!(
            find(&["● Hi", "─── ↑ 6 more ───", "  six", "  seven"], ""),
            holds("sixseven")
        );
        // Bash, shell mode, a question, and a cursor somewhere else.
        assert_eq!(find(&["me> "], ""), InputBox::Missing);
        assert_eq!(find(&["────", "! "], ""), InputBox::Missing);
        assert_eq!(
            find(&["────", "❯ one", "────", "  below"], ""),
            InputBox::Missing
        );
        let mut hidden = shown(&["────", "❯ "], "");
        hidden.cursor = false;
        for shown in [hidden, Shown::default()] {
            let found = InputBox::find(&shown, Assistant::Claude);
            assert_eq!(found, InputBox::Missing);
        }
    }

    #[test]
    fn the_box_of_codex_is_known_by_its_sign() {
        let find =
            |rows: &[&str], after: &str| InputBox::find(&shown(rows, after), Assistant::Codex);
        let holds = |text: &str| InputBox::Holds(text.to_owned());
        // With lines, or on a ground of its own.
        assert_eq!(find(&["• Hi", "────", "› "], ""), InputBox::Empty);
        assert_eq!(find(&["• Hi", "", "› "], "  "), InputBox::Empty);
        assert_eq!(find(&["› "], ""), InputBox::Empty);
        // For a while there are stars around it.
        let stars = "  ⠂     ⡀   ⠈ ";
        assert_eq!(find(&["• Hi", stars, "› "], stars), InputBox::Empty);
        assert_eq!(find(&["", "› one"], stars), holds("one"));
        assert_eq!(find(&["", "› ⠓⠑"], ""), holds(""));
        assert_eq!(
            find(&["› old", "", "› one", "", "  مرحبا"], ""),
            holds("oneمرحبا")
        );
        // Its first rows are out of sight.
        assert_eq!(find(&["", "› six    ↑", "  seven"], ""), holds("sixseven"));
        // Something else, a field for an answer, and a command of the shell.
        assert_eq!(find(&["• Hi", "› one"], ""), InputBox::Missing);
        assert_eq!(
            find(&["", "› old", "", "  Share details.", "", "  › yes"], ""),
            InputBox::Missing
        );
        assert_eq!(find(&["", "! ls"], ""), InputBox::Missing);
        assert_eq!(find(&["────", "❯ "], ""), InputBox::Missing);
        let mut asks = shown(&["  May I?", "", "› 1. Yes"], "");
        asks.cursor = false;
        let found = InputBox::find(&asks, Assistant::Codex);
        assert_eq!(found, InputBox::Missing);
    }

    #[test]
    fn the_box_of_antigravity_is_known_by_its_sign() {
        let see = |rows: &[&str], after: &str, greyed| {
            let mut shown = shown(rows, after);
            shown.greyed = greyed;
            Seen::find(&shown, Assistant::Antigravity)
        };
        let holds = |text: &str| InputBox::Holds(text.to_owned());
        assert!(see(&["────", "> "], "", false).is_empty());
        // Its hint is no text, and what the person wrote is.
        assert!(see(&["────", "> "], "Auto mode", true).is_empty());
        assert_eq!(
            see(&["────", "> "], "Auto mode", false).words,
            holds("Automode")
        );
        assert_eq!(see(&["────", "> a"], "b", true).words, holds("ab"));
        let rows = ["────", "> ↑ 19 more lines", "  twenty"];
        assert_eq!(see(&rows, "", false).words, holds("19morelinestwenty"));
        // What was said before, and the shell.
        assert_eq!(
            see(&["────", "> old", "", "● Hi"], "", false).words,
            InputBox::Missing
        );
        assert_eq!(see(&["────", "! "], "", false).words, InputBox::Missing);
        // Pictures stand above it.
        let clip = "  ▸ 📎 2 media attached  (ctrl+o to expand)";
        let seen = see(&[clip, "────", "> "], "", false);
        assert_eq!(
            (seen.picture.as_deref(), &seen.words),
            (Some("2"), &InputBox::Empty)
        );
        assert!(!seen.is_empty());
        // Somebody opened them.
        let open = [
            "  ▾ 📎 1 Media(s) attached",
            "    1. file · 137 B",
            "  (ctrl+o to collapse)",
        ];
        let seen = see(&[&open[..], &["────", "> "]].concat(), "", false);
        assert_eq!(seen.picture.as_deref(), Some("1"));
        let before = ["  ▸ 📎 1 image(s)", "", "  Teal", "────", "> "];
        assert_eq!(see(&before, "", false).picture, None);
        let said = see(&["  2 media attached", "────", "> "], "", false);
        assert_eq!(said.picture, None);
    }

    #[test]
    fn nothing_does_anything_by_itself_in_the_others() {
        for (text, codex, antigravity) in [
            ("!ls", "\u{200b}!ls", " !ls"),
            (" \t!ls", "\u{200b}     !ls", "     !ls"),
            ("?", " ?", " ?"),
            ("in $HOME", "in $HOME ", "in $HOME"),
            ("see @a", "see @a ", "see @a "),
            ("/compact", "/compact", "/compact"),
        ] {
            // The first piece is something that can be seen.
            let first = pieces(codex).swap_remove(0);
            assert!(
                first.ends_with(|last: char| last.is_ascii_graphic()),
                "{first:?}"
            );
            assert_eq!(cleaned(Assistant::Codex, text), codex, "{text:?}");
            assert_eq!(
                cleaned(Assistant::Antigravity, text),
                antigravity,
                "{text:?}"
            );
        }
    }

    #[test]
    #[cfg(unix)]
    fn the_others_want_a_path_in_quotes() {
        let path = "/a/it's a picture.png";
        assert_eq!(pasted_path(Assistant::Claude, path), path);
        for assistant in [Assistant::Codex, Assistant::Antigravity] {
            assert_eq!(pasted_path(assistant, path), r"'/a/it'\''s a picture.png'");
        }
    }

    #[test]
    fn the_first_piece_can_be_seen() {
        for (text, first) in [
            ("!ls is what I ran", " !"),
            ("# المطلوب", " #"),
            ("    fn main() {}", "    f"),
            ("?", " ?"),
            ("👍", "👍"),
        ] {
            let cleaned = cleaned(Assistant::Claude, text);
            assert_eq!(pieces(&cleaned)[0], first, "{text:?}");
            let mut play = Play::new(text, "");
            let begin = play.now;
            while play.step(30) != Next::Enter {
                assert!(play.now - begin < LONGEST, "{text:?}");
            }
        }
    }

    #[test]
    fn a_text_that_repeats_itself_may_come_late() {
        let mut play = Play::new(&"word ".repeat(60), "");
        while !matches!(play.step(30), Next::Wait) {}
        // The box shows the last pieces later than the ones that look the same.
        let whole = std::mem::replace(&mut play.held, "word word wo".into());
        assert_eq!(play.step(100), Next::Wait);
        assert_eq!(play.step(100), Next::Wait);
        play.held = whole;
        assert_eq!(play.step(30), Next::Wait);
        assert_eq!(play.step(160), Next::Enter);
    }

    fn message(text: &str, pictures: &[&str], now: Instant) -> Option<Message> {
        let pictures = pictures.iter().map(|path| (*path).to_owned()).collect();
        Message::new(Assistant::Claude, text, pictures, now)
    }

    /// The box with a text in it.
    fn seen(held: &str) -> Seen {
        let words = match letters(held) {
            _ if held.trim().is_empty() => InputBox::Empty,
            held => InputBox::Holds(held),
        };
        let picture = words.picture().map(str::to_owned);
        Seen { words, picture }
    }

    fn missing() -> Seen {
        Seen {
            words: InputBox::Missing,
            picture: None,
        }
    }

    /// Plays a box that shows what was typed.
    struct Play {
        message: Message,
        now: Instant,
        held: String,
    }

    impl Play {
        fn new(text: &str, held: &str) -> Self {
            let now = Instant::now();
            Self {
                message: message(text, &[], now).expect("a message"),
                now,
                held: held.to_owned(),
            }
        }
        fn step(&mut self, after: u64) -> Next {
            self.now += Duration::from_millis(after);
            let next = self.message.go_on(&seen(&self.held), self.now);
            if let Next::Type(text) = &next {
                self.held += text;
            }
            next
        }
    }

    #[test]
    fn every_piece_waits_for_the_one_before() {
        let text = "واحد اثنان ثلاثة ".repeat(10);
        let mut play = Play::new(&text, "");
        assert_eq!(play.step(0), Next::Type("و".into()));
        play.held.clear();
        assert_eq!(play.step(30), Next::Wait);
        play.held = "و".into();
        let mut steps = 0;
        while let Next::Type(_) = play.step(30) {
            steps += 1;
        }
        assert_eq!(steps, 3);
        assert_eq!(play.held, text.trim_end());
        assert_eq!(play.message.progress().0, play.message.progress().1);
        assert_eq!(play.step(100), Next::Wait);
        assert_eq!(play.step(60), Next::Enter);
    }

    /// What Claude Code makes of a pasted path.
    fn taken(play: &mut Play, number: usize) {
        let from = play.held.find('\u{1b}').expect("a path");
        play.held.truncate(from);
        play.held += &format!("[Image #{number}] ");
    }

    fn with_pictures(text: &str, held: &str, pictures: &[&str]) -> Play {
        let mut play = Play::new("x", held);
        play.message = message(text, pictures, play.now).expect("a message");
        play
    }

    #[test]
    fn pictures_go_before_the_text_and_each_is_waited_for() {
        let mut play = with_pictures("ما هذا؟", "", &["/a/صورة 1.png", "/b.png"]);
        let paste = |path: &str| Next::Type(format!("\u{1b}[200~{path}\u{1b}[201~"));
        assert_eq!(play.step(0), paste("/a/صورة 1.png"));
        // The path alone is no picture yet, and a large one takes its time.
        assert_eq!(play.step(5000), Next::Wait);
        taken(&mut play, 1);
        assert_eq!(play.step(30), paste("/b.png"));
        // The first one is still there. That says nothing about the second.
        let shown = std::mem::replace(&mut play.held, "[Image #1] ".into());
        assert_eq!(play.step(30), Next::Wait);
        play.held = shown;
        taken(&mut play, 2);
        assert_eq!(play.step(30), Next::Type("م".into()));
        while matches!(play.step(30), Next::Type(_)) {}
        assert_eq!(play.held, "[Image #1] [Image #2] ما هذا؟");
        assert_eq!(play.step(200), Next::Enter);
    }

    #[test]
    fn a_picture_needs_no_words() {
        let mut play = with_pictures("  ", "", &["/a.png"]);
        play.step(0);
        taken(&mut play, 1);
        assert_eq!(play.step(30), Next::Wait);
        assert_eq!(play.step(200), Next::Enter);
        assert!(message(" ", &[], play.now).is_none());
        assert_eq!(seen("old [Image #12]").holds(""), Some(true));
        assert_eq!(seen("old").holds(""), Some(false));
    }

    #[test]
    fn a_picture_that_is_not_taken_stops_the_message() {
        let mut play = with_pictures("نص", "", &["/a.png"]);
        play.step(0);
        assert_eq!(play.step(11_000), Next::Stop(Why::NoPicture));
        // Behind other text it is for the person to send.
        let mut play = with_pictures("", "قديم", &["/a.png"]);
        let first = play.step(0);
        assert!(matches!(&first, Next::Type(text) if text.starts_with("\n\u{1b}[200~")));
        taken(&mut play, 7);
        assert_eq!(play.step(30), Next::Wait);
        assert_eq!(play.step(200), Next::Stop(Why::HeldText));
    }

    #[test]
    fn it_stops_when_something_is_not_as_expected() {
        let mut play = Play::new("مرحبا بك", "");
        play.step(0);
        play.held.clear();
        assert_eq!(play.step(1900), Next::Wait);
        assert_eq!(play.step(200), Next::Stop(Why::NotShown));

        let mut play = Play::new("مرحبا بك", "");
        while !matches!(play.step(30), Next::Wait) {}
        play.held = "something else".into();
        assert_eq!(play.step(200), Next::Wait);
        assert_eq!(play.step(2000), Next::Stop(Why::StateChanged));

        let mut play = Play::new("مرحبا بك", "");
        play.step(0);
        let now = play.now + Duration::from_millis(100);
        let next = play.message.go_on(&missing(), now);
        assert_eq!(next, Next::Wait);
        let next = play.message.go_on(&missing(), now + LONGEST);
        assert_eq!(next, Next::Stop(Why::StateChanged));

        // Nothing is typed where no box is.
        let mut message = message("x", &[], now).expect("a message");
        assert_eq!(message.go_on(&missing(), now), Next::Wait);
        let next = message.go_on(&missing(), now + LONGEST);
        assert_eq!(next, Next::Stop(Why::NotShown));
    }

    #[test]
    fn behind_other_text_it_is_not_sent() {
        let mut play = Play::new("ثانيًا", "أولًا");
        assert_eq!(play.step(0), Next::Type("\nث".into()));
        assert_eq!(play.step(30), Next::Type("انيًا".into()));
        assert_eq!(play.step(30), Next::Wait);
        assert_eq!(play.step(200), Next::Stop(Why::HeldText));
    }
}
