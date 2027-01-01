//! Reads what is shown as a page, on a thread of its own: the replies of a
//! conversation, whose file may be large and grows while somebody reads, or a
//! Markdown file.

use std::fs::{File, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use talks::{Name, Reply, replies};

use crate::called::name_of;
use crate::desk::plain;
use crate::ffi::{ReadData, ReplyData, TalkName};
use crate::post::{Receiver, Sender, post};

/// Of the message above a reply.
const LONGEST_QUESTION: usize = 300;

/// Of a file, in bytes. A page shows less.
const LONGEST_FILE: u64 = 1_000_000;

#[derive(PartialEq, Eq)]
enum What {
    Talk { name: Option<Name>, most: usize },
    File(PathBuf),
}

#[derive(PartialEq, Eq)]
struct Wish {
    turn: u32,
    what: What,
}

/// A file as it was at one moment.
type Stamp = (PathBuf, u64, Option<SystemTime>);

/// Reads what the window asks for, as long as it is there.
pub(crate) struct Reader {
    wishes: mpsc::Sender<Wish>,
    answers: Receiver<ReadData>,
}

pub(crate) fn open_reader() -> std::io::Result<Box<Reader>> {
    let (sender, answers) = post()?;
    let (wishes, wished) = mpsc::channel();
    std::thread::Builder::new()
        .name("reader".into())
        .spawn(move || work(&wished, &sender))?;
    Ok(Box::new(Reader { wishes, answers }))
}

fn work(wished: &mpsc::Receiver<Wish>, answers: &Sender<ReadData>) {
    let mut last: Option<(Wish, Option<Stamp>)> = None;
    let mut rests_until = Instant::now();
    while let Ok(wish) = wished.recv() {
        // Only the newest wish counts.
        let wish = wished.try_iter().last().unwrap_or(wish);
        let stamp = stamp(&wish);
        let same = last.as_ref().filter(|(before, _)| *before == wish);
        if same.is_some_and(|(_, before)| *before == stamp || Instant::now() < rests_until) {
            continue;
        }
        let begin = Instant::now();
        let file = stamp.as_ref().map(|(file, ..)| &**file);
        let (read, most) = match &wish.what {
            What::Talk { name, most } => {
                let read = name.as_ref().zip(file);
                (
                    read.and_then(|(name, file)| replies(name, file, *most).ok()),
                    *most,
                )
            }
            What::File(_) => (file.and_then(whole), usize::MAX),
        };
        // While an AI works in a long conversation, it must not read all the time.
        rests_until = Instant::now() + begin.elapsed() * 9;
        answers.send(ReadData {
            fresh: true,
            turn: wish.turn,
            saved: read.is_some(),
            all: read.as_ref().is_none_or(|read| read.len() < most),
            replies: read.into_iter().flatten().map(data).collect(),
        });
        last = Some((wish, stamp));
    }
}

fn stamp(wish: &Wish) -> Option<Stamp> {
    let file = match &wish.what {
        What::Talk { name, .. } => name.as_ref()?.file()?,
        What::File(file) => file.clone(),
    };
    let facts = std::fs::metadata(&file).ok()?;
    Some((file, facts.len(), facts.modified().ok()))
}

/// A file as if it were one reply. Nothing is in the list when nothing is in
/// the file.
fn whole(file: &Path) -> Option<Vec<Reply>> {
    let opened = File::open(file).ok()?;
    let facts = opened.metadata().ok().filter(Metadata::is_file)?;
    let mut bytes = Vec::new();
    opened.take(LONGEST_FILE).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let since = facts.modified().ok()?.duration_since(UNIX_EPOCH).ok();
    let reply = Reply {
        place: 1,
        question: file.file_name()?.to_string_lossy().into_owned(),
        at: since.map_or(0, |since| since.as_secs().try_into().unwrap_or(0)),
        text: facts_apart(text.trim_start_matches('\u{feff}')),
    };
    let is_empty = text.trim().is_empty();
    Some(if is_empty { vec![] } else { vec![reply] })
}

/// What stands above some texts for programs, between two lines of dashes, is
/// shown as code. As Markdown it would be a heading.
fn facts_apart(text: &str) -> String {
    let parts = (text.strip_prefix("---\n")).and_then(|rest| rest.split_once("\n---\n"));
    match parts {
        Some((facts, rest)) if !facts.contains("```") => format!("```yaml\n{facts}\n```\n{rest}"),
        _ => text.to_owned(),
    }
}

fn data(reply: Reply) -> ReplyData {
    ReplyData {
        place: reply.place,
        question: plain(&reply.question, LONGEST_QUESTION),
        at: reply.at,
        text: reply.text,
    }
}

impl Reader {
    /// Asks for the newest replies. Nothing comes back when the last answer
    /// still holds.
    pub(crate) fn read(&self, turn: u32, name: &TalkName, most: u32) {
        let what = What::Talk {
            name: name_of(name),
            most: most as usize,
        };
        self.wish(Wish { turn, what });
    }

    /// The same for a file, which comes as one reply with its name above it.
    pub(crate) fn read_file(&self, turn: u32, file: &str) {
        let what = What::File(file.into());
        self.wish(Wish { turn, what });
    }

    fn wish(&self, wish: Wish) {
        // Without its thread, nothing is ever read.
        let _broke = self.wishes.send(wish).is_err();
    }

    pub(crate) fn wake_fd(&self) -> i32 {
        self.answers.wake()
    }

    pub(crate) fn take(&mut self) -> ReadData {
        self.answers.take().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;
    use std::time::Duration;

    use tempfile::TempDir;

    use super::*;

    const ID: &str = "3f2b8c1e-0000-4000-8000-123456789abc";

    struct Room {
        account: TempDir,
        reader: Box<Reader>,
        turn: u32,
    }

    fn talk(numbers: std::ops::Range<usize>) -> String {
        let mut lines = String::new();
        for number in numbers {
            for (who, text) in [("user", "سؤال\\n"), ("assistant", "جواب ")] {
                writeln!(
                    lines,
                    r#"{{"type":"{who}","timestamp":"2026-12-29T00:59:30.250Z","message":{{"content":"{text}{number}"}}}}"#
                )
                .expect("written");
            }
        }
        lines
    }

    impl Room {
        fn new() -> Self {
            Self {
                account: tempfile::tempdir().expect("a folder"),
                reader: open_reader().expect("it opens"),
                turn: 1,
            }
        }

        fn write(&self, text: &str) -> PathBuf {
            let folder = self.account.path().join("projects/x");
            std::fs::create_dir_all(&folder).expect("made");
            let file = folder.join(format!("{ID}.jsonl"));
            std::fs::write(&file, text).expect("written");
            file
        }

        fn ask(&self, most: u32) {
            let name = TalkName {
                assistant: "claude".into(),
                home: self.account.path().to_string_lossy().into(),
                id: ID.into(),
            };
            self.reader.read(self.turn, &name, most);
        }

        /// The answer, if one comes soon.
        fn answer(&mut self) -> Option<ReadData> {
            let begin = Instant::now();
            while begin.elapsed() < Duration::from_millis(500) {
                let answer = self.reader.take();
                if answer.fresh {
                    return Some(answer);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            None
        }
    }

    fn texts(read: &ReadData) -> Vec<&str> {
        read.replies.iter().map(|reply| &*reply.text).collect()
    }

    #[test]
    fn a_file_is_read_and_followed() {
        let mut room = Room::new();
        let file = room.account.path().join("الخطة.md");
        let path = file.to_string_lossy().into_owned();
        room.reader.read_file(1, &path);
        let read = room.answer().expect("an answer");
        assert!(!read.saved && read.replies.is_empty());
        std::fs::write(&file, "# خطة\n").expect("written");
        room.reader.read_file(1, &path);
        let read = room.answer().expect("an answer");
        assert!(read.saved && read.all);
        assert_eq!(texts(&read), ["# خطة\n"]);
        assert_eq!(read.replies[0].question, "الخطة.md");
        assert!(read.replies[0].at > 1_700_000_000);
        room.reader.read_file(1, &path);
        assert!(room.answer().is_none());
        // What stands above the text for programs is not a heading.
        std::fs::write(&file, "---\nname: x\n---\n\nText").expect("written");
        room.reader.read_file(1, &path);
        let read = room.answer().expect("an answer");
        assert_eq!(texts(&read), ["```yaml\nname: x\n```\n\nText"]);
        // Nothing in it, or nothing that can be read.
        std::fs::write(&file, " \n").expect("written");
        room.reader.read_file(1, &path);
        let read = room.answer().expect("an answer");
        assert!(read.saved && read.replies.is_empty());
        room.reader.read_file(2, "/dev/zero");
        assert!(!room.answer().expect("an answer").saved);
    }

    #[test]
    fn the_newest_replies_are_read() {
        let mut room = Room::new();
        assert!(room.reader.wake_fd() >= 0);
        room.write(&talk(0..5));
        room.ask(2);
        let read = room.answer().expect("an answer");
        assert!(read.saved && !read.all);
        assert_eq!(read.turn, 1);
        assert_eq!(texts(&read), ["جواب 4", "جواب 3"]);
        assert_eq!(read.replies[0].question, "سؤال 4");
        assert_eq!(read.replies[0].at, 1_798_505_970);
        // The same question about the same file needs no answer.
        room.ask(2);
        assert!(room.answer().is_none());
        // Somebody new asks.
        room.turn = 2;
        room.ask(2);
        assert_eq!(room.answer().expect("an answer").turn, 2);
        room.ask(9);
        let read = room.answer().expect("an answer");
        assert!(read.all);
        assert_eq!(read.replies.len(), 5);
    }

    #[test]
    fn a_file_that_grows_is_read_again() {
        let mut room = Room::new();
        room.write(&talk(0..2));
        room.ask(1);
        let before = room.answer().expect("an answer");
        room.write(&talk(0..3));
        let begin = Instant::now();
        let after = loop {
            room.ask(1);
            if let Some(answer) = room.answer() {
                break answer;
            }
            assert!(begin.elapsed() < Duration::from_secs(5));
        };
        assert_eq!(texts(&after), ["جواب 2"]);
        assert!(after.replies[0].place > before.replies[0].place);
    }

    #[test]
    fn without_a_file_it_says_so_once() {
        let mut room = Room::new();
        room.ask(1);
        let read = room.answer().expect("an answer");
        assert!(!read.saved && read.all && read.replies.is_empty());
        room.ask(1);
        assert!(room.answer().is_none());
        room.write("");
        room.ask(1);
        let read = room.answer().expect("an answer");
        assert!(read.saved && read.replies.is_empty());
    }
}
