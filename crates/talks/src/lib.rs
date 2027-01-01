//! Conversations of Claude Code, Codex and Antigravity, all in one shape.
//!
//! What they write down about them is documented nowhere, so whatever is missing,
//! damaged or different is simply not known. Nothing here writes to their files.

mod antigravity;
mod claude_code;
mod codex;
mod limits;
mod reader;
mod told;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use assistants::Assistant;
pub use claude::{Deed, Done, LastWords, Latest, Message, Reply, Saved, Step};

pub use claude_code::who_wrote;
pub use limits::{Limit, Window, ask_antigravity, limits_of_codex};
pub use reader::{Part, Reader, began, goes_on_from, read_from, there};
pub use told::{done_since, first_asked, last_words, messages, replies, turns};

/// Which conversation: whose, where that program keeps its things, and its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name {
    /// The program.
    pub assistant: Assistant,
    /// The folder where it keeps its things.
    pub home: PathBuf,
    /// What it calls the conversation, safe to put into a command.
    pub id: String,
}

impl Name {
    /// Nothing for a name that could be something else, and for programs that
    /// can't be read.
    #[must_use]
    pub fn new(assistant: Assistant, home: PathBuf, id: &str) -> Option<Self> {
        (is_read(assistant) && claude::is_safe(id)).then(|| Self {
            assistant,
            home,
            id: id.to_owned(),
        })
    }

    /// Its file, if there is one.
    #[must_use]
    pub fn file(&self) -> Option<PathBuf> {
        match self.assistant {
            Assistant::Claude => claude::file_of(&self.home, &self.id),
            Assistant::Codex => codex::file_of(&self.home, &self.id),
            Assistant::Antigravity => antigravity::file_of(&self.home, &self.id),
            _ => None,
        }
    }
}

/// Whether the conversations of a program can be read.
#[must_use]
pub fn is_read(assistant: Assistant) -> bool {
    matches!(
        assistant,
        Assistant::Claude | Assistant::Codex | Assistant::Antigravity
    )
}

/// Where a program keeps its things unless it was told otherwise. `home` is the
/// person's own folder.
#[must_use]
pub fn usual_home(assistant: Assistant, home: &Path) -> Option<PathBuf> {
    match assistant {
        Assistant::Claude => Some(home.join(".claude")),
        Assistant::Codex => Some(home.join(".codex")),
        Assistant::Antigravity => Some(home.join(".gemini").join("antigravity-cli")),
        _ => None,
    }
}

/// All conversations that a program keeps in a folder, each with its file.
#[must_use]
pub fn all(assistant: Assistant, home: &Path) -> Vec<(Name, PathBuf)> {
    let found = match assistant {
        Assistant::Claude => claude::conversations(home)
            .into_iter()
            .map(|saved| (saved.id, saved.file))
            .collect(),
        Assistant::Codex => codex::all(home),
        Assistant::Antigravity => antigravity::all(home),
        _ => Vec::new(),
    };
    let named = |(id, file): (String, _)| Some((Name::new(assistant, home.into(), &id)?, file));
    found.into_iter().filter_map(named).collect()
}

/// The same with how long each file is, and when it last changed.
#[must_use]
pub fn saved(assistant: Assistant, home: &Path) -> Vec<(Name, Saved)> {
    if assistant == Assistant::Claude {
        let saved = claude::conversations(home).into_iter();
        let named =
            saved.filter_map(|one| Some((Name::new(assistant, home.into(), &one.id)?, one)));
        return named.collect();
    }
    let all = all(assistant, home).into_iter();
    all.filter_map(|(name, file)| {
        let facts = std::fs::metadata(&file).ok()?;
        let changed = facts.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        let saved = Saved {
            id: name.id.clone(),
            file,
            size: facts.len(),
            changed: changed.as_secs().try_into().ok()?,
        };
        Some((name, saved))
    })
    .collect()
}

