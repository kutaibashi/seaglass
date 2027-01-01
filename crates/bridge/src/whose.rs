//! Finds out which conversation runs in Codex and Antigravity. Claude Code writes that
//! down, the others don't.
//!
//! Antigravity holds a file of the conversation that is in front. Codex leaves its
//! conversations to a server for all its windows. But it says that it begins to work
//! at the moment at which the conversation notes that a turn begins, and its title is
//! that of the conversation. What is not certain is not known.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistants::{Assistant, Told, told_by};
use talks::{By, Name, first_asked, in_front, read_from, saved, titles, turns};

use crate::desk::plain;

/// So far apart, in milliseconds, the two moments are at most. Antigravity notes only
/// whole seconds.
const ABOUT: i64 = 1000;
const ABOUT_A_SECOND: i64 = 2000;
/// One that is nearer by so much is the right one.
const CLEARLY: i64 = 250;
/// The turn may be noted a moment later. Until then, only one that is so near counts.
const SOON: Duration = Duration::from_millis(1500);
/// Whatever has not noted the turn by then won't do so any more.
const LONGEST: Duration = Duration::from_secs(10);
/// Between what a conversation is about and where it is, in the title of Codex.
const BETWEEN: &str = " | ";
/// Behind what Codex has cut off in its title.
const CUT: &str = "...";

/// An AI that runs in a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Runs {
    pub(crate) process: u32,
    pub(crate) assistant: Assistant,
    /// Where it keeps its things.
    pub(crate) home: PathBuf,
    /// Where it was started.
    pub(crate) folder: Option<PathBuf>,
    /// The conversation it was started with.
    pub(crate) told: Option<String>,
    /// The one that was known when the window was there the last time.
    pub(crate) before: Option<String>,
    /// When it last began to work.
    pub(crate) worked: Option<SystemTime>,
    /// What its conversation is about, as it says itself.
    pub(crate) title: String,
}

/// What is known about one of them.
#[derive(Debug)]
struct Held {
    name: Option<Name>,
    /// When it began to work on what the conversation was found by.
    worked: Option<SystemTime>,
    /// Since when one is looked for that began then.
    looks: Option<(SystemTime, Instant)>,
    /// The title that was compared last.
    title: String,
    /// The last turn before a title that names no conversation.
    turn_before: Option<SystemTime>,
    /// Its titles name conversations.
    fits: bool,
    /// What stands behind the title of a conversation.
    place: String,
    /// It has held a file that names one.
    holds: bool,
}

/// Follows them, each by its process.
#[derive(Debug, Default)]
pub(crate) struct Whose {
    known: HashMap<u32, Held>,
}

impl Whose {
    /// The conversations that run in them now, or nothing where that is not certain.
    /// `open` tells which files a process holds.
    pub(crate) fn look(
        &mut self,
        runs: &[Runs],
        open: impl Fn(u32) -> Vec<PathBuf>,
        now: Instant,
    ) -> HashMap<u32, Option<Name>> {
        let is_there = |process: &u32| runs.iter().any(|one| one.process == *process);
        self.known.retain(|process, _| is_there(process));
        let mut found = HashMap::new();
        for one in runs {
            let held = self.known.entry(one.process).or_insert_with(|| {
                let mut named = [&one.told, &one.before].into_iter().flatten();
                Held {
                    name: named.find_map(|id| named_here(one, id)),
                    worked: None,
                    looks: None,
                    title: String::new(),
                    turn_before: None,
                    fits: false,
                    place: String::new(),
                    holds: false,
                }
            });
            held.look(one, &open, now);
            found.insert(one.process, held.name.clone());
        }
        found
    }
}

fn named_here(one: &Runs, id: &str) -> Option<Name> {
    Name::new(one.assistant, one.home.clone(), id).filter(|name| name.file().is_some())
}

