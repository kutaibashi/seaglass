//! Runs `git`, so that it changes nothing and runs nothing of the project.

use std::ffi::OsString;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::patch::{self, is_binary};
use crate::{Against, Change, Kind, Mark, Problem};

/// Of the list of files, in bytes.
const LONGEST_LIST: usize = 4_000_000;

/// How a comparison is asked for, whatever the settings say.
const PLAINLY: [&str; 8] = [
    "diff",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--find-renames",
    // Their own settings could name programs, too.
    "--ignore-submodules=dirty",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// A folder that Git keeps.
pub(crate) struct Git {
    pub(crate) root: PathBuf,
    /// Settings that go with every question.
    settings: Vec<(OsString, &'static str)>,
}

/// A name as Git tells it, which is in bytes on Linux and always a text on Windows.
fn named(name: &[u8]) -> OsString {
    #[cfg(unix)]
    let name = std::os::unix::ffi::OsStringExt::from_vec(name.to_vec());
    #[cfg(windows)]
    let name = String::from_utf8_lossy(name).into_owned().into();
    name
}

/// A question to Git about a folder.
fn ask(folder: &Path) -> Command {
    let mut git = processes::quiet("git");
    git.arg("-C").arg(folder);
    git.args(["--no-optional-locks", "--literal-pathspecs"]);
    git.args(["-c", "core.fsmonitor=false", "-c", "core.quotePath=false"]);
    // The terminal may have been started from a hook of another project.
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"GIT_") {
            git.env_remove(name);
        }
    }
    git.env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    git
}