/// What a program calls its conversations. Claude Code tells it in the conversation
/// itself.
#[must_use]
pub fn titles(assistant: Assistant, home: &Path) -> HashMap<String, String> {
    match assistant {
        Assistant::Codex => codex::titles(home),
        Assistant::Antigravity => antigravity::titles(home),
        _ => HashMap::new(),
    }
}

/// Something that a person typed at the prompt of a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typed {
    /// When, in seconds since 1970.
    pub at: i64,
    /// In which conversation. Antigravity doesn't tell it of the first message.
    pub conversation: Option<String>,
    /// Where the program ran, if it tells.
    pub folder: Option<PathBuf>,
}

/// What a person typed at the prompts of a program. Claude Code isn't asked.
#[must_use]
pub fn typed(assistant: Assistant, home: &Path) -> Vec<Typed> {
    match assistant {
        Assistant::Codex => codex::typed(home),
        Assistant::Antigravity => antigravity::typed(home),
        _ => Vec::new(),
    }
}

/// When a person began a conversation at a prompt, each time in seconds since
/// 1970. Only Antigravity tells which messages were the first.
#[must_use]
pub fn typed_first(assistant: Assistant, home: &Path) -> Vec<i64> {
    if assistant != Assistant::Antigravity {
        return Vec::new();
    }
    let typed = antigravity::typed(home).into_iter();
    let first = typed.filter(|typed| typed.conversation.is_none());
    first.map(|typed| typed.at).collect()
}

/// The conversation that a file belongs to which a program holds open.
#[must_use]
pub fn held_in(assistant: Assistant, file: &Path) -> Option<(PathBuf, String)> {
    match assistant {
        Assistant::Codex => codex::held_in(file),
        Assistant::Antigravity => antigravity::held_in(file),
        _ => None,
    }
}

/// The conversation that is in front in a program, by the files it holds open. It may
/// keep others open from before. Only Antigravity tells it like this.
#[must_use]
pub fn in_front(assistant: Assistant, held: &[PathBuf]) -> Option<(PathBuf, String)> {
    match assistant {
        Assistant::Antigravity => held.iter().find_map(|file| antigravity::in_front(file)),
        _ => None,
    }
}

/// Who reads a line at a prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    /// Bash, and shells like it.
    Bash,
    /// PowerShell, also the old one of Windows.
    PowerShell,
}

/// What to type at a prompt to go on with a conversation. `home` is the person's
/// own folder, `folder` the one the conversation belongs to, and `here` the one the
/// shell is in. `None` when that can't be typed safely.
#[must_use]
pub fn go_on_line(
    name: &Name,
    home: &Path,
    folder: &Path,
    here: &Path,
    shell: Shell,
) -> Option<String> {
    if !claude::is_safe(&name.id) {
        return None;
    }
    let is_usual = usual_home(name.assistant, home).as_ref() == Some(&name.home);
    if shell == Shell::PowerShell {
        return for_powershell(name, is_usual, folder, here);
    }
    let start = match name.assistant {
        Assistant::Claude => {
            return claude::resume_line(&name.home, home, folder, here, &name.id);
        }
        // The shell may have another one set.
        Assistant::Codex if is_usual => "env -u CODEX_HOME codex resume".to_owned(),
        Assistant::Codex => format!("CODEX_HOME={} codex resume", claude::quoted(&name.home)?),
        // It can't be told another place.
        Assistant::Antigravity if is_usual => "agy --conversation".to_owned(),
        _ => return None,
    };
    let go = if folder == here {
        String::new()
    } else {
        format!("cd {} && ", claude::quoted(folder)?)
    };
    Some(format!("{go}{start} {}", name.id))
}

