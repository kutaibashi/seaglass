//! A command that another program wants to see run, as in `seaglass -e htop`.

use std::path::Path;

/// The line that runs it at a prompt.
pub(crate) fn line_of(words: &[String]) -> String {
    if let [whole] = words
        && whole.contains(char::is_whitespace)
        && !Path::new(whole).is_file()
    {
        // Some give everything in one word, written for a shell.
        return format!("sh -c {}", quoted(whole));
    }
    let words: Vec<String> = words.iter().map(|word| quoted(word)).collect();
    words.join(" ")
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
        line_of(&words)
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