impl Held {
    fn look(&mut self, one: &Runs, open: impl Fn(u32) -> Vec<PathBuf>, now: Instant) {
        let front = in_front(one.assistant, &open(one.process));
        self.holds |= front.is_some();
        if self.holds {
            // It is under the folder that was told, which may be a link.
            self.name = front.and_then(|(_, id)| Name::new(one.assistant, one.home.clone(), &id));
            return;
        }
        if let Some(at) = one.worked.filter(|at| self.worked != Some(*at)) {
            let since = match self.looks {
                Some((known, since)) if known == at => since,
                _ => now,
            };
            self.looks = Some((at, since));
            let waited = now.duration_since(since);
            let name = began_at(one, at, self.name.as_ref(), waited > SOON);
            if name.is_some() || waited > LONGEST {
                self.name = name;
                self.worked = Some(at);
                self.looks = None;
                // A new one has no name yet when it is asked for the first time.
                let is_new =
                    self.title == one.title && self.names_none(one) && self.turn_before != Some(at);
                if !is_new {
                    // It is compared with this one.
                    self.title.clear();
                }
            }
        }
        if one.title != self.title {
            self.title.clone_from(&one.title);
            self.compare(one);
        }
    }

    /// Whether the title says that the conversation has no name. That of Codex has
    /// only the place then.
    fn names_none(&self, one: &Runs) -> bool {
        match one.assistant {
            Assistant::Codex => one.title == self.place && !self.place.is_empty(),
            _ => one.title.trim().is_empty(),
        }
    }

    /// What the title says about the conversation. People can choose what stands in
    /// it, so it counts only once it has named one.
    fn compare(&mut self, one: &Runs) {
        if self.names_none(one) {
            self.turn_before = one.worked;
            if self.fits {
                // Another one begins.
                self.name = None;
            }
            return;
        }
        let title = match one.assistant {
            // Then something else stands in front of the name.
            Assistant::Codex if told_by(&one.title) == Told::Asks => return,
            Assistant::Codex => match one.title.rsplit_once(BETWEEN) {
                Some((title, place)) => {
                    place.clone_into(&mut self.place);
                    title.trim()
                }
                None => return,
            },
            _ => one.title.trim(),
        };
        if one.assistant != Assistant::Codex {
            // It finds its titles itself, and they change.
            self.fits = true;
            return;
        }
        let all = titles(one.assistant, &one.home);
        if let Some(name) = &self.name {
            let is_its = all
                .get(&name.id)
                .is_some_and(|known| is_shown(known, title));
            let asked = name.file().and_then(|file| first_asked(name, &file).ok()?);
            if is_its
                || asked
                    .as_ref()
                    .is_some_and(|asked| begins_with(asked, title))
            {
                self.fits = true;
                return;
            }
            if asked.is_none() {
                // The title is there before the question is. It is compared again.
                self.title.clear();
                return;
            }
        }
        let mut others = all.iter().filter(|(_, known)| is_shown(known, title));
        let other = others.next().filter(|_| others.next().is_none());
        match other.and_then(|(id, _)| named_here(one, id)) {
            Some(other) => {
                self.name = Some(other);
                self.fits = true;
            }
            None if self.fits => self.name = None,
            None => {}
        }
    }
}

/// The title of Codex without the signs before it: one turns while it works, and one
/// stands there while it listens.
pub(crate) fn without_signs(title: &str) -> &str {
    title.trim_start_matches(|sign: char| {
        sign.is_whitespace() || sign == '●' || ('\u{2800}'..='\u{28ff}').contains(&sign)
    })
}

