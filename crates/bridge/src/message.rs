//! Types a long message into the box of Claude Code, the way a person would.
//!
//! Before each piece it looks whether the one before has arrived, and it only
//! presses Enter when the box still ends with the message. So the message can
//! never answer a question that came up meanwhile.

use std::time::{Duration, Instant};

use arabic::letters::is_mark;
use term::Shown;

/// Letters typed at once. Claude Code takes much more for something pasted.
const PIECE: usize = 60;
/// How long a piece may take to appear.
const LONGEST: Duration = Duration::from_secs(2);
/// How long Claude Code may take to read a picture and make it smaller.
const LONGEST_PICTURE: Duration = Duration::from_secs(10);
/// Between the last letter and Enter.
const PAUSE: Duration = Duration::from_millis(150);
/// So many letters at the end tell one text from another.
const TAIL: usize = 8;

/// Why a message was not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// Claude is busy or asks something.
    StateChanged,
    /// The letters did not appear in its box.
    NotShown,
    /// A picture did not become one there.
    NoPicture,
    /// The box held something before. The message stands behind it.
    HeldText,
    /// Claude Code is gone.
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

/// The box of Claude Code, as far as it can be seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InputBox {
    /// There is none, or a question stands in its place.
    Missing,
    Empty,
    /// Its letters, without blanks, signs and vowel marks.
    Holds(String),
}

impl InputBox {
    /// Its sign stands right below a line across the window. Options to choose
    /// from have the same sign, but no line above it.
    pub(crate) fn find(shown: &Shown) -> Self {
        let is_line = |row: &str| row.starts_with('─');
        if !shown.cursor {
            return Self::Missing;
        }
        let mut rows = Vec::new();
        let mut above = shown.rows.iter().rev();
        while let Some(row) = above.next() {
            if let Some(first) = row.strip_prefix('❯') {
                if !above.next().is_some_and(|row| is_line(row)) {
                    return Self::Missing;
                }
                rows.push(first);
                break;
            }
            if is_line(row) && row.contains('↑') && !rows.is_empty() {
                break;
            }
            if !(row.trim().is_empty() || row.starts_with("  ")) {
                return Self::Missing;
            }
            rows.push(row);
        }
        rows.reverse();
        let text = rows.concat() + &shown.after;
        if rows.is_empty() {
            Self::Missing
        } else if rows.len() == 1 && text.trim().is_empty() {
            Self::Empty
        } else {
            Self::Holds(letters(&text))
        }
    }

    fn ends_with(&self, tail: &str) -> bool {
        matches!(self, Self::Holds(text) if text.ends_with(tail))
    }

    /// Whether a message stands in it, up to its end. `None` when there is no
    /// box to see.
    pub(crate) fn holds(&self, message: &str) -> Option<bool> {
        let tail = end_of(&letters(&cleaned(message)));
        // Without a word, it was pictures only.
        let there = || match tail.as_str() {
            "" => self.picture().is_some(),
            tail => self.ends_with(tail),
        };
        (*self != Self::Missing).then(there)
    }

    /// The picture at its end, as Claude Code writes it: "[Image #1]".
    fn picture(&self) -> Option<&str> {
        let Self::Holds(text) = self else {
            return None;
        };
        let name = text.trim_end_matches(|letter: char| letter.is_ascii_digit());
        let from = name.strip_suffix(PICTURE)?.len();
        (name.len() < text.len()).then(|| &text[from..])
    }
}

/// What Claude Code calls a picture in its box, without signs.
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

/// One message on its way.
pub(crate) struct Message {
    /// The files of pictures that still have to go there, the last one first.
    pictures: Vec<String>,
    /// How the last picture before was called, while one is on its way.
    pasted: Option<String>,
    pieces: Vec<String>,
    /// So many were typed.
    typed: usize,
    /// The last letters of what was typed.
    tail: String,
    /// When they were seen in the box the last time.
    since: Instant,
    /// Everything was typed.
    whole: bool,
    /// Since when all of it stands there.
    settled: Option<Instant>,
    /// The box was not empty before.
    behind: bool,
}

impl Message {
    /// `None` when there is nothing to send.
    #[cfg(test)]
    pub(crate) fn new(text: &str, now: Instant) -> Option<Self> {
        Self::with_pictures(text, Vec::new(), now)
    }

