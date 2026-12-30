//! A command that another program wants to see run, as in `seaglass -e htop`.

use std::path::Path;

use explain::line::Tongue;

/// The line that runs it at a prompt.
pub(crate) fn line_of(words: &[String], tongue: Tongue) -> String {
    if let [whole] = words
        && whole.contains(char::is_whitespace)
        && !Path::new(whole).is_file()
    {
        // Some give everything in one word, written for a shell.
        return match tongue {
            Tongue::Bash => format!("sh -c {}", quoted(whole)),
            Tongue::PowerShell => format!("cmd /c {}", quoted_for_powershell(whole)),
        };
    }
    if tongue == Tongue::PowerShell {
        let words: Vec<String> = words
            .iter()
            .map(|word| quoted_for_powershell(word))
            .collect();
        // Otherwise a name in quotes is only a text.
        let calls = words.first().is_some_and(|name| name.starts_with('\''));
        return format!("{}{}", if calls { "& " } else { "" }, words.join(" "));
    }
    let words: Vec<String> = words.iter().map(|word| quoted(word)).collect();
    words.join(" ")
}

/// A word as PowerShell reads it back unchanged. It takes the round quotes for
/// straight ones.
pub(crate) fn quoted_for_powershell(word: &str) -> String {
    let is_plain = |letter: char| letter.is_alphanumeric() || r"-_./\:+".contains(letter);
    if !word.is_empty() && !word.starts_with('-') && word.chars().all(is_plain) {
        return word.to_owned();
    }
    if word.len() > 1
        && word.starts_with('-')
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return word.to_owned();
    }
    let mut whole = String::from("'");
    for letter in word.chars() {
        if matches!(letter, '\'' | '\u{2018}'..='\u{201b}') {
            whole.push(letter);
        }
        whole.push(letter);
    }
    whole.push('\'');
    whole
}

/// A word as a shell reads it back unchanged, be it Bash, Zsh or Fish. In Fish
/// a backslash means something in quotes too, so it stands outside of them.
fn quoted(word: &str) -> String {
    let is_plain = |letter: char| letter.is_alphanumeric() || "-_./+@%,:".contains(letter);
    if !word.is_empty() && word.chars().all(is_plain) {
        return word.to_owned();
    }
    let mut whole = String::from("'");
    for letter in word.chars() {
        match letter {
            '\'' => whole.push_str(r"'\''"),
            '\\' => whole.push_str(r"'\\'"),
            _ => whole.push(letter),
        }
    }
    whole.push('\'');
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(words: &[&str]) -> String {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        line_of(&words, Tongue::Bash)
    }

    #[test]
    fn powershell_reads_every_word_back_unchanged() {
        let line = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            line_of(&words, Tongue::PowerShell)
        };
        assert_eq!(line(&["node", "-v", r"C:\a\b.js"]), r"node -v C:\a\b.js");
        assert_eq!(
            line(&[
                "echo",
                "a b",
                "it's",
                "it\u{2019}s",
                "$HOME",
                "",
                "a;b",
                "-x:$y"
            ]),
            "echo 'a b' 'it''s' 'it\u{2019}\u{2019}s' '$HOME' '' 'a;b' '-x:$y'"
        );
        assert_eq!(
            line(&[r"C:\My files\a.exe", "x"]),
            r"& 'C:\My files\a.exe' x"
        );
        assert_eq!(line(&["dir | more"]), "cmd /c 'dir | more'");
    }

    #[test]
    fn plain_words_stay_as_they_are() {
        assert_eq!(line(&["htop", "-d", "5"]), "htop -d 5");
        assert_eq!(line(&["vim", "/tmp/مشروع/a.txt"]), "vim /tmp/مشروع/a.txt");
    }

    #[test]
    fn a_shell_reads_every_word_back_unchanged() {
        assert_eq!(
            line(&["printf", "a b", "it's", "$HOME", "", "~", "a;b", "A=b"]),
            r"printf 'a b' 'it'\''s' '$HOME' '' '~' 'a;b' 'A=b'"
        );
    }

    #[test]
    fn a_backslash_never_stands_in_quotes() {
        // Fish would take it for the sign that protects the quote after it.
        assert_eq!(line(&["vim", r"a\'; b #"]), r"vim 'a'\\''\''; b #'");
    }

    #[test]
    fn a_whole_line_in_one_word_is_for_a_shell() {
        assert_eq!(line(&["cd /tmp && ls | wc"]), "sh -c 'cd /tmp && ls | wc'");
        assert_eq!(line(&["htop"]), "htop");
        // Unless it is a program with a space in its name.
        let folder = tempfile::tempdir().expect("a folder");
        let program = folder.path().join("my program");
        std::fs::write(&program, "").expect("written");
        let program = program.to_string_lossy();
        assert_eq!(line(&[&program]), format!("'{program}'"));
    }
}
