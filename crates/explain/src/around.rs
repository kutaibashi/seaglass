//! Where a line runs, and where it goes to before each of its commands.
//!
//! What can't be known without running it is never guessed.

use std::path::{Component, Path, PathBuf};

use crate::line::{Join, Step, Word};

/// Where a line is about to run.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    /// The folder the shell is in.
    pub folder: &'a Path,
    /// The home folder of the person.
    pub home: &'a Path,
    /// Whether there is a folder at a place.
    pub is_folder: &'a dyn Fn(&Path) -> bool,
    /// How long the file at a place is. None if there is none.
    pub length: &'a dyn Fn(&Path) -> Option<u64>,
    /// The files and folders for which a path with a pattern in its last part
    /// stands. None of them if they can't be known.
    pub stands_for: &'a dyn Fn(&Path) -> Vec<PathBuf>,
}

/// Where a word leads from a folder, with its patterns still in it.
pub(crate) fn path_of(word: &Word, folder: Option<&Path>, home: &Path) -> Option<PathBuf> {
    let text = plain(word)?;
    // The shell makes several words of it.
    if text.contains('{') {
        return None;
    }
    match text.strip_prefix('~') {
        Some("") => Some(home.to_owned()),
        Some(rest) if rest.starts_with('/') => Some(home.join(rest.trim_start_matches('/'))),
        _ if text.starts_with('/') => Some(PathBuf::from(text)),
        _ => folder.map(|folder| folder.join(text)),
    }
}

/// What the shell makes of a word. Of all it puts in place of something, only the
/// home folder is known.
fn plain(word: &Word) -> Option<String> {
    if !word.computed {
        return Some(word.text.clone());
    }
    let rest = ["$HOME", "${HOME}"]
        .iter()
        .find_map(|name| word.text.strip_prefix(name))?;
    let ends = rest.is_empty() || rest.starts_with('/');
    (ends && !rest.contains(['$', '`'])).then(|| format!("~{rest}"))
}

/// A path without `.` and `..`.
pub(crate) fn straight(path: &Path) -> PathBuf {
    let mut straight = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                straight.pop();
            }
            _ => straight.push(part),
        }
    }
    straight
}

/// What is known within the same round brackets.
#[derive(Clone, Debug)]
struct Scope {
    /// The folder, if it is known.
    now: Option<PathBuf>,
    /// The one before the last `cd`.
    before: Option<PathBuf>,
    /// The one where the commands joined by `&&` and `||` began.
    start: Option<PathBuf>,
    /// Among these, nothing but `cd` came so far, and it went well.
    sure: bool,
    /// One of these went elsewhere, and perhaps didn't come to run.
    moved: bool,
    /// How the last command is joined to the next.
    joined: Join,
}

impl Scope {
    fn at(folder: Option<PathBuf>) -> Self {
        Self {
            now: folder.clone(),
            before: folder.clone(),
            start: folder,
            sure: true,
            moved: false,
            joined: Join::Then,
        }
    }

    /// The next command only runs if the `cd` before it fails, which it doesn't.
    fn is_skipped(&self) -> bool {
        self.joined == Join::Or && self.sure
    }

    fn here(&self) -> Option<&Path> {
        let folder = if self.is_skipped() {
            &self.before
        } else {
            &self.now
        };
        folder.as_deref()
    }
}

/// Follows a line from folder to folder.
pub(crate) struct Way<'a> {
    around: &'a Around<'a>,
    scope: Scope,
    /// What was known outside of the brackets that are open.
    outside: Vec<Scope>,
    /// How many conditions and loops are open. What stands in them may not run.
    perhaps: usize,
}

impl<'a> Way<'a> {
    /// Begins in a folder, if it is known.
    pub(crate) fn new(folder: Option<PathBuf>, around: &'a Around<'a>) -> Self {
        Self {
            around,
            scope: Scope::at(folder),
            outside: Vec::new(),
            perhaps: 0,
        }
    }

    /// The folder in which a command runs. None if that can't be known. After it,
    /// [`Way::leave`] has to follow.
    pub(crate) fn enter(&mut self, step: &Step) -> Option<PathBuf> {
        let scope = &mut self.scope;
        match scope.joined {
            Join::And | Join::Pipe => {}
            Join::Or if !scope.moved => {}
            Join::Or => scope.now = None,
            // It ran in a shell of its own.
            Join::Behind => *scope = Scope::at(scope.start.take()),
            _ => {
                let known = !scope.moved;
                *scope = Scope::at(scope.now.take().filter(|_| known));
            }
        }
        for _ in 0..step.brackets.0 {
            let inside = Scope::at(self.scope.here().map(Path::to_owned));
            self.outside
                .push(std::mem::replace(&mut self.scope, inside));
        }
        self.scope.here().map(Path::to_owned)
    }

