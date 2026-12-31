//! Completes the word at the end of a command with the files there.

use std::collections::VecDeque;
use std::fs::FileType;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// In a larger folder, nobody would see the rest.
const MOST_LOOKED_AT: usize = 5000;

/// What stands between folders, and what protects a sign from the shell. On
/// Windows that is PowerShell.
const BETWEEN: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
const PROTECTS: char = if cfg!(windows) { '`' } else { '\\' };

/// Where Git keeps nothing, so many files are looked at, and so long.
const MOST_WALKED: usize = 20_000;
const LONGEST_WALK: Duration = Duration::from_secs(2);
/// What programs made or fetched there. Nobody looks for that by name.
const MADE: [&str; 5] = ["node_modules", "target", "vendor", "__pycache__", "venv"];

/// The files of the project that a folder belongs to, and where their paths
/// begin. Without a project, those below the folder. Below the person's own
/// folder is everything they have, so nothing is listed there.
pub(crate) fn listed(folder: &Path, home: &Path) -> (PathBuf, Vec<String>) {
    let is_top = folder.parent().is_none();
    if folder == home || is_top || !folder.is_absolute() || term::leads_away(folder) {
        return (folder.to_owned(), Vec::new());
    }
    let (root, mut files) =
        changes::belonging(folder, home).unwrap_or_else(|_| (folder.to_owned(), walked(folder)));
    files.retain(|file| !file.contains(char::is_control) && !term::has_hidden_controls(file));
    (root, files)
}

/// The nearest files first, so that whatever is cut off lies deep.
fn walked(folder: &Path) -> Vec<String> {
    let begin = Instant::now();
    let mut files = Vec::new();
    let mut folders = VecDeque::from([String::new()]);
    let mut seen = 0;
    while let Some(below) = folders.pop_front() {
        let entries = std::fs::read_dir(folder.join(&below));
        for entry in entries.into_iter().flatten().flatten() {
            seen += 1;
            if seen > MOST_WALKED || begin.elapsed() > LONGEST_WALK {
                return files;
            }
            let (Ok(name), Ok(kind)) = (entry.file_name().into_string(), entry.file_type()) else {
                continue;
            };
            if name.starts_with('.') || MADE.contains(&&*name) {
                continue;
            }
            // Links are not followed: they may lead in a circle.
            if kind.is_dir() {
                folders.push_back(format!("{below}{name}/"));
            } else if kind.is_file() {
                files.push(format!("{below}{name}"));
            }
        }
    }
    files
}

/// The commands that the files there would make of this one: the whole line, and
/// what became of its last word. `folder` is where it would run.
pub(crate) fn completed(
    line: &str,
    folder: &Path,
    home: &Path,
    most: usize,
) -> Vec<(String, String)> {
    let Some(begin) = last_word(line) else {
        return Vec::new();
    };
    let (before, word) = line.split_at(begin);
    // Nothing is said yet about what is wanted.
    if word.is_empty() || (before.trim().is_empty() && !word.contains(BETWEEN)) {
        return Vec::new();
    }
    let (above, name) = word.split_at(word.rfind(BETWEEN).map_or(0, |at| at + 1));
    let at_home = above.strip_prefix('~');
    let there = match at_home.and_then(|below| below.strip_prefix(BETWEEN)) {
        Some(below) => home.join(plain(below)),
        None => folder.join(plain(above)),
    };
    // Nobody asked for another computer yet.
    if term::leads_away(&there) {
        return Vec::new();
    }
    let name = plain(name);
    let mut found: Vec<_> = std::fs::read_dir(there)
        .into_iter()
        .flatten()
        .flatten()
        .take(MOST_LOOKED_AT)
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            let is_hidden = file.starts_with('.') && !name.starts_with('.');
            let fits = file.starts_with(&name) && file != name && !is_hidden;
            let is_clear = !file.contains(char::is_control) && !term::has_hidden_controls(&file);
            let is_folder =
                |kind: FileType| kind.is_dir() || (kind.is_symlink() && entry.path().is_dir());
            (fits && is_clear).then(|| (file, entry.file_type().is_ok_and(is_folder)))
        })
        .collect();
    found.sort_unstable();
    found.truncate(most);
    (found.into_iter())
        .map(|(file, is_folder)| {
            // As it was written before.
            let sign = above
                .chars()
                .next_back()
                .unwrap_or(std::path::MAIN_SEPARATOR);
            let end = if is_folder {
                sign.to_string()
            } else {
                String::new()
            };
            let word = format!("{above}{}{end}", quoted(&file));
            (format!("{before}{word}"), word)
        })
        .collect()
}

/// Where the last word begins, or nothing when it is in quotes, which are left
/// to the shell.
fn last_word(line: &str) -> Option<usize> {
    let mut begin = 0;
    let mut escaped = false;
    for (at, letter) in line.char_indices() {
        match letter {
            _ if escaped => escaped = false,
            _ if letter == PROTECTS => escaped = true,
            '\'' | '"' | '`' | '$' => return None,
            _ if letter.is_whitespace() || ";|&<>(=".contains(letter) => {
                begin = at + letter.len_utf8();
            }
            _ => {}
        }
    }
    (!escaped).then_some(begin)
}