/// Whether a title is the name of a conversation, or its beginning where that is long.
fn is_shown(name: &str, title: &str) -> bool {
    let even = |text: &str| {
        let words = plain(text, usize::MAX);
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let (name, title) = (even(name), even(title));
    let begins = |begin: &str| !begin.is_empty() && name.starts_with(begin);
    name == title || title.strip_suffix(CUT).is_some_and(begins)
}

/// Until it has found a title, a program shows the beginning of the first question.
fn begins_with(asked: &str, title: &str) -> bool {
    let only = |text: &str| {
        let letters = text.chars().filter(|sign| sign.is_alphanumeric());
        letters.collect::<String>()
    };
    let title = only(title);
    !title.is_empty() && only(asked).starts_with(&title)
}

/// The conversation in which a turn began at some moment. `known` is the one from
/// before. Unless the turn is noted by now, as `is_noted` says, one that began clearly
/// at another time is not it.
fn began_at(one: &Runs, at: SystemTime, known: Option<&Name>, is_noted: bool) -> Option<Name> {
    let at = at.duration_since(UNIX_EPOCH).ok()?.as_millis();
    let at = i64::try_from(at).ok()?;
    let about = match one.assistant {
        Assistant::Codex => ABOUT,
        _ => ABOUT_A_SECOND,
    };
    let recent = saved(one.assistant, &one.home).into_iter();
    let recent = recent.filter(|(_, saved)| saved.changed * 1000 >= at - 2 * about);
    let mut found: Vec<_> = recent
        .filter_map(|(name, saved)| {
            let turns = turns(&name, &saved.file, at - about).ok()?.into_iter();
            let apart = turns.map(|turn| (turn - at).abs()).min()?;
            (apart <= about).then_some((apart, name, saved.file))
        })
        .collect();
    found.sort_unstable();
    let found = found.into_iter().map(|(apart, name, file)| {
        let beginning = read_from(&name, &file, 0, 1).unwrap_or_default();
        (apart, name, beginning)
    });
    // One that was called is hardly what the person talks to, but it can be.
    let (mut found, called): (Vec<_>, Vec<_>) = found.partition(|(_, name, beginning)| {
        known == Some(name) || !matches!(beginning.by, By::Program | By::Itself)
    });
    if is_noted && found.is_empty() {
        found = called;
    }
    let nearest = found.first()?.0;
    let is_near = nearest < CLEARLY && one.assistant == Assistant::Codex;
    if !is_noted && !is_near {
        return None;
    }
    found.retain(|(apart, ..)| apart - nearest < CLEARLY);
    if let [(_, name, _)] = &*found {
        return Some(name.clone());
    }
    // Several began at the same time.
    let found: Vec<_> = { found.into_iter() }
        .map(|(_, name, beginning)| (name, beginning))
        .collect();
    let mut here = found
        .iter()
        .filter(|(_, beginning)| beginning.folder.is_some() && beginning.folder == one.folder);
    match (here.next(), here.next()) {
        (Some((name, _)), None) => Some(name.clone()),
        _ => match &*found {
            [(name, _)] => Some(name.clone()),
            _ => { found.into_iter() }
                .map(|(name, _)| name)
                .find(|name| known == Some(name)),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tempfile::TempDir;

    use super::*;

    /// 10 o'clock on the first day of 2027, in milliseconds.
    const BEGIN: i64 = 1_798_797_600_000;

    fn at(after: i64) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(u64::try_from(BEGIN + after).expect("a time"))
    }

    fn id(number: u32) -> String {
        format!("0199c001-0000-7000-8000-{number:012}")
    }

    /// A home of one of them, and what runs there.
    struct Room {
        home: TempDir,
        assistant: Assistant,
        whose: Whose,
        runs: Vec<Runs>,
        open: HashMap<u32, Vec<PathBuf>>,
        now: Instant,
    }

    impl Room {
        fn new(assistant: Assistant, many: u32) -> Self {
            let home = tempfile::tempdir().expect("a folder");
            let runs = (1..=many).map(|process| Runs {
                process,
                assistant,
                home: home.path().into(),
                folder: Some("/home/me/site".into()),
                told: None,
                before: None,
                worked: None,
                title: String::new(),
            });
            Self {
                assistant,
                whose: Whose::default(),
                runs: runs.collect(),
                open: HashMap::new(),
                now: Instant::now(),
                home,
            }
        }

        /// A conversation with a turn at each of these times, in milliseconds.
        fn writes(&self, number: u32, folder: &str, source: &str, turns: &[i64]) {
            let time = |after: i64| {
                let (second, part) = (after.div_euclid(1000), after.rem_euclid(1000));
                format!(
                    "2027-01-01T10:{:02}:{:02}.{part:03}Z",
                    second / 60,
                    second % 60
                )
            };
            let (file, mut text) = if self.assistant == Assistant::Codex {
                let meta = format!(
                    r#"{{"timestamp":"{}","type":"session_meta","payload":{{"cwd":"{folder}","source":"{source}","originator":"codex-tui"}}}}"#,
                    time(0)
                );
                let name = format!("rollout-2027-01-01T13-00-00-{}.jsonl", id(number));
                (
                    self.home.path().join("sessions/2027/01/01").join(name),
                    vec![meta],
                )
            } else {
                let logs = self.home.path().join("brain").join(id(number));
                let file = logs.join(".system_generated/logs/transcript_full.jsonl");
                (file, vec![])
            };
            for turn in turns {
                let time = time(*turn);
                if self.assistant == Assistant::Codex {
                    text.push(format!(
                        r#"{{"timestamp":"{time}","type":"event_msg","payload":{{"type":"task_started"}}}}"#
                    ));
                    text.push(format!(
                        r#"{{"timestamp":"{time}","type":"event_msg","payload":{{"type":"item_completed","item":{{"type":"UserMessage","content":[{{"type":"text","text":"Question {number}, and more\\nof it"}}]}}}}}}"#
                    ));
                } else {
                    let second = &time[..19];
                    text.push(format!(
                        r#"{{"type":"USER_INPUT","status":"DONE","created_at":"{second}Z","content":"Question {number}"}}"#
                    ));
                }
            }
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
            std::fs::write(file, text.join("\n") + "\n").expect("written");
        }

        fn names(&self, all: &[(u32, &str)]) {
            let line = |(number, title): &(u32, &str)| {
                format!(r#"{{"id":"{}","thread_name":"{title}"}}"#, id(*number))
            };
            let lines: Vec<_> = all.iter().map(line).collect();
            let file = self.home.path().join("session_index.jsonl");
            std::fs::write(file, lines.join("\n")).expect("written");
        }

        fn works(&mut self, process: usize, after: i64) {
            self.runs[process - 1].worked = Some(at(after));
        }

        fn titled(&mut self, title: &str) -> Option<u32> {
            title.clone_into(&mut self.runs[0].title);
            self.one()
        }

        /// The number of the conversation in each of them.
        fn look(&mut self) -> Vec<Option<u32>> {
            self.now += Duration::from_secs(2);
            let open = |process| self.open.get(&process).cloned().unwrap_or_default();
            let found = self.whose.look(&self.runs, open, self.now);
            let number = |one: &Runs| {
                let name = found.get(&one.process)?.as_ref()?;
                assert_eq!(name.home, self.home.path());
                name.id[24..].parse().ok()
            };
            self.runs.iter().map(number).collect()
        }

        fn one(&mut self) -> Option<u32> {
            self.look()[0]
        }
    }

    const SITE: &str = "/home/me/site";

    #[test]
    fn the_one_whose_turn_began_when_it_began_to_work() {
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[0, 60_000]);
        room.writes(2, SITE, "vscode", &[30_000]);
        assert_eq!(room.one(), None);
        room.works(1, 30_013);
        assert_eq!(room.one(), Some(2));
        room.works(1, 60_009);
        assert_eq!(room.one(), Some(1));
        // While it goes on in it, it stays, whatever others do.
        room.writes(3, SITE, "vscode", &[60_500]);
        assert_eq!(room.one(), Some(1));
    }

    #[test]
    fn two_that_are_asked_within_a_second_are_told_apart() {
        let mut room = Room::new(Assistant::Codex, 2);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.writes(2, SITE, "vscode", &[1_400]);
        room.works(1, 1_412);
        room.works(2, 1_013);
        assert_eq!(room.look(), [Some(2), Some(1)]);
    }

    #[test]
    fn at_the_same_moment_the_folder_decides_or_nobody_knows() {
        let mut room = Room::new(Assistant::Codex, 2);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.writes(2, "/home/me/shop", "vscode", &[1_100]);
        room.runs[1].folder = Some("/home/me/shop".into());
        room.works(1, 1_110);
        room.works(2, 1_110);
        assert_eq!(room.look(), [Some(1), Some(2)]);
        // Both in one folder.
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000, 90_100]);
        room.writes(2, SITE, "vscode", &[1_100]);
        room.works(1, 1_110);
        assert_eq!(room.one(), None);
        // The one it had before is more likely than another one.
        room.works(1, 90_110);
        assert_eq!(room.one(), Some(1));
        room.writes(3, SITE, "vscode", &[120_000]);
        room.writes(1, SITE, "vscode", &[1_000, 90_100, 120_050]);
        room.works(1, 120_060);
        assert_eq!(room.one(), Some(1));
    }

    #[test]
    fn a_call_at_the_same_moment_is_not_the_persons() {
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.writes(2, SITE, "exec", &[1_020]);
        room.works(1, 1_015);
        assert_eq!(room.one(), Some(1));
        // One can go on with a call, too.
        room.writes(2, SITE, "exec", &[1_020, 50_000]);
        room.works(1, 50_010);
        assert_eq!(room.one(), Some(1));
        assert_eq!(room.one(), Some(2));
    }

    #[test]
    fn one_from_a_moment_ago_is_not_taken_before_the_right_one_is_there() {
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000]);
        // It says so before its record does.
        room.works(1, 1_600);
        assert_eq!(room.one(), None);
        room.writes(2, SITE, "vscode", &[1_610]);
        assert_eq!(room.one(), Some(2));
    }

    #[test]
    fn a_record_that_is_late_is_waited_for_but_not_forever() {
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.works(1, 1_010);
        assert_eq!(room.one(), Some(1));
        room.works(1, 40_000);
        // What was known holds for now.
        assert_eq!(room.one(), Some(1));
        room.writes(2, SITE, "vscode", &[39_990]);
        assert_eq!(room.one(), Some(2));
        room.works(1, 80_000);
        let last: Vec<_> = (0..8).map(|_| room.one()).collect();
        assert_eq!((last[0], last[7]), (Some(2), None));
    }

    #[test]
    fn a_title_that_comes_before_the_question_is_compared_later() {
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.works(1, 1_010);
        assert_eq!(room.titled("Question 1 | site"), Some(1));
        room.writes(2, SITE, "vscode", &[20_000]);
        // As far as it is written by then.
        let file = room.home.path().join(format!(
            "sessions/2027/01/01/rollout-2027-01-01T13-00-00-{}.jsonl",
            id(2)
        ));
        let whole = std::fs::read_to_string(&file).expect("read");
        let half: Vec<_> = whole.lines().take(2).collect();
        std::fs::write(&file, half.join("\n") + "\n").expect("written");
        room.works(1, 20_010);
        assert_eq!(room.titled("Question 2 | site"), Some(2));
        std::fs::write(&file, whole).expect("written");
        assert_eq!(room.one(), Some(2));
        // Now it counts that it is the title of another one.
        room.names(&[(1, "Count to one")]);
        assert_eq!(room.titled("Count to one | site"), Some(1));
    }

    #[test]
    fn a_new_conversation_is_told_by_the_title() {
        let mut room = Room::new(Assistant::Codex, 1);
        assert_eq!(room.titled("site"), None);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.works(1, 1_010);
        assert_eq!(room.titled("Question 1, and more… | site"), Some(1));
        room.names(&[(1, "Count to one")]);
        assert_eq!(room.titled("Count to one | site"), Some(1));
        // `/new`
        assert_eq!(room.titled("site"), None);
        room.writes(2, SITE, "vscode", &[20_000]);
        room.works(1, 20_010);
        assert_eq!(room.titled("Question 2 | site"), Some(2));
    }

    #[test]
    fn one_that_is_chosen_from_the_list_is_told_by_the_title() {
        let mut room = Room::new(Assistant::Codex, 1);
        for (number, turn) in [(1, 1_000), (2, 20_000), (3, 40_000), (4, 50_000)] {
            room.writes(number, SITE, "vscode", &[turn]);
        }
        room.names(&[(1, "One"), (2, "Two"), (3, "Same"), (4, "Same")]);
        // It was chosen before anything was said.
        assert_eq!(room.titled("Two | site"), Some(2));
        assert_eq!(room.titled("One | site"), Some(1));
        // Two have this name.
        assert_eq!(room.titled("Same | site"), None);
        room.works(1, 1_010);
        assert_eq!(room.titled("One | site"), Some(1));
        // Another name is given to it, and then one without a name is chosen.
        room.names(&[(1, "First"), (2, "Two")]);
        assert_eq!(room.titled("First | site"), Some(1));
        assert_eq!(room.titled("Question 3 | site"), None);
    }

    #[test]
    fn the_signs_of_codex_are_no_part_of_its_title() {
        for title in ["site", "⠋ site", "⠹  site", "● site", "● ⠋ site"] {
            assert_eq!(without_signs(title), "site");
        }
        let asks = "[ ! ] Action Required | site";
        assert_eq!(without_signs(asks), asks);
    }

    #[test]
    fn a_new_one_is_known_before_it_has_a_name() {
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.works(1, 1_010);
        assert_eq!(room.titled("Question 1 | site"), Some(1));
        assert_eq!(room.titled("site"), None);
        room.writes(2, SITE, "vscode", &[60_000]);
        room.works(1, 60_010);
        for _ in 0..2 {
            assert_eq!(room.one(), Some(2));
        }
        assert_eq!(room.titled("Question 2 | site"), Some(2));
        // A turn from before the next one is noted only when that has begun.
        room.works(1, 90_010);
        assert_eq!(room.one(), Some(2));
        assert_eq!(room.titled("site"), None);
        room.writes(2, SITE, "vscode", &[60_000, 90_000]);
        assert_eq!(room.one(), None);
    }

    #[test]
    fn while_it_asks_its_title_names_no_other_one() {
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.works(1, 1_010);
        assert_eq!(room.titled("Question 1 | site"), Some(1));
        for title in [
            "[ ! ] Action Required | Question 1 | site",
            "[ . ] Action Required | Question 1 | site",
            "[ ! ] Action Required | site",
            "[ . ] Action Required",
        ] {
            assert_eq!(room.titled(title), Some(1), "{title}");
        }
        assert_eq!(room.titled("Question 1 | site"), Some(1));
    }

    #[test]
    fn a_long_name_is_known_though_the_title_has_only_its_beginning() {
        let long = "The gate behind the old garden shed and everything else that is broken";
        let shown = format!("{}... | site", &long[..45]);
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.writes(2, SITE, "vscode", &[2_000]);
        room.names(&[(1, long), (2, "  Another\u{200f}   one ")]);
        room.works(1, 1_010);
        assert_eq!(room.titled(&shown), Some(1));
        // It is found by it, too.
        assert_eq!(room.titled("Another one | site"), Some(2));
        assert_eq!(room.titled(&shown), Some(1));
        // Two begin like this.
        room.names(&[(1, long), (2, &format!("{long} here"))]);
        let mut other = Room::new(Assistant::Codex, 1);
        std::mem::swap(&mut other.home, &mut room.home);
        other.runs[0].home = other.home.path().into();
        assert_eq!(other.titled(&shown), None);
    }

    #[test]
    fn titles_in_another_form_change_nothing() {
        let mut room = Room::new(Assistant::Codex, 1);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.works(1, 1_010);
        for title in ["site", "Ready | site", "gpt | site", "", "site", "codex"] {
            assert_eq!(room.titled(title), Some(1), "{title}");
        }
    }

    #[test]
    fn the_one_it_was_started_with_is_known_at_once() {
        let mut room = Room::new(Assistant::Codex, 3);
        room.writes(1, SITE, "vscode", &[1_000]);
        room.writes(2, SITE, "vscode", &[2_000]);
        room.runs[0].told = Some(id(1));
        room.runs[1].before = Some(id(2));
        // There is no such conversation.
        room.runs[2].told = Some(id(3));
        assert_eq!(room.look(), [Some(1), Some(2), None]);
        // Another program in that session knows nothing of it.
        room.runs[0].process = 9;
        room.runs[0].told = None;
        assert_eq!(room.look(), [None, Some(2), None]);
    }

    #[test]
    fn what_antigravity_holds_names_the_one_in_front() {
        let mut room = Room::new(Assistant::Antigravity, 1);
        room.writes(1, SITE, "", &[1_000]);
        let holds = |room: &mut Room, file: String| {
            let file = Path::new("/elsewhere").join(file);
            room.open.entry(1).or_default().push(file);
        };
        assert_eq!(room.one(), None);
        holds(&mut room, format!("conversations/{}.db", id(1)));
        holds(&mut room, format!("presence/{}.lock", id(1)));
        room.works(1, 90_000);
        assert_eq!(room.one(), Some(1));
        // `/clear`: the old one is still open, but not in front.
        room.open.get_mut(&1).expect("files").pop();
        room.works(1, 1_200);
        assert_eq!(room.one(), None);
        holds(&mut room, format!("presence/{}.lock", id(2)));
        assert_eq!(room.one(), Some(2));
    }

    #[test]
    fn where_it_tells_no_files_antigravity_is_known_by_its_turns() {
        let mut room = Room::new(Assistant::Antigravity, 1);
        room.writes(1, SITE, "", &[1_000, 30_000]);
        room.writes(2, SITE, "", &[60_000]);
        room.works(1, 30_900);
        // It writes down only seconds, so what comes a moment later is waited for.
        assert_eq!(room.look(), [None]);
        assert_eq!(room.one(), Some(1));
        assert_eq!(room.titled("Count to one"), Some(1));
        assert_eq!(room.titled("Count again"), Some(1));
        // `/clear`
        assert_eq!(room.titled(""), None);
        room.works(1, 60_003);
        assert_eq!(room.look(), [None]);
        assert_eq!(room.one(), Some(2));
    }
}