    /// The same with pictures, which go before the text.
    pub(crate) fn with_pictures(
        text: &str,
        mut pictures: Vec<String>,
        now: Instant,
    ) -> Option<Self> {
        let text = cleaned(text);
        // A path with a control sign could end the paste.
        pictures.retain(|path| !path.contains(char::is_control));
        pictures.reverse();
        (!text.is_empty() || !pictures.is_empty()).then(|| Self {
            pieces: if text.is_empty() {
                Vec::new()
            } else {
                pieces(&text)
            },
            pictures,
            pasted: None,
            typed: 0,
            tail: String::new(),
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

    /// Goes on, as far as the box allows. While Claude is at rest only.
    pub(crate) fn step(&mut self, place: &InputBox, now: Instant) -> Next {
        let waited = now.saturating_duration_since(self.since);
        if self.whole {
            if !place.ends_with(&self.tail) {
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
            match place.picture() {
                Some(name) if name != before => self.tail = name.to_owned(),
                _ if waited < LONGEST_PICTURE => return Next::Wait,
                _ => return Next::Stop(Why::NoPicture),
            }
            self.pasted = None;
            self.since = now;
        }
        let arrived = match self.typed {
            0 if self.tail.is_empty() => *place != InputBox::Missing,
            _ => place.ends_with(&self.tail),
        };
        if !arrived {
            return match place {
                _ if waited < LONGEST => Next::Wait,
                InputBox::Missing if self.typed > 0 => Next::Stop(Why::StateChanged),
                _ => Next::Stop(Why::NotShown),
            };
        }
        self.since = now;
        let first = self.typed == 0 && self.tail.is_empty();
        self.behind |= first && *place != InputBox::Empty;
        let line = if first && self.behind { "\n" } else { "" };
        if let Some(path) = self.pictures.pop() {
            self.pasted = Some(place.picture().unwrap_or_default().to_owned());
            return Next::Type(format!("{line}\u{1b}[200~{path}\u{1b}[201~"));
        }
        let Some(piece) = self.pieces.get(self.typed) else {
            self.whole = true;
            self.settled = Some(now);
            return Next::Wait;
        };
        self.tail = end_of(&(std::mem::take(&mut self.tail) + &letters(piece)));
        self.typed += 1;
        Next::Type(format!("{line}{piece}"))
    }
}

/// The text without anything that would do something in the box.
fn cleaned(text: &str) -> String {
    let text: String = (text.replace("\r\n", "\n").replace('\r', "\n"))
        .replace('\t', "    ")
        .chars()
        .filter(|letter| *letter == '\n' || !letter.is_control())
        .collect();
    let text = text.trim_end().trim_start_matches('\n');
    let mut clean = String::with_capacity(text.len() + 2);
    // At the start, these change what the box does.
    if text.starts_with(['!', '#', '?', '&']) {
        clean.push(' ');
    }
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            clean.push('\n');
        }
        clean += line;
        // The list of files behind a name would take the next key.
        if line
            .split(' ')
            .next_back()
            .is_some_and(|word| word.starts_with('@'))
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
        seen |= !letter.is_whitespace();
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
            assert_eq!(cleaned(text), expected, "{text:?}");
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
        let find = |rows: &[&str], after: &str| InputBox::find(&shown(rows, after));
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
        assert_eq!(InputBox::find(&hidden), InputBox::Missing);
        assert_eq!(InputBox::find(&Shown::default()), InputBox::Missing);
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
            assert_eq!(pieces(&cleaned(text))[0], first, "{text:?}");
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
                message: Message::new(text, now).expect("a message"),
                now,
                held: held.to_owned(),
            }
        }
        fn step(&mut self, after: u64) -> Next {
            self.now += Duration::from_millis(after);
            let place = match letters(&self.held) {
                _ if self.held.trim().is_empty() => InputBox::Empty,
                held => InputBox::Holds(held),
            };
            let next = self.message.step(&place, self.now);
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
        let pictures = pictures.iter().map(|path| (*path).to_owned()).collect();
        play.message = Message::with_pictures(text, pictures, play.now).expect("a message");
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
        assert!(Message::with_pictures(" ", Vec::new(), play.now).is_none());
        let place = InputBox::Holds("oldImage12".into());
        assert_eq!(place.holds(""), Some(true));
        assert_eq!(InputBox::Holds("old".into()).holds(""), Some(false));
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
        let next = play.message.step(&InputBox::Missing, now);
        assert_eq!(next, Next::Wait);
        let next = play.message.step(&InputBox::Missing, now + LONGEST);
        assert_eq!(next, Next::Stop(Why::StateChanged));

        // Nothing is typed where no box is.
        let mut message = Message::new("x", now).expect("a message");
        assert_eq!(message.step(&InputBox::Missing, now), Next::Wait);
        let next = message.step(&InputBox::Missing, now + LONGEST);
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
