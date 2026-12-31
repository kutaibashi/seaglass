//! What changed in a folder that Git keeps: the files, and their lines.
//!
//! The `git` program is asked. It only reads here: it takes no lock, and runs
//! nothing that the project itself names.

pub mod code;
mod git;
mod patch;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use git::Git;

/// More files are not listed.
const MOST_FILES: usize = 500;
/// Of all lines together, in bytes. The rest of the files comes without them.
const MOST_LINES: usize = 4_000_000;
/// Of a file that Git does not know yet, in bytes.
const LONGEST: u64 = 1_000_000;

/// What the files are compared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Against {
    /// The last commit.
    Commit,
    /// The commit from that time.
    Then(SystemTime),
}

/// What happened to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its content or its mode.
    Changed,
    /// It was not there before.
    New,
    /// It is not there any more.
    Gone,
    /// It has another name now.
    Renamed,
}

/// What happened to a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Nothing. It stands next to one that changed.
    Same,
    /// It was not there before.
    Added,
    /// It is not there any more.
    Removed,
}

/// A line of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// What happened to it.
    pub mark: Mark,
    /// Its number, counted from 1: before for one that is gone, else now.
    pub number: u32,
    /// Its text, safe to show.
    pub text: String,
}

/// A file that changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Its path below the root.
    pub path: String,
    /// The one before, when it was renamed.
    pub before: Option<String>,
    /// What happened to it.
    pub kind: Kind,
    /// How many lines are new.
    pub added: u32,
    /// How many are gone.
    pub removed: u32,
    /// It is no text.
    pub binary: bool,
    /// Its lines in groups, each with a few that stayed around it.
    pub parts: Vec<Vec<Line>>,
    /// There are more lines than those.
    pub cut: bool,
}

/// Everything that changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// The folder that Git keeps.
    pub root: PathBuf,
    /// The files, by their paths.
    pub files: Vec<Change>,
    /// There are more files than those.
    pub cut: bool,
}

/// Why there is nothing to say.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// The `git` program is not installed.
    #[error("git is not installed")]
    NoGit,
    /// Git does not keep this folder.
    #[error("the folder is not kept by git")]
    NotKept,
    /// It belongs to somebody else, so Git does not read it.
    #[error("the folder belongs to another user")]
    Foreign,
    /// Git could not say.
    #[error("git failed")]
    Failed,
}

/// Looks what changed in the project that a folder belongs to.
///
/// # Errors
///
/// When Git has nothing to say about it.
pub fn changes(folder: &Path, against: Against) -> Result<Changes, Problem> {
    look(folder, against, true)
}

/// The same since the last commit, but only how many lines each file has, and
/// not which. That is quicker.
///
/// # Errors
///
/// When Git has nothing to say about it.
pub fn numbers(folder: &Path) -> Result<Changes, Problem> {
    look(folder, Against::Commit, false)
}

/// The files that belong to a project, from its top on: those Git keeps and new
/// ones, without what it was told to ignore. A project that is all of `home` is
/// none: whoever keeps their settings that way has everything else there, too.
///
/// # Errors
///
/// When Git has nothing to say about it.
pub fn belonging(folder: &Path, home: &Path) -> Result<(PathBuf, Vec<String>), Problem> {
    let git = Git::of(folder)?;
    if git.root == home {
        return Err(Problem::NotKept);
    }
    let files = git.files()?;
    Ok((git.root, files))
}

fn look(folder: &Path, against: Against, lines: bool) -> Result<Changes, Problem> {
    let git = Git::of(folder)?;
    let base = git.base(against)?;
    let (list, all) = git.list(&base)?;
    let mut files = patch::files(&list).ok_or(Problem::Failed)?;
    if lines {
        let (text, whole) = git.patch(&base, MOST_LINES)?;
        patch::fill(&mut files, &text, whole);
    }
    let since = match against {
        Against::Commit => None,
        Against::Then(time) => Some(time),
    };
    files.extend(git.unknown(since, LONGEST, lines)?);
    files.sort_by(|one, other| one.path.cmp(&other.path));
    // A file that Git was told to forget is gone for it, and new.
    let cut = !all || files.len() > MOST_FILES;
    files.truncate(MOST_FILES);
    Ok(Changes {
        root: git.root,
        files,
        cut,
    })
}
