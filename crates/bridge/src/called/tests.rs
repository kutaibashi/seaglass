use std::fmt::Write;
use std::time::Duration;

use tempfile::TempDir;

use super::*;

const CHAT: &str = "3f2b8c1e-0000-4000-8000-123456789abc";
/// 1 January 2027, 10:00.
const TEN: i64 = 1_798_797_600;

fn id(number: u32) -> String {
    format!("{number:08}-0000-7000-8000-123456789abc")
}

/// So many seconds after ten.
fn time(after: i64) -> String {
    format!("2027-01-01T10:{:02}:{:02}.000Z", after / 60, after % 60)
}

fn event(after: i64, payload: &str) -> String {
    let at = time(after);
    format!(r#"{{"timestamp":"{at}","type":"event_msg","payload":{payload}}}"#) + "\n"
}

fn item(after: i64, item: &str) -> String {
    event(
        after,
        &format!(r#"{{"type":"item_completed","item":{item}}}"#),
    )
}

fn asked(after: i64, text: &str) -> String {
    let content = format!(r#"[{{"type":"text","text":"{text}"}}]"#);
    event(after, r#"{"type":"task_started"}"#)
        + &item(
            after,
            &format!(r#"{{"type":"UserMessage","content":{content}}}"#),
        )
}

fn said(after: i64, text: &str) -> String {
    let content = format!(r#"[{{"type":"text","text":"{text}"}}]"#);
    item(
        after,
        &format!(r#"{{"type":"AgentMessage","content":{content}}}"#),
    )
}

fn ran(after: i64, command: &str, status: &str) -> String {
    let words = format!(r#""command":["bash","-lc","{command}"],"status":"{status}""#);
    item(after, &format!(r#"{{"type":"CommandExecution",{words}}}"#))
}

fn over(after: i64) -> String {
    event(
        after,
        r#"{"type":"task_complete","last_agent_message":"x"}"#,
    )
}

#[test]
fn what_the_person_asked_is_theirs() {
    let mut room = Room::new();
    let chats = asked(10, "Which one?") + &said(20, "The first.") + &over(20);
    let persons = asked(100, "And why?") + &ran(110, "ls", "completed") + &said(120, "So.");
    let again = asked(200, "Sure?") + &said(210, "Yes.") + &over(210);
    let whole = chats.clone() + &persons + &over(120);
    room.call(None, 1, 10, State::Answered, &whole);
    let name = room.name(1);
    room.book.goes_on(&name, TEN + 90, true, TEN + 91);
    room.book.save().expect("saved");
    let own = |talk: &CalledData| talk.pieces.iter().map(|one| one.own).collect::<Vec<_>>();
    let talk = room.read(1).expect("an answer");
    assert_eq!(own(&talk), [false, false, true, true, true]);
    assert!(talk.own);
    // The chat got its own answer, and that took ten seconds.
    let of_call = |call: &CallData| (call.state, call.text.clone(), call.ended - call.asked);
    let wanted = (CallState::Answered, "The first.".to_owned(), 10);
    assert_eq!(of_call(&talk.call), wanted);
    let list = room.list().expect("an answer");
    assert_eq!(of_call(&list.calls[0]), wanted);
    // Then the chat asks again.
    std::fs::write(room.file(1), whole + &again).expect("written");
    room.book.goes_on(&name, TEN + 190, false, TEN + 191);
    room.book.save().expect("saved");
    let talk = room.read(1).expect("an answer");
    assert_eq!(own(&talk)[4..], [true, false, false]);
    assert_eq!((talk.own, talk.call.text.as_str()), (false, "Yes."));
}

#[test]
fn what_was_said_before_it_broke_off_is_no_answer() {
    let mut room = Room::new();
    let chats = asked(10, "Which one?") + &said(20, "I will look.");
    let persons = asked(100, "And now?") + &said(120, "The first.") + &over(120);
    room.call(None, 1, 10, State::Failed, &(chats + &persons));
    let name = room.name(1);
    room.book.goes_on(&name, TEN + 90, true, TEN + 91);
    room.book.save().expect("saved");
    let talk = room.read(1).expect("an answer");
    let kinds: Vec<_> = talk.pieces.iter().map(|one| one.kind).collect();
    let (asked, answer) = (PieceKind::Asked, PieceKind::Answer);
    assert_eq!(kinds, [asked, PieceKind::Said, asked, answer]);
    assert_eq!(talk.call.state, CallState::Failed);
}

struct Room {
    data: TempDir,
    book: Book,
    called: Box<Called>,
    turn: u32,
}

impl Room {
    fn new() -> Self {
        let data = tempfile::tempdir().expect("a folder");
        let book = Book::open(data.path().join("calls"));
        let called = open_called(&data.path().to_string_lossy()).expect("it opens");
        Self {
            data,
            book,
            called,
            turn: 1,
        }
    }

    fn account(&self) -> String {
        self.data.path().join(".claude").display().to_string()
    }

    /// Something the person wrote to the chat.
    fn wrote(&self, messages: &[(i64, &str)]) {
        let folder = self.data.path().join(".claude/projects/x");
        std::fs::create_dir_all(&folder).expect("made");
        let mut lines = String::new();
        for (after, text) in messages {
            let at = time(*after);
            let line = format!(r#""timestamp":"{at}","message":{{"content":"{text}"}}"#);
            writeln!(lines, r#"{{"type":"user",{line}}}"#).expect("written");
        }
        std::fs::write(folder.join(format!("{CHAT}.jsonl")), lines).expect("written");
    }

    fn name(&self, number: u32) -> Name {
        let home = self.data.path().join(".codex");
        Name::new(Assistant::Codex, home, &id(number)).expect("a name")
    }

    fn file(&self, number: u32) -> PathBuf {
        let folder = self.data.path().join(".codex/sessions/2027/01/01");
        std::fs::create_dir_all(&folder).expect("made");
        folder.join(format!("rollout-2027-01-01T10-00-00-{}.jsonl", id(number)))
    }

    /// A call of the chat, or of another call.
    fn call(&mut self, by: Option<u32>, number: u32, after: i64, state: State, talk: &str) {
        let file = self.file(number);
        std::fs::write(&file, talk).expect("written");
        let chat = Name::new(Assistant::Claude, self.account().into(), CHAT);
        self.book.add(Call {
            caller: by.map_or_else(|| chat.expect("a name"), |by| self.name(by)),
            called: self.name(number),
            file,
            folder: Some(self.data.path().to_owned()),
            began: TEN + after,
            ended: TEN + after,
            state,
        });
        self.book.save().expect("saved");
    }

    /// The answer, if one comes soon.
    fn answer(&mut self) -> Option<CalledData> {
        let begin = Instant::now();
        while begin.elapsed() < Duration::from_millis(500) {
            let answer = self.called.take();
            if answer.fresh {
                return Some(answer);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        None
    }

    fn list(&mut self) -> Option<CalledData> {
        let chat = TalkName {
            assistant: "claude".into(),
            home: self.account(),
            id: CHAT.into(),
        };
        self.called.list(self.turn, &chat);
        self.answer()
    }

    fn read(&mut self, number: u32) -> Option<CalledData> {
        self.called.read(self.turn, &data_of(&self.name(number)));
        self.answer()
    }
}

fn titles(data: &CalledData) -> Vec<&str> {
    data.calls.iter().map(|call| &*call.title).collect()
}

#[test]
fn calls_stand_under_the_message_during_which_they_began() {
    let mut room = Room::new();
    assert!(room.called.wake_fd() >= 0);
    room.wrote(&[
        (0, "صمّم الغلاف"),
        (60, "جملة بلا نداء"),
        (120, "والآن الخلفية"),
    ]);
    let done =
        asked(10, "Look at the cover. Is it clear?") + &said(20, "**Yes**, it is.") + &over(21);
    room.call(None, 1, 10, State::Answered, &done);
    room.call(
        None,
        2,
        130,
        State::Runs,
        &asked(130, "Which colour?\\nBlue or red?"),
    );
    room.call(None, 3, 40, State::Failed, &asked(40, "And this one"));
    let list = room.list().expect("an answer");
    assert!(list.known);
    assert_eq!(
        titles(&list),
        ["Which colour?", "And this one", "Look at the cover"]
    );
    let questions: Vec<_> = list.groups.iter().map(|group| &*group.question).collect();
    assert_eq!(questions, ["والآن الخلفية", "صمّم الغلاف"]);
    let groups: Vec<_> = list.calls.iter().map(|call| call.group).collect();
    let (new, old) = (list.groups[0].place, list.groups[1].place);
    assert_eq!(groups, [new, old, old]);
    let states: Vec<_> = list.calls.iter().map(|call| call.state).collect();
    assert_eq!(
        states,
        [CallState::Runs, CallState::Failed, CallState::Answered]
    );
    let count = &list.counts[0];
    assert_eq!(list.counts.len(), 1);
    assert_eq!((&*count.assistant, &*count.name), ("codex", "Codex"));
    assert_eq!((count.all, count.running, count.failed), (3, 1, 1));
    assert_eq!(list.calls[2].text, "Yes, it is.");
    assert_eq!(
        (list.calls[2].asked, list.calls[2].ended),
        (TEN + 10, TEN + 21)
    );
    assert_eq!(list.calls[1].text, "");
    // Nothing new, no answer.
    assert!(room.list().is_none());
    room.turn = 2;
    assert_eq!(room.list().expect("an answer").turn, 2);
}

#[test]
fn a_call_that_runs_says_what_it_does_now() {
    let mut room = Room::new();
    room.wrote(&[(0, "ابدأ")]);
    let begin = asked(10, "Run the tests");
    room.call(None, 1, 10, State::Runs, &begin);
    let list = room.list().expect("an answer");
    assert_eq!(list.calls[0].step_kind, WordsKind::Nothing);
    let works = begin + &ran(12, "npm test", "completed");
    std::fs::write(room.file(1), &works).expect("written");
    let list = room.list().expect("an answer");
    let call = &list.calls[0];
    assert_eq!(
        (call.step_kind, &*call.step),
        (WordsKind::Command, "npm test")
    );
    std::fs::write(room.file(1), works + &said(13, "All pass.") + &over(14)).expect("written");
    let list = room.list().expect("an answer");
    let call = &list.calls[0];
    // The book learns of it a little later.
    assert_eq!((call.state, &*call.step), (CallState::Answered, ""));
    assert_eq!(call.text, "All pass.");
}

#[test]
fn one_conversation_is_read_from_top_to_bottom() {
    let mut room = Room::new();
    room.wrote(&[(0, "ابدأ")]);
    let first = asked(10, "Check it")
        + &said(11, "I will look.")
        + &ran(12, "ls -a", "completed")
        + &ran(13, "npm test", "failed")
        + &said(20, "It is **fine**.")
        + &over(21);
    let talk = first + &asked(30, "And now?") + &said(31, "Still looking.");
    room.call(None, 1, 10, State::Runs, &talk);
    room.call(
        Some(1),
        2,
        15,
        State::Answered,
        &(asked(15, "Help me") + &over(16)),
    );
    let read = room.read(1).expect("an answer");
    let kinds: Vec<_> = read.pieces.iter().map(|piece| piece.kind).collect();
    // What it called itself stands where it did that.
    let wanted = [
        PieceKind::Asked,
        PieceKind::Said,
        PieceKind::Steps,
        PieceKind::Call,
        PieceKind::Answer,
        PieceKind::Asked,
        PieceKind::Said,
    ];
    assert_eq!(kinds, wanted);
    let steps = &read.pieces[2];
    assert_eq!((steps.deed, steps.failed), (WordsKind::Command, 1));
    assert_eq!(steps.details, ["ls -a", "npm test"]);
    assert_eq!(read.pieces[4].text, "It is **fine**.");
    assert_eq!(titles(&read), ["Help me"]);
    assert_eq!(
        (&*read.caller, &*read.caller_name, &*read.call.title),
        ("claude", "Claude Code", "Check it")
    );
    assert!(read.folder_is_there && read.groups.is_empty());
    assert_eq!(read.call.asked, TEN + 30);
    // Back, and into the one that it called.
    assert_eq!(room.read(2).expect("an answer").caller_name, "Codex");
}

#[test]
fn what_is_not_known_is_said_and_nothing_else_is_opened() {
    let mut room = Room::new();
    let list = room.list().expect("an answer");
    assert!(list.known && list.calls.is_empty());
    // There is a file, but nobody called it.
    std::fs::write(room.file(7), asked(1, "x")).expect("written");
    assert!(!room.read(7).expect("an answer").known);
    room.turn = 2;
    let name = TalkName {
        assistant: "codex".into(),
        home: "/".into(),
        id: "../../etc/passwd".into(),
    };
    room.called.read(2, &name);
    assert!(!room.answer().expect("an answer").known);
}

#[test]
fn a_title_is_the_first_sentence() {
    for (question, wanted) in [
        ("Look at it. Then say more.", "Look at it"),
        ("هل هذا واضح؟ أجب بنعم أو لا.", "هل هذا واضح؟"),
        (
            "Use v1.2.3 of `app.ts` here",
            "Use v1.2.3 of \u{2068}app.ts\u{2069} here",
        ),
        ("# Brief\n\nCompare **both**: A and B", "Compare both"),
        ("# Only a heading", "Only a heading"),
        ("<task>\nFind the error\n</task>", "Find the error"),
        ("```\ncode\n```\n\nWhat is this?", "What is this?"),
        ("a\u{202e}b\u{7}c", "ab c"),
        ("", ""),
    ] {
        assert_eq!(title(question), wanted, "{question}");
    }
    assert!(title(&"word ".repeat(200)).chars().count() <= LONGEST_TITLE + 1);
}

#[test]
fn code_keeps_its_direction_in_a_line() {
    let text = "الوسم `dir=\"ltr\"` يكفي. والباقي؟";
    let code = "\u{2068}dir=\"ltr\"\u{2069}";
    assert_eq!(title(text), format!("الوسم {code} يكفي"));
    assert_eq!(beginning(text), format!("الوسم {code} يكفي. والباقي؟"));
    // What a program writes itself still turns nothing around.
    assert_eq!(beginning("a \u{2067}b\u{2069} c"), "a b c");
}
