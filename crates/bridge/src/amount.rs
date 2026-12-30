//! Counts what a command would delete.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use explain::danger::{Amount, Named};

/// Nobody waits longer for a number.
pub(crate) const LONGEST: Duration = Duration::from_millis(150);
const MOST: usize = 20_000;

/// How many files and folders these stand for, with all that is inside. None when
/// that can't be known.
pub(crate) fn amount(files: &[Named]) -> Option<Amount> {
    let end = Instant::now() + LONGEST;
    let mut found = Vec::new();
    for file in files {
        found.extend(paths(file.path.as_deref()?, file.pattern)?);
    }
    // Named twice, it is still deleted only once.
    found.sort();
    let mut amount = Amount::default();
    let mut last: Option<&Path> = None;
    for path in &found {
        if last.is_none_or(|last| !path.starts_with(last)) {
            count(path, end, &mut amount);
            last = Some(path);
        }
    }
    (amount != Amount::default()).then_some(amount)
}

/// The files a path stands for. Patterns are only known in its last part.
pub(crate) fn paths(path: &Path, pattern: bool) -> Option<Vec<PathBuf>> {
    // To look there would sign the person in on another computer.
    if term::leads_away(path) {
        return None;
    }
    if !pattern {
        // What isn't there will not be deleted.
        let there = path.symlink_metadata().is_ok();
        return Some(there.then(|| path.to_owned()).into_iter().collect());
    }
    let (above, pattern) = (path.parent()?, path.file_name()?.to_str()?);
    if above.to_str()?.contains(['*', '?', '[']) || pattern.contains('[') {
        return None;
    }
    let found = std::fs::read_dir(above).ok()?.flatten().filter(|entry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // The shell leaves hidden ones out, unless they are asked for.
        // On Windows, a dot hides nothing.
        let shows = cfg!(windows) || name.starts_with('.') == pattern.starts_with('.');
        shows && fits(&name, pattern)
    });
    Some(found.map(|entry| entry.path()).collect())
}

/// Whether a name fits a pattern with `*` and `?`.
fn fits(name: &str, pattern: &str) -> bool {
    let Some(first) = pattern.chars().next() else {
        return name.is_empty();
    };
    let rest = &pattern[first.len_utf8()..];
    if first == '*' {
        let ends = name.char_indices().map(|(at, _)| at).chain([name.len()]);
        return ends.into_iter().any(|at| fits(&name[at..], rest));
    }
    let mut letters = name.chars();
    let same = letters
        .next()
        .is_some_and(|letter| first == '?' || first == letter);
    same && fits(letters.as_str(), rest)
}

fn count(path: &Path, end: Instant, amount: &mut Amount) {
    if amount.files + amount.folders >= MOST || Instant::now() > end {
        amount.more = true;
        return;
    }
    // A link is deleted, and not what it leads to.
    if !path.symlink_metadata().is_ok_and(|about| about.is_dir()) {
        amount.files += 1;
        return;
    }
    amount.folders += 1;
    for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
        count(&entry.path(), end, amount);
        if amount.more {
            return;
        }
    }
}

// They make a link, which not everybody may do on Windows.
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn told(names: &[&str]) -> Option<(usize, usize)> {
        let room = tempfile::tempdir().expect("a folder");
        let path = room.path();
        std::fs::create_dir_all(path.join("old/deep")).expect("made");
        for file in [
            "a.txt",
            "b.txt",
            ".hidden.txt",
            "old/c",
            "old/deep/d",
            "صورة.png",
        ] {
            std::fs::write(path.join(file), "").expect("written");
        }
        std::os::unix::fs::symlink(path.join("old"), path.join("link")).expect("made");
        let files: Vec<_> = (names.iter())
            .map(|name| Named {
                name: (*name).to_owned(),
                path: (*name != "$X").then(|| path.join(name)),
                pattern: name.contains(['*', '?', '[']),
            })
            .collect();
        let amount = amount(&files)?;
        assert!(!amount.more);
        Some((amount.files, amount.folders))
    }

    #[test]
    fn everything_inside_is_counted() {
        assert_eq!(told(&["old"]), Some((2, 2)));
        assert_eq!(told(&["old/", "a.txt"]), Some((3, 2)));
        assert_eq!(told(&["old/c", "a.txt", "old", "a.txt"]), Some((3, 2)));
        // The link goes, and what it leads to stays.
        assert_eq!(told(&["link"]), Some((1, 0)));
        assert_eq!(told(&["missing"]), None);
    }

    #[test]
    fn patterns_stand_for_what_the_shell_would_find() {
        assert_eq!(told(&["*.txt"]), Some((2, 0)));
        assert_eq!(told(&["?.txt"]), Some((2, 0)));
        assert_eq!(told(&["*"]), Some((6, 2)));
        assert_eq!(told(&["صور*"]), Some((1, 0)));
        assert_eq!(told(&["old/*"]), Some((2, 1)));
        // What can't be known isn't guessed.
        assert_eq!(told(&["$X"]), None);
        assert_eq!(told(&["o*/c"]), None);
    }
}
