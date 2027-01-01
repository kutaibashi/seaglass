//! Conversations of Claude Code.

use claude::{Speaker, Told, told};

use crate::reader::Open;
use crate::{Did, Piece, Talk};

pub(crate) fn take(talk: &mut Talk, open: &mut Open, line: &[u8]) {
    for told in told(line) {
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

    use crate::{Deed, Name, Piece, Reader};

    const ID: &str = "3f2b8c1e-0000-4000-8000-123456789abc";

    fn line(second: u32, kind: &str, message: &str) -> String {
        format!(
            r#"{{"type":"{kind}","cwd":"/home/me/site","timestamp":"2027-01-01T10:00:{second:02}.000Z","message":{message}}}"#
        ) + "\n"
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
        assert_eq!(talk.folder.as_deref(), Some("/home/me/site".as_ref()));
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