    /// Goes on behind a command. `words` are its words without `sudo` and the like.
    pub(crate) fn leave(&mut self, step: &Step, words: &[Word]) {
        let first = step.words.first().map_or("", |word| word.text.as_str());
        self.perhaps += usize::from(matches!(
            first,
            "if" | "while" | "until" | "for" | "case" | "select"
        ));
        let perhaps = self.perhaps > 0;
        if matches!(first, "fi" | "done" | "esac") {
            self.perhaps = self.perhaps.saturating_sub(1);
        }
        let scope = &mut self.scope;
        let joined = step.leads.unwrap_or(Join::Then);
        // In a pipe, each command has a shell of its own.
        let alone = scope.joined != Join::Pipe && joined != Join::Pipe;
        if !(alone && moves(words)) {
            scope.sure = false;
        } else if !scope.is_skipped() {
            let target = target(words, scope.now.as_deref(), self.around)
                .filter(|_| scope.joined != Join::Or && !perhaps);
            scope.moved |= !scope.sure;
            scope.sure &= target.is_some();
            scope.before = std::mem::replace(&mut scope.now, target);
        }
        scope.joined = joined;
        for _ in 0..step.brackets.1 {
            if let Some(outside) = self.outside.pop() {
                self.scope = Scope {
                    sure: false,
                    joined,
                    ..outside
                };
            }
        }
    }
}

/// Whether a command goes to another folder.
fn moves(words: &[Word]) -> bool {
    let first = words.iter().map(|word| word.text.as_str()).find(|word| {
        !matches!(
            *word,
            "{" | "if"
                | "then"
                | "elif"
                | "else"
                | "while"
                | "until"
                | "do"
                | "!"
                | "command"
                | "builtin"
        )
    });
    matches!(first, Some("cd" | "pushd" | "popd"))
}

/// Where a plain `cd` leads.
fn target(words: &[Word], folder: Option<&Path>, around: &Around) -> Option<PathBuf> {
    let (first, rest) = words.split_first()?;
    if first.text != "cd" {
        return None;
    }
    let options = (rest.iter())
        .take_while(|word| matches!(word.text.as_str(), "-L" | "-P" | "--"))
        .count();
    let path = match &rest[options..] {
        [] => around.home.to_owned(),
        [name] if name.text != "-" && !name.pattern => {
            straight(&path_of(name, folder, around.home)?)
        }
        _ => return None,
    };
    (around.is_folder)(&path).then_some(path)
}

// Bash has only the paths of Linux.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::line::read;

    /// The folder in which each command of a line runs, from `/w` on.
    fn folders(line: &str) -> Vec<String> {
        let around = Around {
            folder: Path::new("/w"),
            home: Path::new("/home/me"),
            is_folder: &|path| !path.ends_with("missing"),
            length: &|_| None,
            stands_for: &|_| Vec::new(),
        };
        let mut way = Way::new(Some(around.folder.to_owned()), &around);
        (read(line).steps.iter())
            .map(|step| {
                let here = way.enter(step);
                way.leave(step, &step.words);
                here.map_or("?".to_owned(), |path| path.to_string_lossy().into_owned())
            })
            .collect()
    }

    fn last(line: &str) -> String {
        folders(line).pop().unwrap_or_default()
    }

    #[test]
    fn a_plain_cd_is_followed() {
        for (line, folder) in [
            ("ls", "/w"),
            ("cd a && ls", "/w/a"),
            ("cd a; ls", "/w/a"),
            ("cd a\nls", "/w/a"),
            ("cd a/b/../c && ls", "/w/a/c"),
            ("cd 'my files' && ls", "/w/my files"),
            ("cd .. && ls", "/"),
            ("cd /etc && ls", "/etc"),
            ("cd && ls", "/home/me"),
            ("cd ~/x && ls", "/home/me/x"),
            ("cd \"$HOME/x\" && ls", "/home/me/x"),
            ("cd -- a && cd b && ls", "/w/a/b"),
            ("cd a || exit; ls", "/w/a"),
            ("cd a && ls || ls", "/w/a"),
            ("mkdir b && cd a && ls", "/w/a"),
        ] {
            assert_eq!(last(line), folder, "{line}");
        }
    }

    #[test]
    fn what_goes_elsewhere_for_itself_changes_nothing() {
        for (line, folder) in [
            ("(cd a && ls); ls", "/w"),
            ("(cd a && ls) && ls", "/w"),
            ("cd a && (cd b; ls); ls", "/w/a"),
            ("cd a & ls", "/w"),
            ("cd a | ls", "/w"),
            // It runs only where the first can't go.
            ("cd a || ls", "/w"),
        ] {
            assert_eq!(last(line), folder, "{line}");
        }
        assert_eq!(folders("(cd a && ls); ls"), ["/w", "/w/a", "/w"]);
        assert_eq!(last("(ls); cd a; ls"), "/w/a");
    }

    #[test]
    fn where_nobody_knows_nothing_is_guessed() {
        for line in [
            "cd \"$X\" && ls",
            "cd $(pwd) && ls",
            "cd - && ls",
            "cd a* && ls",
            "cd {a,b} && ls",
            "cd a b; ls",
            "cd $HOMES; ls",
            "cd missing; ls",
            "pushd a; ls",
            "popd; ls",
            "command cd a; ls",
            "test -d a && cd a; ls",
            "test -d a || cd a && ls",
            "test -d a && cd a || ls",
            "for x in *; do cd $x; ls",
            "for x in *; do ls; cd a; done; ls",
            "if cd a; then ls",
        ] {
            assert_eq!(last(line), "?", "{line}");
        }
    }
}