/// The same line for PowerShell, which sets a variable only for the whole session.
fn for_powershell(name: &Name, is_usual: bool, folder: &Path, here: &Path) -> Option<String> {
    let (variable, start) = match name.assistant {
        Assistant::Claude => (Some("CLAUDE_CONFIG_DIR"), "claude --resume"),
        Assistant::Codex => (Some("CODEX_HOME"), "codex resume"),
        Assistant::Antigravity if is_usual => (None, "agy --conversation"),
        _ => return None,
    };
    let mut line = String::new();
    if folder != here {
        // If that fails, the rest is not run.
        let folder = in_powershell(folder)?;
        line = format!("Set-Location -LiteralPath {folder} -ErrorAction Stop; ");
    }
    if let Some(variable) = variable {
        // The shell may have another one set.
        line += &if is_usual {
            format!("Remove-Item Env:{variable} -ErrorAction Ignore; ")
        } else {
            format!("$env:{variable} = {}; ", in_powershell(&name.home)?)
        };
    }
    Some(format!("{line}{start} {}", name.id))
}

/// A path as PowerShell reads it back unchanged. It takes the round quotes for
/// straight ones. `None` when that can't be typed safely.
fn in_powershell(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    // A line break would run the line too early.
    if path.contains(char::is_control) {
        return None;
    }
    let mut whole = String::from("'");
    for letter in path.chars() {
        if matches!(letter, '\'' | '\u{2018}'..='\u{201b}') {
            whole.push(letter);
        }
        whole.push(letter);
    }
    whole.push('\'');
    Some(whole)
}

/// Something that was said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    /// When, in seconds since 1970. 0 when that is not known.
    pub at: i64,
    /// What, mostly as Markdown.
    pub text: String,
    /// Where its line ends in the record. No other message has the same place.
    pub place: u64,
}

/// Something that was done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Did {
    /// When, as above.
    pub at: i64,
    /// What kind it is.
    pub deed: Deed,
    /// With what: a command, the name of a file, a question.
    pub about: String,
    /// What it says that is for. Mostly empty.
    pub purpose: String,
    /// It did not work.
    pub failed: bool,
    /// The file it wrote to, where the record tells.
    pub file: Option<PathBuf>,
}

/// A piece of a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// What it was asked.
    Asked(Words),
    /// What it said.
    Said(Words),
    /// What it did.
    Did(Did),
}

/// Who began a conversation, as its program tells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    /// It doesn't tell, or not clearly.
    #[default]
    Unknown,
    /// A person, at a prompt or in an editor.
    Person,
    /// A command that was given the question.
    Program,
    /// Another conversation of the same program, for a helper.
    Itself,
}

/// A conversation as far as it has come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Talk {
    /// Who began it. Antigravity doesn't tell in the conversation itself.
    pub by: By,
    /// The folder it works in.
    pub folder: Option<PathBuf>,
    /// When it began, in seconds since 1970. 0 when that is not known.
    pub began: i64,
    /// When the last of it was written.
    pub last: i64,
    /// Everything in it, the oldest first.
    pub pieces: Vec<Piece>,
    /// The last question has its final answer.
    pub answered: bool,
    /// What the program says went wrong since the last question. Mostly empty.
    pub trouble: String,
    /// The last step in `pieces` is not over.
    pub busy: bool,
    /// Which of `pieces` is the first step that is not over. If it waits for the
    /// person, it is about this one.
    pub open: Option<usize>,
    /// How much of what fits into it is used, in percent, where the record tells.
    pub full: Option<u8>,
    /// Where the line ends that was read last.
    pub place: u64,
}

impl Talk {
    /// What it was asked first.
    #[must_use]
    pub fn question(&self) -> &str {
        let mut asked = self.pieces.iter().filter_map(|piece| match piece {
            Piece::Asked(words) => Some(&*words.text),
            _ => None,
        });
        asked.next().unwrap_or_default()
    }

    /// The final answer to the last question, or nothing yet.
    #[must_use]
    pub fn answer(&self) -> &str {
        let said = self.pieces.iter().rev().map_while(|piece| match piece {
            Piece::Asked(_) => None,
            Piece::Said(words) => Some(&*words.text),
            Piece::Did(_) => Some(""),
        });
        let mut said = said.filter(|said| !said.is_empty());
        said.next().filter(|_| self.answered).unwrap_or_default()
    }

    fn ask(&mut self, at: i64, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.wait();
        self.pieces.push(Piece::Asked(Words {
            at,
            text: text.to_owned(),
            place: self.place,
        }));
    }

