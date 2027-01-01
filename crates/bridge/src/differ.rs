//! Looks what changed in the files of a project, on a thread of its own.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistants::Assistant;
use changes::code::{Token, tokens};
use changes::{Against, Change, Changes, Kind, Line, Mark, Problem, changes, numbers};
use talks::Name;

use crate::called::name_of;
use crate::ffi::{
    ChangeData, ChangeKind, ChangesData, ChangesState, LineData, LineKind, TalkName, TokenData,
    TokenKind,
};
use crate::post::{Receiver, Sender, post};

#[derive(PartialEq, Eq)]
enum Since {
    Commit,
    Talk(Name),
    /// A conversation that can't be found.
    Nothing,
}

#[derive(PartialEq, Eq)]
struct Wish {
    turn: u32,
    folder: PathBuf,
    since: Since,
    /// How many lines there are, and not which.
    only_numbers: bool,
}

/// Looks for the window, as long as it is there.
pub(crate) struct Differ {
    wishes: mpsc::Sender<Wish>,
    answers: Receiver<ChangesData>,
}

pub(crate) fn open_differ() -> std::io::Result<Box<Differ>> {
    let (sender, answers) = post()?;
    let (wishes, wished) = mpsc::channel();
    std::thread::Builder::new()
        .name("differ".into())
        .spawn(move || work(&wished, &sender))?;
    Ok(Box::new(Differ { wishes, answers }))
}

fn work(wished: &mpsc::Receiver<Wish>, answers: &Sender<ChangesData>) {
    let mut last: Option<(Wish, ChangesData)> = None;
    let mut rests_until = Instant::now();
    while let Ok(wish) = wished.recv() {
        // Only the newest wish counts.
        let wish = wished.try_iter().last().unwrap_or(wish);
        let same = last.as_ref().filter(|(before, _)| *before == wish);
        if same.is_some() && Instant::now() < rests_until {
            continue;
        }
        let begin = Instant::now();
        let answer = answer(&wish);
        // A large project must not keep the computer busy.
        rests_until = Instant::now() + (begin.elapsed() * 9).min(Duration::from_secs(60));
        if same.is_some_and(|(_, before)| *before == answer) {
            continue;
        }
        answers.send(answer.clone());
        last = Some((wish, answer));
    }
}

fn answer(wish: &Wish) -> ChangesData {
    let mut answer = ChangesData {
        fresh: true,
        turn: wish.turn,
        ..ChangesData::default()
    };
    let against = match &wish.since {
        Since::Commit => Some(Against::Commit),
        Since::Talk(name) => beginning(name).map(Against::Then),
        Since::Nothing => None,
    };
    let Some(against) = against else {
        answer.state = ChangesState::NoTalk;
        return answer;
    };
    let found = if wish.only_numbers {
        numbers(&wish.folder)
    } else {
        changes(&wish.folder, against)
    };
    match found {
        Ok(Changes { root, files, cut }) => {
            answer.root = root.to_string_lossy().into_owned();
            answer.files = files.into_iter().map(data).collect();
            answer.cut = cut;
        }
        Err(problem) => {
            answer.state = match problem {
                Problem::NoGit => ChangesState::NoGit,
                Problem::NotKept => ChangesState::NotKept,
                Problem::Foreign => ChangesState::Foreign,
                Problem::Failed => ChangesState::Failed,
            }
        }
    }
    answer
}

fn beginning(name: &Name) -> Option<SystemTime> {
    let file = name.file()?;
    let seconds = match name.assistant {
        Assistant::Claude => claude::began(&file)?,
        _ => Some(talks::began(name, &file)).filter(|began| *began > 0)?,
    };
    UNIX_EPOCH.checked_add(Duration::from_secs(seconds.try_into().ok()?))
}

/// Counts as the window counts letters.
fn in_units(text: &str, tokens: Vec<(Range<usize>, Token)>) -> Vec<TokenData> {
    let units = |part: Range<usize>| {
        let part = text.get(part).unwrap_or_default();
        u32::try_from(part.encode_utf16().count()).unwrap_or(u32::MAX)
    };
    let mut end = 0;
    let mut from = 0;
    (tokens.into_iter())
        .map(|(part, token)| {
            from += units(end..part.start);
            end = part.end;
            let length = units(part);
            let token = TokenData {
                from,
                length,
                kind: match token {
                    Token::Word => TokenKind::Word,
                    Token::Text => TokenKind::Text,
                    Token::Number => TokenKind::Number,
                    Token::Comment => TokenKind::Comment,
                },
            };
            from += length;
            token
        })
        .collect()
}

fn data(change: Change) -> ChangeData {
    let mut lines = Vec::new();
    let before = change.before.as_ref().unwrap_or(&change.path);
    for part in change.parts {
        let found = tokens(&part, before, &change.path);
        // Nothing is left out above the first line.
        if let Some(first) = part.first().filter(|first| first.number > 1) {
            lines.push(LineData {
                kind: LineKind::Gap,
                number: first.number,
                text: String::new(),
                tokens: Vec::new(),
            });
        }
        lines.extend(part.into_iter().zip(found).map(|(line, found)| {
            let Line { mark, number, text } = line;
            let kind = match mark {
                Mark::Same => LineKind::Same,
                Mark::Added => LineKind::Added,
                Mark::Removed => LineKind::Removed,
            };
            let tokens = in_units(&text, found);
            LineData {
                kind,
                number,
                text,
                tokens,
            }
        }));
    }
    ChangeData {
        path: change.path,
        before: change.before.unwrap_or_default(),
        kind: match change.kind {
            Kind::Changed => ChangeKind::Changed,
            Kind::New => ChangeKind::New,
            Kind::Gone => ChangeKind::Gone,
            Kind::Renamed => ChangeKind::Renamed,
        },
        added: change.added,
        removed: change.removed,
        binary: change.binary,
        cut: change.cut,
        lines,
    }
}

