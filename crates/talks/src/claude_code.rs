//! Conversations of Claude Code.

use claude::{Speaker, Told, handed, told};
use memchr::memmem;

use crate::reader::Open;
use crate::{By, Did, Piece, Talk};

/// How a message of Claude Code came there, if its line tells. The first one that
/// does tells who began the conversation.
#[must_use]
pub fn who_wrote(line: &[u8]) -> By {
    /// In a text, there are strokes before the quotes.
    const SIGN: &[u8] = br#""entrypoint":""#;
    match memmem::find(line, SIGN) {
        Some(at) if line[at + SIGN.len()..].starts_with(b"sdk-cli\"") => By::Program,
        Some(_) => By::Person,
        None => By::Unknown,
    }
}

pub(crate) fn take(talk: &mut Talk, open: &mut Open, line: &[u8]) {
    if talk.by == By::Unknown {
        talk.by = who_wrote(line);
    }
    let all = told(line);
    // What a program asks may look like something that Claude Code put there.
    if all.is_empty()
        && talk.pieces.is_empty()
        && talk.by == By::Program
        && let Some(question) = handed(line)
    {
        talk.at(question.at);
        talk.ask(question.at, &question.text);
    }
    for told in all {
        match told {
            Told::Said(piece) => {
                talk.at(piece.at);
                match piece.by {
                    Speaker::Person => talk.ask(piece.at, &piece.text),
                    Speaker::Claude => talk.say(piece.at, &piece.text),
                }
            }
            Told::Began { id, at, step } => {
                talk.at(at);
                talk.answered = false;
                let place = step.map(|step| {
                    talk.pieces.push(Piece::Did(Did {
                        at,
                        deed: step.deed,
                        about: step.about,
                        purpose: step.purpose,
                        failed: false,
                        file: None,
                    }));
                    talk.busy = true;
                    talk.pieces.len() - 1
                });
                open.insert(id, place);
            }
            Told::Ended { id, failed } => {
                if let Some(Some(place)) = open.remove(&id)
                    && let Some(Piece::Did(did)) = talk.pieces.get_mut(place)
                {
                    did.failed = failed;
                }
                talk.busy &= open.values().any(Option::is_some);
            }
            Told::Over => {
                open.clear();
                talk.end(true);
            }
        }
    }
    if talk.folder.is_none() {
        talk.folder = claude::folder_of(line);
    }
}

#[cfg(test)]
mod tests {
    use assistants::Assistant;

    use crate::{By, Deed, Name, Piece, Reader};

    const ID: &str = "3f2b8c1e-0000-4000-8000-123456789abc";

    fn line(second: u32, kind: &str, message: &str) -> String {
        format!(
            r#"{{"type":"{kind}","cwd":"/home/me/site","timestamp":"2027-01-01T10:00:{second:02}.000Z","message":{message}}}"#
        ) + "\n"
    }

    #[test]
    fn a_question_of_a_program_may_look_like_anything() {
        let asks = |by: &str, content: &str| {
            let home = tempfile::tempdir().expect("a folder");
            let folder = home.path().join("projects/x");
            std::fs::create_dir_all(&folder).expect("made");
            let file = folder.join(format!("{ID}.jsonl"));
            let text = line(1, "user", content);
            let text = text.replacen('{', &format!(r#"{{"entrypoint":"{by}","#), 1);
            std::fs::write(&file, text).expect("written");
            let name = Name::new(Assistant::Claude, home.path().into(), ID).expect("a name");
            let mut reader = Reader::open(&name, file);
            reader.look().expect("read");
            (reader.talk().by, reader.talk().question().to_owned())
        };
        let task = r#"{"content":"<task>Look at it</task>"}"#;
        let wanted = (By::Program, "<task>Look at it</task>".to_owned());
        assert_eq!(asks("sdk-cli", task), wanted);
        assert_eq!(asks("cli", task), (By::Person, String::new()));
        let command = r#"{"content":"<command-message>review</command-message>\n<command-name>/review</command-name>\n<command-args>12 fast</command-args>"}"#;
        let wanted = (By::Program, "/review 12 fast".to_owned());
        assert_eq!(asks("sdk-cli", command), wanted);
    }

    #[test]
    fn a_conversation_is_read_while_it_goes_on() {
        let home = tempfile::tempdir().expect("a folder");
        let folder = home.path().join("projects/x");
        std::fs::create_dir_all(&folder).expect("made");
        let file = folder.join(format!("{ID}.jsonl"));
        let begun = line(1, "user", r#"{"content":"Which one is clearer?"}"#)
            + &line(
                2,
                "assistant",
                r#"{"stop_reason":"tool_use","content":[{"type":"tool_use","id":"a","name":"Bash","input":{"command":"npm test","description":"Run the tests"}},{"type":"tool_use","id":"b","name":"TodoWrite","input":{}}]}"#,
            );
        std::fs::write(&file, &begun).expect("written");
        let name = Name::new(Assistant::Claude, home.path().into(), ID).expect("a name");
        let mut reader = Reader::open(&name, name.file().expect("a file"));
        reader.look().expect("read");
        let talk = reader.talk();
        assert_eq!(talk.question(), "Which one is clearer?");
        // On Windows, such a path is none.
        let site = Some(std::path::Path::new("/home/me/site")).filter(|site| site.is_absolute());
        assert_eq!(talk.folder.as_deref(), site);
        assert!(talk.busy && !talk.answered);
        let ended = r#"{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true}]}"#;
        let said = r#"{"stop_reason":"end_turn","content":[{"type":"text","text":"The second."}]}"#;
        let text = begun + &line(3, "user", ended) + &line(4, "assistant", said);
        std::fs::write(&file, text).expect("written");
        reader.look().expect("read");
        let talk = reader.talk();
        assert!(talk.answered && !talk.busy);
        assert_eq!(talk.answer(), "The second.");
        assert_eq!((talk.began, talk.last), (1_798_797_601, 1_798_797_604));
        let Piece::Did(did) = &talk.pieces[1] else {
            panic!("no step");
        };
        assert_eq!((did.deed, &*did.about), (Deed::Command, "npm test"));
        assert_eq!((&*did.purpose, did.failed), ("Run the tests", true));
    }
}
