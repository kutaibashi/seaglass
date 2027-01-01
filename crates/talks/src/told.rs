//! What is asked about a conversation, whatever program holds it.

use std::fs::File;
use std::io::{self, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use assistants::Assistant;
use claude::{Deed, Done, LastWords, Latest, Message, Reply, Step, lines_in};

use crate::reader::{after, is_packed, read_from, there};
use crate::{Did, Name, Piece, Reader, Talk, antigravity, codex};

/// How much of the end of a record is looked at first for its last turns.
const FIRST_LOOK: u64 = 256 * 1024;
/// So much of a record is read at once for what stands near its beginning, and so
/// often at most.
const BEGINNING: (u64, usize) = (256 * 1024, 32);

/// The last replies, the newest first.
///
/// # Errors
///
/// When the record can't be read.
pub fn replies(name: &Name, file: &Path, most: usize) -> io::Result<Vec<Reply>> {
    if name.assistant == Assistant::Claude {
        return claude::replies(file, most);
    }
    let mut replies = whole(name, file)?.replies();
    replies.reverse();
    replies.truncate(most);
    Ok(replies)
}

/// Everything it was asked, the oldest first.
///
/// # Errors
///
/// When the record can't be read.
pub fn messages(name: &Name, file: &Path) -> io::Result<Vec<Message>> {
    if name.assistant == Assistant::Claude {
        return claude::messages(file);
    }
    let asked = whole(name, file)?.pieces.into_iter();
    let asked = asked.filter_map(|piece| match piece {
        Piece::Asked(words) => Some(Message {
            place: words.place,
            at: words.at,
            text: words.text,
        }),
        _ => None,
    });
    Ok(asked.collect())
}

/// What was said last, by both.
///
/// # Errors
///
/// When the record can't be read.
pub fn last_words(name: &Name, file: &Path) -> io::Result<LastWords> {
    if name.assistant == Assistant::Claude {
        return claude::last_words(file);
    }
    Ok(whole(name, file)?.last_words())
}

/// What was done from a place in the record on.
///
/// # Errors
///
/// When the record can't be read.
pub fn done_since(name: &Name, file: &Path, begin: u64) -> io::Result<Done> {
    if name.assistant == Assistant::Claude {
        return claude::done_since(file, begin);
    }
    let file = there(file).ok_or(io::ErrorKind::NotFound)?;
    Ok(after(name.assistant, &file, begin, u64::MAX)?.0.done())
}

/// What it was asked first.
///
/// # Errors
///
/// When the record can't be read.
pub fn first_asked(name: &Name, file: &Path) -> io::Result<Option<String>> {
    if name.assistant == Assistant::Claude {
        return claude::first_message(file);
    }
    let (part, often) = BEGINNING;
    let mut read = 0;
    for _ in 0..often {
        let more = read_from(name, file, read, part)?;
        let asked = more.pieces.into_iter().find_map(|piece| match piece {
            Piece::Asked(words) => Some(words.text),
            _ => None,
        });
        if asked.is_some() || more.read == read {
            return Ok(asked);
        }
        read = more.read;
    }
    Ok(None)
}

/// When turns began in a conversation that goes on, in milliseconds since 1970, not
/// older than `since`. Claude Code tells otherwise which one it has.
///
/// # Errors
///
/// When the record can't be read.
pub fn turns(name: &Name, file: &Path, since: i64) -> io::Result<Vec<i64>> {
    let turn = match name.assistant {
        Assistant::Codex => codex::turn,
        Assistant::Antigravity => antigravity::turn,
        _ => return Ok(Vec::new()),
    };
    if is_packed(file) {
        // Nobody writes there any more.
        return Ok(Vec::new());
    }
    let size = std::fs::metadata(file)?.len();
    let mut look = FIRST_LOOK;
    loop {
        let begin = size.saturating_sub(look);
        let mut opened = File::open(file)?;
        opened.seek(SeekFrom::Start(begin))?;
        let mut found = Vec::new();
        // A line that has lost its beginning can't be read, and is passed over.
        lines_in(BufReader::new(opened), begin, |line, _| {
            found.extend(turn(line));
            true
        })?;
        if begin == 0 || found.iter().any(|at| *at < since) {
            found.retain(|at| *at >= since);
            return Ok(found);
        }
        look *= 8;
    }
}

fn whole(name: &Name, file: &Path) -> io::Result<Talk> {
    let mut reader = Reader::open(name, file.to_owned());
    reader.look()?;
    Ok(reader.into_talk())
}

impl Talk {
    /// Each question with what was said after the last step for it, the oldest first.
    fn replies(&self) -> Vec<Reply> {
        let mut replies: Vec<Reply> = Vec::new();
        let mut stepped = false;
        for piece in &self.pieces {
            match piece {
                Piece::Asked(words) => {
                    stepped = false;
                    replies.push(Reply {
                        place: words.place,
                        question: words.text.clone(),
                        ..Reply::default()
                    });
                }
                Piece::Did(_) => stepped = true,
                Piece::Said(words) => {
                    if replies.is_empty() {
                        replies.push(Reply::default());
                    }
                    if let Some(reply) = replies.last_mut() {
                        if std::mem::take(&mut stepped) {
                            reply.text.clear();
                        }
                        if !reply.text.is_empty() {
                            reply.text.push_str("\n\n");
                        }
                        reply.text.push_str(&words.text);
                        reply.at = words.at;
                    }
                }
            }
        }
        replies.retain(|reply| !reply.text.is_empty());
        replies
    }

    /// What was said last, by both. The answer may be one to an earlier question.
    #[must_use]
    pub fn last_words(&self) -> LastWords {
        let mut last = LastWords::default();
        for piece in self.pieces.iter().rev() {
            match piece {
                Piece::Asked(words) if last.asked.is_empty() => last.asked.clone_from(&words.text),
                Piece::Said(words) if last.said.is_empty() => last.said.clone_from(&words.text),
                _ => {}
            }
            if !last.asked.is_empty() && !last.said.is_empty() {
                break;
            }
        }
        last
    }

    /// What it has come to.
    #[must_use]
    pub fn latest(&self) -> Latest {
        let mut latest = Latest {
            open: self.open.and_then(|place| match self.pieces.get(place) {
                Some(Piece::Did(did)) => Some(step(did)),
                _ => None,
            }),
            ..Latest::default()
        };
        for piece in self.pieces.iter().rev() {
            match piece {
                Piece::Did(did) if latest.step.is_none() => latest.step = Some(step(did)),
                Piece::Did(_) => {}
                Piece::Asked(words) | Piece::Said(words) => {
                    latest.words.clone_from(&words.text);
                    latest.by_person = matches!(piece, Piece::Asked(_));
                    break;
                }
            }
        }
        latest
    }

    fn done(&self) -> Done {
        let mut done = Done::default();
        for piece in &self.pieces {
            let Piece::Did(did) = piece else {
                continue;
            };
            match did.deed {
                Deed::Command => done.commands += 1,
                Deed::Change => {
                    let file = did
                        .file
                        .clone()
                        .unwrap_or_else(|| PathBuf::from(&did.about));
                    if !did.failed && !done.files.contains(&file) {
                        done.files.push(file);
                    }
                }
                _ => {}
            }
        }
        done
    }
}

fn step(did: &Did) -> Step {
    Step {
        deed: did.deed,
        about: did.about.clone(),
        purpose: did.purpose.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use tempfile::TempDir;

    use super::*;
    use crate::{By, read_from, saved, titles};

    const ID: &str = "01a2d10b-0000-7000-8000-123456789abc";

    /// A record of Codex in which one thing happens each second.
    struct Room {
        home: TempDir,
        second: u32,
        text: String,
    }

    impl Room {
        fn new() -> Self {
            let mut room = Self {
                home: tempfile::tempdir().expect("a folder"),
                second: 0,
                text: String::new(),
            };
            std::fs::create_dir_all(room.file().parent().expect("a folder")).expect("made");
            room.line(
                "session_meta",
                r#"{"cwd":"/home/me/site","source":"vscode","originator":"codex-tui"}"#,
            );
            room
        }

        fn file(&self) -> PathBuf {
            let name = format!("sessions/2027/01/01/rollout-2027-01-01T13-00-00-{ID}.jsonl");
            self.home.path().join(name)
        }

        fn name(&self) -> Name {
            Name::new(Assistant::Codex, self.home.path().into(), ID).expect("a name")
        }

        fn line(&mut self, kind: &str, payload: &str) {
            let second = self.second;
            self.second += 1;
            writeln!(
                self.text,
                r#"{{"timestamp":"2027-01-01T10:00:{second:02}.000Z","type":"{kind}","payload":{payload}}}"#
            )
            .expect("written");
            std::fs::write(self.file(), &self.text).expect("written");
        }

        fn item(&mut self, item: &str) {
            let payload = format!(r#"{{"type":"item_completed","item":{item}}}"#);
            self.line("event_msg", &payload);
        }

        fn ask(&mut self, text: &str) {
            self.item(&format!(
                r#"{{"type":"UserMessage","content":[{{"type":"text","text":"{text}"}}]}}"#
            ));
        }

        fn say(&mut self, text: &str) {
            self.item(&format!(
                r#"{{"type":"AgentMessage","content":[{{"type":"Text","text":"{text}"}}]}}"#
            ));
        }

        fn run(&mut self, line: &str) {
            self.item(&format!(
                r#"{{"type":"CommandExecution","command":["/bin/bash","-lc","{line}"],"status":"completed"}}"#
            ));
        }

        fn change(&mut self, file: &str, status: &str) {
            self.item(&format!(
                r#"{{"type":"FileChange","changes":{{"{file}":{{}}}},"status":"{status}"}}"#
            ));
        }

        fn replies(&self, most: usize) -> Vec<(String, String)> {
            let replies = replies(&self.name(), &self.file(), most).expect("read");
            let replies = replies.into_iter();
            replies.map(|reply| (reply.question, reply.text)).collect()
        }
    }

    fn pair(one: &str, other: &str) -> (String, String) {
        (one.to_owned(), other.to_owned())
    }

    #[test]
    fn a_reply_is_what_was_said_after_the_last_step() {
        let mut room = Room::new();
        room.ask("Why is it slow?");
        room.say("I look.");
        room.run("npm test");
        room.say("It reads twice.");
        room.say("Shall I change it?");
        room.ask("Yes");
        room.run("npm test");
        let first = pair("Why is it slow?", "It reads twice.\n\nShall I change it?");
        assert_eq!(room.replies(5), std::slice::from_ref(&first));
        room.say("It is done.");
        let second = pair("Yes", "It is done.");
        assert_eq!(room.replies(5), [second.clone(), first]);
        assert_eq!(room.replies(1), [second]);
    }

    #[test]
    fn the_way_from_a_message_to_its_reply_stays_when_it_goes_on() {
        let mut room = Room::new();
        room.ask("One?");
        room.say("1");
        room.ask("Two?");
        let (name, file) = (room.name(), room.file());
        let before = messages(&name, &file).expect("read");
        let places = || {
            let replies = replies(&name, &file, 9).expect("read").into_iter();
            let mut places: Vec<_> = replies.map(|reply| reply.place).collect();
            places.reverse();
            places
        };
        assert_eq!(before.len(), 2);
        assert_eq!(places(), [before[0].place]);
        room.say("2");
        let after = messages(&name, &file).expect("read");
        assert_eq!(after, before);
        assert_eq!(places(), [before[0].place, before[1].place]);
        assert!(before[0].place < before[1].place);
        assert_eq!(before[1].at, 1_798_797_603);
    }

    #[test]
    fn what_it_has_come_to_is_words_or_a_step() {
        let mut room = Room::new();
        let latest = |room: &Room| whole(&room.name(), &room.file()).expect("read").latest();
        assert_eq!(latest(&room), Latest::default());
        room.ask("Why is it slow?");
        let now = latest(&room);
        assert_eq!(
            (&*now.words, now.by_person, now.step),
            ("Why is it slow?", true, None)
        );
        room.say("I look.");
        room.run("npm test");
        let now = latest(&room);
        assert_eq!((&*now.words, now.by_person), ("I look.", false));
        let step = now.step.expect("a step");
        assert_eq!((step.deed, &*step.about), (Deed::Command, "npm test"));
        room.say("It reads twice.");
        assert_eq!(latest(&room).step, None);
        let words = last_words(&room.name(), &room.file()).expect("read");
        assert_eq!(
            pair(&words.asked, &words.said),
            pair("Why is it slow?", "It reads twice.")
        );
    }

    #[test]
    fn what_was_done_since_a_moment_is_counted_once_for_each_file() {
        let mut room = Room::new();
        room.ask("Change it");
        room.change("/x/before.rs", "completed");
        let begin = std::fs::metadata(room.file()).expect("there").len();
        for file in ["/x/a/mod.rs", "/x/b/mod.rs", "/x/a/mod.rs"] {
            room.change(file, "completed");
        }
        room.change("/x/refused.rs", "declined");
        room.run("npm test");
        room.run("npm run build");
        let done = done_since(&room.name(), &room.file(), begin).expect("read");
        assert_eq!(
            done.files,
            [Path::new("/x/a/mod.rs"), Path::new("/x/b/mod.rs")]
        );
        assert_eq!(done.commands, 2);
    }

    #[test]
    fn how_full_it_is_counts_as_codex_counts_it() {
        let mut room = Room::new();
        let full = |room: &Room| whole(&room.name(), &room.file()).expect("read").full;
        let holds = |room: &mut Room, held: u32| {
            room.line(
                "event_msg",
                &format!(
                    r#"{{"type":"token_count","info":{{"last_token_usage":{{"total_tokens":{held}}},"model_context_window":258400}}}}"#
                ),
            );
            full(room)
        };
        assert_eq!(full(&room), None);
        for (held, used) in [(9_000, 0), (14_153, 1), (135_200, 50), (400_000, 100)] {
            assert_eq!(holds(&mut room, held), Some(used));
        }
        // Without numbers, the last ones hold.
        room.line("event_msg", r#"{"type":"token_count","info":null}"#);
        assert_eq!(full(&room), Some(100));
    }

    #[test]
    fn turns_are_told_by_the_moment_they_began() {
        let mut room = Room::new();
        room.line("event_msg", r#"{"type":"task_started"}"#);
        room.ask(r#"It says \"task_started\""#);
        // So much comes between that one look at the end is not enough.
        let much = format!(r#"{{"output":"{}"}}"#, "x".repeat(300_000));
        room.line("response_item", &much);
        room.line("event_msg", r#"{"type":"task_started"}"#);
        room.line("response_item", &much);
        let turns = |since: i64| turns(&room.name(), &room.file(), since).expect("read");
        let (one, two) = (1_798_797_601_000, 1_798_797_604_000);
        assert_eq!(turns(0), [one, two]);
        assert_eq!(turns(one + 1), [two]);
        assert!(turns(two + 1).is_empty());
        let first = first_asked(&room.name(), &room.file()).expect("read");
        assert_eq!(first.as_deref(), Some(r#"It says "task_started""#));
        let empty = Room::new();
        assert_eq!(
            first_asked(&empty.name(), &empty.file()).expect("read"),
            None
        );
    }

    #[test]
    fn a_record_read_in_parts_gives_the_same() {
        let mut room = Room::new();
        room.ask("One?");
        room.say("1");
        room.run("npm test");
        room.ask("Two?");
        room.say("2");
        let (name, file) = (room.name(), room.file());
        let all = read_from(&name, &file, 0, u64::MAX).expect("read");
        assert_eq!(all.by, By::Person);
        // On Windows, such a path is none.
        let site = Some(Path::new("/home/me/site")).filter(|site| site.is_absolute());
        assert_eq!(all.folder.as_deref(), site);
        assert_eq!(all.read, std::fs::metadata(&file).expect("there").len());
        assert_eq!(all.pieces.len(), 5);
        let (mut pieces, mut read) = (Vec::new(), 0);
        loop {
            // At least one line each time.
            let part = read_from(&name, &file, read, 1).expect("read");
            if part.read == read {
                break;
            }
            read = part.read;
            pieces.extend(part.pieces);
        }
        assert_eq!((pieces, read), (all.pieces, all.read));
        // A line that is being written waits.
        std::fs::write(&file, room.text.clone() + r#"{"timestamp":"2027"#).expect("written");
        let part = read_from(&name, &file, all.read, u64::MAX).expect("read");
        assert_eq!((part.read, part.pieces.len()), (all.read, 0));
    }

    #[test]
    fn a_packed_record_tells_the_same_and_is_read_once() {
        use ruzstd::encoding::{CompressionLevel, compress_to_vec};
        let mut room = Room::new();
        room.ask("One?");
        room.say("1");
        let begin = room.text.len() as u64;
        room.run("npm test");
        let (name, file) = (room.name(), room.file());
        let before = (
            messages(&name, &file).expect("read"),
            replies(&name, &file, 9).expect("read"),
            done_since(&name, &file, begin).expect("read"),
        );
        assert_eq!(before.2.commands, 1);
        let pieces = read_from(&name, &file, 0, u64::MAX).expect("read").pieces;
        let packed = PathBuf::from(format!("{}.zst", file.display()));
        let bytes = compress_to_vec(room.text.as_bytes(), CompressionLevel::Fastest);
        std::fs::write(&packed, bytes).expect("written");
        std::fs::remove_file(&file).expect("gone");
        // Whoever still has the old name finds it, too.
        let after = (
            messages(&name, &file).expect("read"),
            replies(&name, &file, 9).expect("read"),
            done_since(&name, &file, begin).expect("read"),
        );
        assert_eq!(after, before);
        let part = read_from(&name, &packed, 0, 1).expect("read");
        assert_eq!(part.pieces, pieces);
        assert_eq!(part.read, std::fs::metadata(&packed).expect("there").len());
        let rest = read_from(&name, &packed, part.read, 1).expect("read");
        assert_eq!((rest.read, rest.pieces.len()), (part.read, 0));
    }

    #[test]
    fn each_conversation_is_listed_with_its_size_and_title() {
        let mut room = Room::new();
        room.ask("One?");
        let size = std::fs::metadata(room.file()).expect("there").len();
        let all = saved(Assistant::Codex, room.home.path());
        let all: Vec<_> = all.iter().map(|(name, saved)| (name, saved.size)).collect();
        assert_eq!(all, [(&room.name(), size)]);
        let listed = |room: &Room| titles(Assistant::Codex, room.home.path());
        assert!(listed(&room).is_empty());
        let lines = [
            format!(r#"{{"id":"{ID}","thread_name":"Count one"}}"#),
            "{ broken".to_owned(),
            format!(r#"{{"id":"{ID}","thread_name":" Count to one "}}"#),
            r#"{"id":"x","thread_name":""}"#.to_owned(),
        ];
        let file = room.home.path().join("session_index.jsonl");
        std::fs::write(file, lines.join("\n")).expect("written");
        let titled = listed(&room);
        assert_eq!(titled.get(ID).map(String::as_str), Some("Count to one"));
        assert_eq!(titled.len(), 1);
    }

    #[test]
    fn codex_lists_what_was_typed() {
        let room = Room::new();
        let listed = || crate::typed(Assistant::Codex, room.home.path());
        assert!(listed().is_empty());
        let lines = format!(r#"{{"session_id":"{ID}","ts":1798797600,"text":"One?"}}"#);
        let file = room.home.path().join("history.jsonl");
        std::fs::write(file, lines + "\n{ broken\n").expect("written");
        let listed = listed();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].at, 1_798_797_600);
        assert_eq!(listed[0].conversation.as_deref(), Some(ID));
    }
}