/// The name without the signs that protect it from the shell.
fn plain(word: &str) -> String {
    let mut escaped = false;
    let keep = |letter: &char| {
        escaped = *letter == PROTECTS && !escaped;
        !escaped
    };
    word.chars().filter(keep).collect()
}

/// The name so that a shell takes it for one word.
fn quoted(name: &str) -> String {
    let mut word = String::with_capacity(name.len());
    for letter in name.chars() {
        // These two mean something in PowerShell.
        let is_plain = "-_./+%:".contains(letter) || (!cfg!(windows) && "@,".contains(letter));
        if !letter.is_alphanumeric() && !is_plain && letter.is_ascii() {
            word.push(PROTECTS);
        }
        word.push(letter);
    }
    word
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_a_folder_are_listed() {
        let home = tempfile::tempdir().expect("a folder");
        let folder = home.path().join("موقعي");
        for file in [
            "src/صفحة.css",
            "a.md",
            "node_modules/x/y.js",
            ".hidden/z",
            "deep/er/b.md",
        ] {
            let file = folder.join(file);
            let above = file.parent().expect("a folder");
            std::fs::create_dir_all(above).expect("made");
            std::fs::write(file, "").expect("written");
        }
        let names = |folder: &Path| {
            let (root, mut files) = listed(folder, home.path());
            files.sort_unstable();
            (root, files)
        };
        let known = ["a.md", "deep/er/b.md", "src/صفحة.css"].map(str::to_owned);
        assert_eq!(names(&folder), (folder.clone(), known.to_vec()));
        // Everything a person has would be too much.
        assert_eq!(names(home.path()).1, [""; 0]);
        assert_eq!(names(Path::new("/")).1, [""; 0]);
        // Git knows better what belongs to it, from wherever one asks.
        let made = std::process::Command::new("git")
            .args(["init", "-q"])
            .arg(&folder)
            .status();
        assert!(made.is_ok_and(|made| made.success()));
        std::fs::write(folder.join(".gitignore"), "node_modules\n*.css\n").expect("written");
        let known = [".gitignore", ".hidden/z", "a.md", "deep/er/b.md"].map(str::to_owned);
        assert_eq!(names(&folder.join("src")), (folder.clone(), known.to_vec()));
    }

    #[cfg(windows)]
    #[test]
    fn the_last_word_is_completed_for_powershell() {
        let there = tempfile::tempdir().expect("a folder");
        let folder = there.path();
        std::fs::create_dir_all(folder.join("مستندات/old")).expect("made");
        std::fs::write(folder.join("note one.txt"), "").expect("written");
        let home = folder.join("مستندات");
        let lines = |line: &str| {
            let found = completed(line, folder, &home, 9).into_iter();
            found.map(|(line, _)| line).collect::<Vec<_>>()
        };
        assert_eq!(lines("cat no"), ["cat note` one.txt"]);
        assert_eq!(lines("cat note` o"), ["cat note` one.txt"]);
        assert_eq!(lines("cd مس"), [r"cd مستندات\"]);
        assert_eq!(lines(r".\مستندات\o"), [r".\مستندات\old\"]);
        assert_eq!(lines("ls ~/o"), ["ls ~/old/"]);
        assert_eq!(lines(r"ls \\localhost\C$\Win"), [""; 0]);
    }

    #[cfg(unix)]
    #[test]
    fn the_last_word_is_completed_with_files() {
        let there = tempfile::tempdir().expect("a folder");
        let folder = there.path();
        std::fs::create_dir_all(folder.join("مستندات/old")).expect("made");
        for file in [
            "note one.txt",
            "note$x",
            "notes",
            ".note",
            "bad\u{202e}name",
            "مستندات/a.txt",
        ] {
            std::fs::write(folder.join(file), "").expect("written");
        }
        let home = folder.join("مستندات");
        let lines = |line: &str| {
            let found = completed(line, folder, &home, 9).into_iter();
            found.map(|(line, _)| line).collect::<Vec<_>>()
        };
        assert_eq!(
            lines("cat note"),
            ["cat note\\ one.txt", "cat note\\$x", "cat notes"]
        );
        assert_eq!(lines("cat a>note\\ "), ["cat a>note\\ one.txt"]);
        assert_eq!(lines("cat .n"), ["cat .note"]);
        assert_eq!(lines("cd مس"), ["cd مستندات/"]);
        assert_eq!(lines("ls ~/"), ["ls ~/a.txt", "ls ~/old/"]);
        assert_eq!(lines("مستندات/ol"), ["مستندات/old/"]);
        // Only the word is shown.
        let word = completed("cd مستندات/o", folder, &home, 9).remove(0).1;
        assert_eq!(word, "مستندات/old/");
        for nothing in [
            "note",
            "cat ",
            "",
            "cat 'note",
            "cat $note",
            "cat note\\",
            "cat b",
            "cat notes",
        ] {
            assert_eq!(lines(nothing), [""; 0], "{nothing}");
        }
        assert_eq!(completed("cat n", folder, &home, 1).len(), 1);
    }
}
