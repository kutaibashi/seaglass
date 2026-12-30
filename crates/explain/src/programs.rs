//! How to leave programs that take the keyboard, and which wait for text.

use crate::Language;
use crate::line::{Tongue, read};

/// How to leave a program that has the keyboard, by its name.
#[must_use]
pub fn leaving(name: &str, language: Language) -> Option<&'static str> {
    Some(match name {
        "less" | "more" | "man" | "most" | "bat" => language.of(
            "اضغط q للخروج، والمسافة للصفحة التالية.",
            "Press q to leave, and the space bar for the next page.",
        ),
        "vim" | "vi" | "nvim" | "vim.basic" | "vim.tiny" => language.of(
            "للخروج: اضغط Esc، ثم اكتب :wq للحفظ أو :q! من دون حفظ، ثم Enter.",
            "To leave: press Esc, type :wq to save or :q! without saving, then Enter.",
        ),
        "nano" => language.of(
            "للحفظ اضغط Ctrl+O ثم Enter، وللخروج Ctrl+X.",
            "Press Ctrl+O and Enter to save, and Ctrl+X to leave.",
        ),
        "top" | "htop" | "btop" | "iotop" | "ncdu" | "lazygit" | "tig" => {
            language.of("اضغط q للخروج.", "Press q to leave.")
        }
        "python" | "python3" | "ipython" => language.of(
            "أنت الآن داخل Python. للخروج اكتب exit() ثم Enter.",
            "You are inside Python now. To leave, type exit() and Enter.",
        ),
        "node" => language.of(
            "أنت الآن داخل Node. للخروج اكتب .exit ثم Enter.",
            "You are inside Node now. To leave, type .exit and Enter.",
        ),
        "sqlite3" => language.of(
            "أنت الآن داخل قاعدة بيانات. للخروج اكتب .quit ثم Enter.",
            "You are inside a database now. To leave, type .quit and Enter.",
        ),
        "psql" => language.of(
            "أنت الآن داخل قاعدة بيانات. للخروج اكتب \\q ثم Enter.",
            "You are inside a database now. To leave, type \\q and Enter.",
        ),
        "mysql" | "mariadb" => language.of(
            "أنت الآن داخل قاعدة بيانات. للخروج اكتب exit ثم Enter.",
            "You are inside a database now. To leave, type exit and Enter.",
        ),
        "ssh" | "mosh-client" => language.of(
            "أنت الآن على جهاز آخر. للرجوع إلى جهازك اكتب exit ثم Enter.",
            "You are on another computer now. To come back to yours, type exit and Enter.",
        ),
        _ => return None,
    })
}

/// Whether a command was given no file, and so waits for the person to type.
#[must_use]
pub fn waits_for_text(line: &str, tongue: Tongue) -> bool {
    // The commands of PowerShell ask for what is missing themselves.
    if tongue == Tongue::PowerShell {
        return false;
    }
    let read = read(line);
    let [step] = &read.steps[..] else {
        return false;
    };
    let Some((first, rest)) = step.words.split_first() else {
        return false;
    };
    let names = rest
        .iter()
        .filter(|word| !word.text.starts_with('-'))
        .count();
    let needs = match first.text.rsplit('/').next().unwrap_or_default() {
        "cat" | "sort" | "wc" | "head" | "tail" | "uniq" | "tee" | "bc" => 0,
        "grep" | "sed" | "awk" => 1,
        _ => return false,
    };
    // `head -n 5` has a word that is no file.
    let values = rest
        .iter()
        .any(|word| matches!(word.text.as_str(), "-n" | "-e" | "-f" | "-k"));
    names <= needs && !values && step.files.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_finds_the_way_out() {
        for name in ["less", "vim", "nano", "top", "python3", "ssh"] {
            for language in [Language::Arabic, Language::English] {
                assert!(leaving(name, language).is_some(), "{name}");
            }
        }
        assert_eq!(leaving("cargo", Language::English), None);
    }

    #[test]
    fn a_command_without_a_file_waits_for_text() {
        for line in ["cat", "wc -l", "grep word", "sort"] {
            assert!(waits_for_text(line, Tongue::Bash), "{line}");
            assert!(!waits_for_text(line, Tongue::PowerShell), "{line}");
        }
        for line in [
            "cat a",
            "ls",
            "grep word a",
            "cat < a",
            "echo a | cat",
            "tail -n 5 a",
            "",
        ] {
            assert!(!waits_for_text(line, Tongue::Bash), "{line}");
        }
    }
}