impl Differ {
    pub(crate) fn look(&self, turn: u32, folder: &str, name: &TalkName) {
        let since = if name.id.is_empty() {
            Since::Commit
        } else {
            name_of(name).map_or(Since::Nothing, Since::Talk)
        };
        self.wish(Wish {
            turn,
            folder: folder.into(),
            since,
            only_numbers: false,
        });
    }

    pub(crate) fn count(&self, turn: u32, folder: &str) {
        self.wish(Wish {
            turn,
            folder: folder.into(),
            since: Since::Commit,
            only_numbers: true,
        });
    }

    fn wish(&self, wish: Wish) {
        // Without its thread, nothing is ever looked at.
        let _broke = self.wishes.send(wish).is_err();
    }

    pub(crate) fn wake_fd(&self) -> i32 {
        self.answers.wake()
    }

    pub(crate) fn take(&mut self) -> ChangesData {
        self.answers.take().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    const ID: &str = "3f2b8c1e-0000-4000-8000-123456789abc";

    fn answer(differ: &mut Differ, wait: u64) -> Option<ChangesData> {
        let begin = Instant::now();
        while begin.elapsed() < Duration::from_millis(wait) {
            let answer = differ.take();
            if answer.fresh {
                return Some(answer);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        None
    }

    fn named(home: &str, id: &str) -> TalkName {
        TalkName {
            assistant: "claude".into(),
            home: home.into(),
            id: id.into(),
        }
    }

    #[test]
    fn parts_of_code_are_counted_as_the_window_counts() {
        // Two units, and four bytes. Then one unit each, and two bytes.
        let text = "\u{1f33f} 'سلام' 7";
        let quoted = text.find('\'').expect("it is there");
        let end = text.rfind('\'').expect("it is there") + 1;
        let found = in_units(
            text,
            vec![
                (quoted..end, Token::Text),
                (text.len() - 1..text.len(), Token::Number),
            ],
        );
        let token = |from, length, kind| TokenData { from, length, kind };
        assert_eq!(
            found,
            [
                token(3, 6, TokenKind::Text),
                token(10, 1, TokenKind::Number)
            ]
        );
    }

    #[test]
    fn the_changes_of_a_project_are_followed() {
        let disk = tempfile::tempdir().expect("a folder");
        let folder = disk.path().to_string_lossy().into_owned();
        let mut differ = open_differ().expect("it opens");
        assert!(differ.wake_fd() >= 0);
        differ.look(1, &folder, &named("", ""));
        let first = answer(&mut differ, 5000).expect("an answer");
        assert_eq!((first.turn, first.state), (1, ChangesState::NotKept));

        let made = Command::new("git").args(["init", "-q", &folder]).status();
        assert!(made.expect("git runs").success());
        std::fs::write(disk.path().join("a.txt"), "one\ntwo\n").expect("written");
        differ.look(2, &folder, &named("", ""));
        let new = answer(&mut differ, 5000).expect("an answer");
        assert_eq!((&new.state, new.files.len()), (&ChangesState::Shown, 1));
        assert_eq!(new.files[0].kind, ChangeKind::New);
        // From the first line on, nothing is left out.
        let kinds: Vec<_> = new.files[0].lines.iter().map(|line| &line.kind).collect();
        assert_eq!(kinds, [&LineKind::Added, &LineKind::Added]);
        // The same again is no news.
        std::thread::sleep(Duration::from_millis(400));
        differ.look(2, &folder, &named("", ""));
        assert!(answer(&mut differ, 300).is_none());
        // Only counted, it has no lines.
        differ.count(5, &folder);
        let counted = answer(&mut differ, 5000).expect("an answer");
        assert_eq!((counted.turn, counted.files[0].added), (5, 2));
        assert!(counted.files[0].lines.is_empty());
        std::fs::write(disk.path().join("a.txt"), "one\n").expect("written");
        let begin = Instant::now();
        let news = loop {
            differ.look(2, &folder, &named("", ""));
            if let Some(news) = answer(&mut differ, 100) {
                break news;
            }
            assert!(begin.elapsed() < Duration::from_secs(5));
        };
        assert_eq!(news.files[0].added, 1);
        // A conversation that nobody saved has no beginning.
        differ.look(3, &folder, &named(&folder, ID));
        let none = answer(&mut differ, 5000).expect("an answer");
        assert_eq!(none.state, ChangesState::NoTalk);
        let talks = disk.path().join("projects/x");
        std::fs::create_dir_all(&talks).expect("made");
        let begin = "{\"timestamp\":\"2026-12-29T00:59:30.250Z\"}\n";
        std::fs::write(talks.join(format!("{ID}.jsonl")), begin).expect("written");
        differ.look(4, &folder, &named(&folder, ID));
        let since = answer(&mut differ, 5000).expect("an answer");
        assert_eq!(since.state, ChangesState::Shown);
    }
}
