//! Reads the end of a conversation on a thread of its own: for a look at a session
//! from outside, for what happened while the person was away, and for a picture
//! they sent.

use std::path::Path;
use std::sync::mpsc;

use assistants::Assistant;
use claude::picture;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use talks::{Name, done_since, last_words, messages};

use crate::called::name_of;
use crate::desk::plain;
use crate::ffi::{MessageData, RecentData, TalkName};
use crate::post::{Receiver, Sender, post};

/// Of a message of the person.
const LONGEST_MESSAGE: usize = 240;
/// Of the end of a reply.
const LONGEST_REPLY: usize = 420;

enum What {
    Words,
    /// The words, and what was done from this place in the file on.
    Since(u64),
    Picture(u32),
    /// Everything the person said.
    Messages,
}

struct Wish {
    turn: u32,
    name: Option<Name>,
    what: What,
}

/// Reads what the window asks for, as long as it is there.
pub(crate) struct Recent {
    wishes: mpsc::Sender<Wish>,
    answers: Receiver<RecentData>,
}

pub(crate) fn open_recent() -> std::io::Result<Box<Recent>> {
    let (sender, answers) = post()?;
    let (wishes, wished) = mpsc::channel();
    std::thread::Builder::new()
        .name("recent".into())
        .spawn(move || work(&wished, &sender))?;
    Ok(Box::new(Recent { wishes, answers }))
}

fn work(wished: &mpsc::Receiver<Wish>, answers: &Sender<RecentData>) {
    while let Ok(wish) = wished.recv() {
        // Only the newest wish counts.
        let wish = wished.try_iter().last().unwrap_or(wish);
        let found = wish.name.and_then(|name| {
            let file = name.file()?;
            answer(&name, &file, &wish.what)
        });
        let mut answer = found.unwrap_or_default();
        answer.fresh = true;
        answer.turn = wish.turn;
        answers.send(answer);
    }
}

fn answer(name: &Name, file: &Path, what: &What) -> Option<RecentData> {
    let mut answer = RecentData {
        known: true,
        ..RecentData::default()
    };
    if let What::Picture(number) = what {
        // The others name their pictures otherwise.
        let found =
            (name.assistant == Assistant::Claude).then(|| picture(file, *number).ok()?)??;
        answer.picture = format!("data:{};base64,{}", found.kind, found.data);
        return Some(answer);
    }
    if let What::Messages = what {
        let said = messages(name, file).ok()?.into_iter();
        answer.messages = said
            .map(|message| MessageData {
                place: message.place,
                at: message.at,
                text: plain(&message.text, LONGEST_MESSAGE),
            })
            .collect();
        return Some(answer);
    }
    let words = last_words(name, file).ok()?;
    answer.asked = plain(&words.asked, LONGEST_MESSAGE);
    answer.said = end_of(&words.said, LONGEST_REPLY);
    if let What::Since(begin) = what {
        let done = done_since(name, file, *begin).ok()?;
        answer.files = u32::try_from(done.files.len()).unwrap_or(u32::MAX);
        answer.commands = done.commands;
    }
    Some(answer)
}

/// The last paragraphs of a reply without the signs of Markdown. What matters most
/// stands there: the result, or a question.
pub(crate) fn end_of(text: &str, most: usize) -> String {
    let mut paragraphs = vec![String::new()];
    // Code and tables say little without the rest.
    let mut left_out = 0;
    for event in Parser::new_ext(text, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Table(_)) => left_out += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::Table) => left_out -= 1,
            _ if left_out > 0 => {}
            Event::Start(Tag::Paragraph | Tag::Heading { .. } | Tag::Item) => {
                paragraphs.push(String::new());
            }
            Event::Text(words) | Event::Code(words) => {
                if let Some(last) = paragraphs.last_mut() {
                    last.push_str(&words);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some(last) = paragraphs.last_mut() {
                    last.push(' ');
                }
            }
            _ => {}
        }
    }
    let mut kept: Vec<String> = Vec::new();
    let mut length = 0;
    for paragraph in paragraphs.iter().rev() {
        let paragraph = plain(paragraph, most);
        if paragraph.is_empty() {
            continue;
        }
        length += paragraph.chars().count();
        if length > most && !kept.is_empty() {
            break;
        }
        kept.push(paragraph);
    }
    kept.reverse();
    kept.join("\n")
}