    fn say(&mut self, at: i64, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            self.busy = false;
            self.pieces.push(Piece::Said(Words {
                at,
                text: text.to_owned(),
                place: self.place,
            }));
        }
    }

    /// There is something to answer.
    fn wait(&mut self) {
        self.answered = false;
        self.busy = false;
        self.trouble.clear();
    }

    /// Nothing more comes.
    fn end(&mut self, answered: bool) {
        self.answered = answered;
        self.busy = false;
    }

    /// Notes a moment at which something was written.
    fn at(&mut self, time: i64) {
        if time > 0 {
            if self.began == 0 {
                self.began = time;
            }
            self.last = self.last.max(time);
        }
    }
}

/// The name of a file at the end of a path of any system.
fn file_name(path: &str) -> String {
    let path = path.trim_end_matches(['/', '\\']);
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0199c001-0000-7000-8000-000000000001";

    fn line(assistant: Assistant, own: &str, folder: &str) -> Option<String> {
        let name = Name::new(assistant, own.into(), ID).expect("a name");
        go_on_line(
            &name,
            Path::new("/home/me"),
            Path::new(folder),
            Path::new("/a"),
            Shell::Bash,
        )
    }

    #[test]
    fn powershell_gets_a_line_that_it_understands() {
        let line = |assistant, own: &str, folder: &str| {
            let name = Name::new(assistant, own.into(), ID).expect("a name");
            let (home, folder) = (Path::new("/home/me"), Path::new(folder));
            go_on_line(&name, home, folder, Path::new("/a"), Shell::PowerShell)
        };
        use Assistant::{Antigravity, Claude, Codex};
        assert_eq!(
            line(Codex, "/home/me/.codex", "/a"),
            Some(format!(
                "Remove-Item Env:CODEX_HOME -ErrorAction Ignore; codex resume {ID}"
            ))
        );
        assert_eq!(
            line(Claude, "/home/me/it's", "/b’c $x"),
            Some(format!(
                "Set-Location -LiteralPath '/b’’c $x' -ErrorAction Stop; \
                 $env:CLAUDE_CONFIG_DIR = '/home/me/it''s'; claude --resume {ID}"
            ))
        );
        assert_eq!(
            line(Antigravity, "/home/me/.gemini/antigravity-cli", "/a"),
            Some(format!("agy --conversation {ID}"))
        );
        assert_eq!(line(Antigravity, "/other", "/a"), None);
        assert_eq!(line(Codex, "/home/me/.codex", "/b\nrm x"), None);
    }

    #[test]
    fn each_goes_on_with_its_own_command() {
        use Assistant::{Antigravity, Claude, Codex};
        assert_eq!(
            line(Codex, "/home/me/.codex", "/a"),
            Some(format!("env -u CODEX_HOME codex resume {ID}"))
        );
        assert_eq!(
            line(Codex, "/home/me/it's", "/b c"),
            Some(format!(
                r"cd '/b c' && CODEX_HOME='/home/me/it'\''s' codex resume {ID}"
            ))
        );
        assert_eq!(
            line(Antigravity, "/home/me/.gemini/antigravity-cli", "/a"),
            Some(format!("agy --conversation {ID}"))
        );
        // It can't be told where that would be.
        assert_eq!(line(Antigravity, "/other", "/a"), None);
        assert_eq!(
            line(Claude, "/home/me/.claude", "/a"),
            Some(format!("env -u CLAUDE_CONFIG_DIR claude --resume {ID}"))
        );
        // A line break would run it too early.
        assert_eq!(line(Codex, "/home/me/.codex", "/b\nrm x"), None);
        let unsafe_name = Name {
            assistant: Codex,
            home: "/home/me/.codex".into(),
            id: "x; rm -rf y".into(),
        };
        let here = Path::new("/a");
        assert_eq!(
            go_on_line(&unsafe_name, Path::new("/home/me"), here, here, Shell::Bash),
            None
        );
    }
}
