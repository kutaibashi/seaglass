//! What a program started here learns about its surroundings.

use std::ffi::{OsStr, OsString};

/// Names other terminals leave behind. Programs change their behaviour when they
/// see them; Claude Code even reverses Arabic itself for some of them. And those
/// that say which chat of an AI started a program: a new session belongs to none.
const FOREIGN: [&str; 18] = [
    "ALACRITTY_LOG",
    "ALACRITTY_SOCKET",
    "ALACRITTY_WINDOW_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "CLAUDE_PROJECT_DIR",
    "CODEX_THREAD_ID",
    "COLORFGBG",
    "COLUMNS",
    "KITTY_PID",
    "KITTY_WINDOW_ID",
    "LINES",
    "STY",
    "TERMCAP",
    "TERMINFO",
    "TMUX",
    "TMUX_PANE",
    "VTE_VERSION",
    "WINDOWID",
];
const FOREIGN_BEGINNINGS: [&str; 7] = [
    "CLAUDECODE",
    "CLAUDE_CODE_",
    "GHOSTTY_",
    "KONSOLE_",
    "TERM_",
    "WEZTERM_",
    "WT_",
];

/// The parent's variables, without the names of other terminals and with ours.
#[must_use]
pub fn child_environment(
    parent: impl Iterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, OsString)> {
    let ours = [
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("TERM_PROGRAM", "seaglass"),
        ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
    ];
    // Windows keeps the folder of each disk among them, under names like `=C:`.
    let parent: Vec<_> = parent
        .filter(|(name, _)| !name.as_encoded_bytes().starts_with(b"="))
        .collect();
    let value = |wanted: &str| Some(&parent.iter().find(|(name, _)| is(name, wanted))?.1);
    // Claude Code and others install themselves there. Some systems only look
    // there after the next login, and then a new program is "not found".
    let path = value("PATH").and_then(|path| {
        let own = std::path::Path::new(value(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?)
            .join(".local")
            .join("bin");
        let folders: Vec<_> = std::env::split_paths(path).collect();
        let missing = own.is_absolute() && !folders.contains(&own);
        missing.then(|| std::env::join_paths(folders.into_iter().chain([own])).ok())?
    });
    parent
        .into_iter()
        .map(|(name, value)| match &path {
            Some(path) if is(&name, "PATH") => (name, path.clone()),
            _ => (name, value),
        })
        .filter(|(name, _)| {
            let name = name.to_string_lossy();
            let name = if cfg!(windows) {
                name.to_uppercase().into()
            } else {
                name
            };
            !FOREIGN.contains(&&*name)
                && !FOREIGN_BEGINNINGS
                    .iter()
                    .any(|beginning| name.starts_with(beginning))
                && !ours.iter().any(|(our, _)| *our == name)
        })
        .chain(ours.map(|(name, value)| (name.into(), value.into())))
        .collect()
}

/// Whether a variable has this name. Windows doesn't tell large letters from small ones.
fn is(name: &OsStr, wanted: &str) -> bool {
    if cfg!(windows) {
        name.eq_ignore_ascii_case(wanted)
    } else {
        name == wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn programs_of_the_person_are_found_on_windows_too() {
        let ours = environment(&[
            ("UserProfile", r"C:\h"),
            ("Path", r"C:\Windows"),
            ("=C:", r"C:\"),
        ]);
        let path = r"C:\Windows;C:\h\.local\bin";
        assert!(ours.contains(&("Path".into(), path.into())));
        assert!(!ours.iter().any(|(name, _)| name == "=C:"));
    }

    #[cfg(unix)]
    #[test]
    fn programs_of_the_person_are_found_right_after_they_are_installed() {
        let path = |given: &[(&str, &str)]| {
            let found = environment(given)
                .into_iter()
                .find(|(name, _)| name == "PATH");
            found.map(|(_, value)| value).unwrap_or_default()
        };
        assert_eq!(
            path(&[("HOME", "/h"), ("PATH", "/usr/bin:/bin")]),
            "/usr/bin:/bin:/h/.local/bin"
        );
        assert_eq!(
            path(&[("HOME", "/h"), ("PATH", "/h/.local/bin:/bin")]),
            "/h/.local/bin:/bin"
        );
        assert_eq!(path(&[("PATH", "/bin")]), "/bin");
    }

    fn environment(names: &[(&str, &str)]) -> Vec<(String, String)> {
        let text = |value: &OsString| value.to_string_lossy().into_owned();
        child_environment(names.iter().map(|(n, v)| (n.into(), v.into())))
            .iter()
            .map(|(name, value)| (text(name), text(value)))
            .collect()
    }

    #[test]
    fn does_not_leak_other_terminals_names() {
        let ours = environment(&[
            ("TERM_PROGRAM", "vscode"),
            ("TERM_PROGRAM_VERSION", "1.9"),
            ("WT_SESSION", "1"),
            ("KONSOLE_VERSION", "1"),
            ("KONSOLE_DBUS_SESSION", "/Sessions/1"),
            ("VTE_VERSION", "1"),
            ("CLAUDECODE", "1"),
            ("CLAUDE_CODE_ENTRYPOINT", "cli"),
            ("CLAUDE_PROJECT_DIR", "/x"),
            ("CODEX_THREAD_ID", "1"),
            ("ANTIGRAVITY_CONVERSATION_ID", "1"),
            ("COLUMNS", "80"),
            ("LINES", "24"),
            ("TERM", "dumb"),
        ]);
        let mut names: Vec<&str> = ours.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["COLORTERM", "TERM", "TERM_PROGRAM", "TERM_PROGRAM_VERSION"]
        );
        assert!(ours.contains(&("TERM_PROGRAM".into(), "seaglass".into())));
        assert!(ours.contains(&("TERM".into(), "xterm-256color".into())));
        assert!(ours.contains(&("COLORTERM".into(), "truecolor".into())));
    }

    #[test]
    fn keeps_everything_else() {
        let ours = environment(&[("HOME", "/home/me"), ("CLAUDE_CONFIG_DIR", "/home/me/.c")]);
        assert!(ours.contains(&("HOME".into(), "/home/me".into())));
        assert!(ours.contains(&("CLAUDE_CONFIG_DIR".into(), "/home/me/.c".into())));
    }
}