impl Recent {
    /// Asks for what was said last.
    pub(crate) fn words(&self, turn: u32, name: &TalkName) {
        self.wish(turn, name, What::Words);
    }

    /// The same with what was done from a place in the file on.
    pub(crate) fn since(&self, turn: u32, name: &TalkName, begin: u64) {
        self.wish(turn, name, What::Since(begin));
    }

    /// Asks for `[Image #number]`.
    pub(crate) fn picture(&self, turn: u32, name: &TalkName, number: u32) {
        self.wish(turn, name, What::Picture(number));
    }

    /// Asks for everything the person said.
    pub(crate) fn messages(&self, turn: u32, name: &TalkName) {
        self.wish(turn, name, What::Messages);
    }

    fn wish(&self, turn: u32, name: &TalkName, what: What) {
        let wish = Wish {
            turn,
            name: name_of(name),
            what,
        };
        // Without its thread, nothing is ever read.
        let _broke = self.wishes.send(wish).is_err();
    }

    pub(crate) fn wake_fd(&self) -> i32 {
        self.answers.wake()
    }

    pub(crate) fn take(&mut self) -> RecentData {
        self.answers.take().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    const ID: &str = "3f2b8c1e-0000-4000-8000-123456789abc";

    #[test]
    fn the_end_of_a_reply_is_plain_text() {
        let reply = "# عنوان\n\nأول **الكلام** هنا.\n\n```sh\nrm -rf x\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n- بند `src/app.ts`\n\nهل أكمل\nالعمل؟";
        assert_eq!(
            end_of(reply, 400),
            "عنوان\nأول الكلام هنا.\nبند src/app.ts\nهل أكمل العمل؟"
        );
        // From the end, and in whole paragraphs.
        assert_eq!(end_of(reply, 20), "هل أكمل العمل؟");
        assert_eq!(end_of("", 20), "");
        let long = "كلمة ".repeat(100);
        assert!(end_of(&long, 20).chars().count() <= 21);
    }

    #[test]
    fn a_conversation_is_read_when_it_is_asked_for() {
        let account = tempfile::tempdir().expect("a folder");
        let folder = account.path().join("projects/x");
        std::fs::create_dir_all(&folder).expect("made");
        let first = concat!(
            r#"{"type":"user","message":{"content":"أصلح الملف"}}"#,
            "\n"
        );
        let talk = first.to_owned()
            + r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":"/a"}}]}}"#
            + "\n"
            + r#"{"type":"assistant","message":{"content":[{"type":"text","text":"**تم**."}]}}"#
            + "\n";
        std::fs::write(folder.join(format!("{ID}.jsonl")), &talk).expect("written");
        let named = |id: &str| TalkName {
            assistant: "claude".into(),
            home: account.path().to_string_lossy().into(),
            id: id.into(),
        };
        let mut recent = open_recent().expect("it opens");
        let answer = |recent: &mut Recent| {
            let begin = Instant::now();
            loop {
                let answer = recent.take();
                if answer.fresh || begin.elapsed() > Duration::from_secs(5) {
                    return answer;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        recent.since(3, &named(ID), first.len() as u64);
        let told = answer(&mut recent);
        assert_eq!((told.turn, told.known), (3, true));
        assert_eq!((&*told.asked, &*told.said), ("أصلح الملف", "تم."));
        assert_eq!((told.files, told.commands), (1, 0));
        recent.words(4, &named("00000000-0000-4000-8000-000000000000"));
        let told = answer(&mut recent);
        assert_eq!((told.turn, told.known), (4, false));
        recent.picture(5, &named(ID), 1);
        assert_eq!(answer(&mut recent).picture, "");
        recent.messages(6, &named(ID));
        let told = answer(&mut recent);
        assert_eq!(told.messages.len(), 1);
        // The reading page knows its reply by the same place.
        assert_eq!(told.messages[0].place, first.len() as u64);
        assert_eq!(told.messages[0].text, "أصلح الملف");
    }
}
