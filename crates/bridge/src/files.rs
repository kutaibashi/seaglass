//! Completes the word at the end of a command with the files there.

use std::fs::FileType;
use std::path::Path;

/// In a larger folder, nobody would see the rest.
const MOST_LOOKED_AT: usize = 5000;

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
    if word.is_empty() || (before.trim().is_empty() && !word.contains('/')) {
        return Vec::new();
    }
    let (above, name) = word.split_at(word.rfind('/').map_or(0, |at| at + 1));
    let there = match above.strip_prefix("~/") {
        Some(below) => home.join(plain(below)),
        None => folder.join(plain(above)),
    };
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
            let end = if is_folder { "/" } else { "" };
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
            '\\' => escaped = true,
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
        escaped = *letter == '\\' && !escaped;
        !escaped
    };
    word.chars().filter(keep).collect()
}

/// The name so that a shell takes it for one word.
fn quoted(name: &str) -> String {
    let mut word = String::with_capacity(name.len());
    for letter in name.chars() {
        if !letter.is_alphanumeric() && !"-_./+@%,:".contains(letter) && letter.is_ascii() {
            word.push('\\');
        }
        word.push(letter);
    }
    word
}

#[cfg(test)]
mod tests {
    use super::*;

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