impl Git {
    /// Finds out what a folder belongs to.
    pub(crate) fn of(folder: &Path) -> Result<Self, Problem> {
        let answer = ask(folder)
            .args(["rev-parse", "--show-toplevel"])
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound => Problem::NoGit,
                _ => Problem::Failed,
            })?;
        if !answer.status.success() {
            let why = String::from_utf8_lossy(&answer.stderr);
            return Err(if why.contains("dubious ownership") {
                Problem::Foreign
            } else {
                Problem::NotKept
            });
        }
        let mut root = answer.stdout;
        if root.last() == Some(&b'\n') {
            root.pop();
        }
        let mut git = Self {
            root: named(&root).into(),
            settings: Vec::new(),
        };
        git.settings = git.without_filters()?;
        Ok(git)
    }

    fn ask(&self, words: &[&str]) -> Command {
        let mut git = ask(&self.root);
        // Not as `-c name=value`: a name may hold that sign itself, and then
        // another setting than this one would be changed.
        git.env("GIT_CONFIG_COUNT", self.settings.len().to_string());
        for (index, (name, value)) in self.settings.iter().enumerate() {
            git.env(format!("GIT_CONFIG_KEY_{index}"), name)
                .env(format!("GIT_CONFIG_VALUE_{index}"), value);
        }
        git.args(words);
        git
    }

    /// Turns off the programs that the project's own settings put between its
    /// files and Git. Those of the person, like the one for large files, stay.
    fn without_filters(&self) -> Result<Vec<(OsString, &'static str)>, Problem> {
        let words = [
            "config",
            "--includes",
            "--show-scope",
            "--name-only",
            "-z",
            "--get-regexp",
            r"^filter\.",
        ];
        // It fails when there are none.
        let answer = run(self.ask(&words), LONGEST_LIST)?.said;
        let mut settings = Vec::new();
        let mut words = answer.split(|byte| *byte == 0);
        while let (Some(scope), Some(name)) = (words.next(), words.next()) {
            if !matches!(scope, b"local" | b"worktree") {
                continue;
            }
            let Some(end) = name.iter().rposition(|byte| *byte == b'.') else {
                continue;
            };
            for (what, value) in [("clean", ""), ("process", ""), ("required", "false")] {
                let mut setting = name[..=end].to_vec();
                setting.extend_from_slice(what.as_bytes());
                settings.push((named(&setting), value));
            }
        }
        Ok(settings)
    }

    /// The name of what the files are compared with.
    pub(crate) fn base(&self, against: Against) -> Result<String, Problem> {
        let then;
        let words: &[&str] = match against {
            Against::Commit => &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"],
            Against::Then(time) => {
                let time = time.duration_since(UNIX_EPOCH).unwrap_or_default();
                then = format!("--before={}", time.as_secs());
                &["rev-list", "-1", "--first-parent", &then, "HEAD"]
            }
        };
        let name = |words| {
            let answer = run(self.ask(words), LONGEST_LIST)?.said;
            Ok(String::from_utf8_lossy(&answer).trim().to_owned())
        };
        let commit = name(words)?;
        if !commit.is_empty() {
            return Ok(commit);
        }
        // There was none yet, so everything is new against nothing.
        let nothing = name(&["hash-object", "-t", "tree", "--stdin"])?;
        if nothing.is_empty() {
            return Err(Problem::Failed);
        }
        Ok(nothing)
    }

    /// The files that changed, with the numbers of their lines. Also whether
    /// that is all.
    pub(crate) fn list(&self, base: &str) -> Result<(Vec<u8>, bool), Problem> {
        let mut git = self.ask(&PLAINLY);
        git.args(["--raw", "--numstat", "-z", base, "--"]);
        run(git, LONGEST_LIST)?.all_well()
    }

    /// Their lines, and whether those are all.
    pub(crate) fn patch(&self, base: &str, most: usize) -> Result<(Vec<u8>, bool), Problem> {
        let mut git = self.ask(&PLAINLY);
        git.args(["--patch", "--unified=3", base, "--"]);
        run(git, most)?.all_well()
    }

    /// All files, those that are new and not ignored among them.
    pub(crate) fn files(&self) -> Result<Vec<String>, Problem> {
        let words = [
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ];
        let (answer, _) = run(self.ask(&words), LONGEST_LIST)?.all_well()?;
        let mut names: Vec<_> = answer
            .split(|byte| *byte == 0)
            .filter(|name| !name.is_empty() && !name.ends_with(b"/"))
            .filter_map(|name| String::from_utf8(name.to_vec()).ok())
            .collect();
        names.sort_unstable();
        // One in a merge is told more than once.
        names.dedup();
        Ok(names)
    }

    /// The files that Git does not know yet, except those it was told to
    /// ignore and those that are older than `since`.
    pub(crate) fn unknown(
        &self,
        since: Option<SystemTime>,
        longest: u64,
        lines: bool,
    ) -> Result<Vec<Change>, Problem> {
        let words = ["ls-files", "--others", "--exclude-standard", "-z"];
        let (answer, _) = run(self.ask(&words), LONGEST_LIST)?.all_well()?;
        let mut names: Vec<_> = answer
            .split(|byte| *byte == 0)
            // A project inside of this one is not looked into.
            .filter(|name| !name.is_empty() && !name.ends_with(b"/"))
            .collect();
        names.sort_unstable();
        let is_new = |name: &&[u8]| {
            let about = self.root.join(named(name)).symlink_metadata();
            let changed = about.and_then(|about| about.modified());
            since.is_none_or(|since| changed.is_ok_and(|changed| changed >= since))
        };
        let new = names.into_iter().filter(is_new);
        // One more than are shown, to know that there are more.
        let new = new.take(crate::MOST_FILES + 1);
        let file = |name| {
            let mut file = self.new_file(name, longest);
            if !lines {
                file.parts = Vec::new();
            }
            file
        };
        Ok(new.map(file).collect())
    }

    fn new_file(&self, name: &[u8], longest: u64) -> Change {
        let mut change = Change {
            path: String::from_utf8_lossy(name).into_owned(),
            before: None,
            kind: Kind::New,
            added: 0,
            removed: 0,
            binary: false,
            parts: Vec::new(),
            cut: false,
        };
        let path = self.root.join(named(name));
        // Where a link leads is not looked at, and nothing waits for a pipe.
        let is_file = path.symlink_metadata().is_ok_and(|about| about.is_file());
        let mut bytes = Vec::new();
        let read = |file: File| file.take(longest + 1).read_to_end(&mut bytes);
        if !is_file || File::open(&path).and_then(read).is_err() {
            return change;
        }
        change.cut = bytes.len() as u64 > longest;
        change.binary = is_binary(&bytes);
        if change.binary || bytes.is_empty() {
            return change;
        }
        let text = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
        let lines = text.split(|byte| *byte == b'\n');
        let part: Vec<_> = (1..)
            .zip(lines)
            .map(|(number, line)| patch::line(Mark::Added, number, line))
            .collect();
        change.added = u32::try_from(part.len()).unwrap_or(u32::MAX);
        change.parts = vec![part];
        change
    }
}

/// An answer of Git.
struct Answer {
    said: Vec<u8>,
    /// That is everything.
    whole: bool,
    well: bool,
}

impl Answer {
    /// What it said and whether that is all, unless something went wrong.
    fn all_well(self) -> Result<(Vec<u8>, bool), Problem> {
        // One that nobody listened to any more ended because of that.
        if self.whole && !self.well {
            return Err(Problem::Failed);
        }
        Ok((self.said, self.whole))
    }
}

/// What it says, up to so many bytes.
fn run(mut git: Command, most: usize) -> Result<Answer, Problem> {
    let mut child = git
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| Problem::Failed)?;
    let mut said = Vec::new();
    let limit = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
    let read = child
        .stdout
        .take()
        .map(|output| output.take(limit).read_to_end(&mut said));
    let whole = said.len() <= most;
    said.truncate(most);
    // By now it has said everything, or nobody listens any more.
    let ended = child.wait();
    match (read, ended) {
        (Some(Ok(_)), Ok(ended)) => Ok(Answer {
            said,
            whole,
            well: ended.success(),
        }),
        _ => Err(Problem::Failed),
    }
}
