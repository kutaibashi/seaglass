//! What the shell says about itself, through the marks of our script.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use assistants::Assistant;

use crate::messages::Progress;

/// What the shell is doing. Empty for shells without our script.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shell {
    /// Where it is, if that is on this computer.
    pub folder: Option<PathBuf>,
    /// The command it runs now. Empty text when it didn't say which, or when the
    /// person began it with a blank, as Bash lets them keep one out of its memory.
    pub running: Option<String>,
    /// How the last command ended.
    pub last_code: Option<i32>,
    /// It waits for a command.
    pub at_prompt: bool,
    /// How many times it began to wait for one.
    pub prompts: u64,
    /// Something stands at the prompt already.
    pub typed: bool,
    /// How many commands have ended.
    pub ended: u64,
    /// How many of them an earlier window has told already.
    pub known: u64,
    /// How long the last of them ran.
    pub took: Duration,
    /// It tells these things at all.
    pub marked: bool,
    /// How far the program that runs says it is.
    pub progress: Option<Progress>,
}

/// A command that has ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// What was typed. One that began with a blank is never told.
    pub line: String,
    /// The folder it began in, if that is known.
    pub folder: Option<PathBuf>,
    /// When it began.
    pub at: SystemTime,
    /// How it ended.
    pub code: Option<i32>,
    /// How long it ran.
    pub took: Duration,
    /// It printed nothing.
    pub silent: bool,
}

/// A program that runs in a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// Its short name.
    pub name: String,
    /// The AI it is, if it is one.
    pub assistant: Option<Assistant>,
    /// Its number in the system.
    pub process: u32,
}

impl Program {
    /// It is Claude Code.
    #[must_use]
    pub fn is_claude(&self) -> bool {
        self.assistant == Some(Assistant::Claude)
    }
}

const FOR_BASH: &str = include_str!("../../../shell/integration.bash");
const FOR_POWERSHELL: &str = include_str!("../../../shell/integration.ps1");

/// The person's own shell.
#[must_use]
pub fn usual_shell() -> OsString {
    if cfg!(windows) {
        // The newer one is there only if the person has installed it.
        let folders = std::env::var_os("PATH").unwrap_or_default();
        let newer = std::env::split_paths(&folders)
            .map(|folder| folder.join("pwsh.exe"))
            // That of the Store is no file, and yet it can be started.
            .find(|program| program.is_absolute() && program.symlink_metadata().is_ok());
        return newer.map_or_else(|| "powershell.exe".into(), PathBuf::into_os_string);
    }
    std::env::var_os("SHELL").unwrap_or_else(|| "/bin/bash".into())
}

/// How to start a shell so that it marks its prompts and commands. Our script
/// for it is written into the folder `ours`.
#[must_use]
pub fn shell_program(shell: OsString, ours: &Path) -> Vec<OsString> {
    let name = Path::new(&shell).file_stem().unwrap_or_default();
    // Without the script, the shell still works as a plain one.
    match name.to_string_lossy().to_lowercase().as_str() {
        "bash" => match write_script(ours, "integration.bash", FOR_BASH) {
            Ok(script) => vec![shell, "--rcfile".into(), script.into()],
            Err(_) => vec![shell],
        },
        "pwsh" | "powershell" => {
            let mut program = vec![shell, "-NoLogo".into()];
            if let Ok(script) = write_script(ours, "integration.ps1", FOR_POWERSHELL) {
                program.extend(["-NoExit".into(), "-Command".into(), read_by(&script)]);
            }
            program
        }
        _ => vec![shell],
    }
}

/// What PowerShell does to read our script. Most computers don't let it carry out
/// files, so it is given the words instead. There are no double quotes in this:
/// they don't survive every way of starting it.
fn read_by(script: &Path) -> OsString {
    let place = script.to_string_lossy().replace('\'', "''");
    format!(
        "try {{ . ([ScriptBlock]::Create((Get-Content -Raw -Encoding UTF8 -LiteralPath '{place}'))) }} catch {{ }}"
    )
    .into()
}

fn write_script(folder: &Path, name: &str, words: &str) -> std::io::Result<PathBuf> {
    let script = folder.join(name);
    if std::fs::read(&script).is_ok_and(|known| known == words.as_bytes()) {
        return Ok(script);
    }
    private::folder(folder)?;
    // Another window may be starting a shell with it at this moment.
    let draft = folder.join(format!("integration.{}", std::process::id()));
    std::fs::write(&draft, words)?;
    std::fs::rename(&draft, &script)?;
    Ok(script)
}

/// The local folder in the address a shell reported.
pub(crate) fn folder_in(address: &str, host: &str) -> Option<PathBuf> {
    let address = address.strip_prefix("file://")?;
    let (named, path) = address.split_at(address.find('/')?);
    let here = named.is_empty() || named == "localhost" || named == host;
    let path: Vec<u8> = percent_encoding::percent_decode_str(path).collect();
    place_of(&path).filter(|_| here)
}

#[cfg(unix)]
fn place_of(path: &[u8]) -> Option<PathBuf> {
    let path: &std::ffi::OsStr = std::os::unix::ffi::OsStrExt::from_bytes(path);
    Some(path.into())
}

/// Such as `/C:/Users`. Others are not believed, see [`leads_away`].
#[cfg(windows)]
fn place_of(path: &[u8]) -> Option<PathBuf> {
    let path = String::from_utf8_lossy(path);
    let path = path.strip_prefix('/')?;
    let mut letters = path.chars();
    let of_disk = letters.next()?.is_ascii_alphabetic() && letters.next() == Some(':');
    of_disk.then(|| path.replace('/', "\\").into())
}

/// Whether a path may lead to another computer, such as `\\server\x`. Windows
/// signs in there when a program only looks whether the file exists, and any text
/// can hold such a name. Only what begins with a disk is known to stay here.
#[must_use]
pub fn leads_away(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let stays = path.components().next().is_some_and(|first| {
        matches!(first, Component::Prefix(it)
            if matches!(it.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
    });
    cfg!(windows) && !stays
}

/// Whether the output of a command is a list, such as file names, whose rows
/// are no sentences.
pub(crate) fn is_listing(command: &str) -> bool {
    steps(command).iter().any(|words| step_lists(words))
}

fn step_lists(words: &[String]) -> bool {
    let mut words = words.iter().map(String::as_str);
    let mut asks = false;
    while let Some(word) = words.next() {
        let program = word.rsplit('/').next().unwrap_or_default();
        match program {
            "sudo" | "env" | "command" | "time" | "nice" | "nohup" => asks = true,
            // Their options, some with a word of their own.
            "-u" | "-g" | "-n" if asks => drop(words.next()),
            _ if asks && word.starts_with('-') => {}
            _ if is_setting(word) => {}
            "ls" | "find" | "tree" | "grep" | "rg" | "du" | "df" | "ps" => return true,
            "git" => return git_lists(words),
            _ => return is_powershell_list(program),
        }
    }
    false
}

/// The same in PowerShell, which doesn't tell large letters from small ones.
fn is_powershell_list(program: &str) -> bool {
    [
        "dir",
        "gci",
        "gps",
        "gsv",
        "sls",
        "get-childitem",
        "get-command",
        "get-help",
        "get-process",
        "get-service",
        "select-string",
        "tasklist",
    ]
    .iter()
    .any(|name| program.eq_ignore_ascii_case(name))
}

fn git_lists<'a>(mut words: impl Iterator<Item = &'a str>) -> bool {
    while let Some(word) = words.next() {
        match word {
            "-C" | "-c" => drop(words.next()),
            _ if word.starts_with('-') => {}
            _ => return matches!(word, "log" | "status" | "diff" | "show" | "branch"),
        }
    }
    false
}

/// Such as `LANG=C` before a command.
fn is_setting(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}

/// The words of every command in a line, as `cd /tmp && ls` has two.
fn steps(line: &str) -> Vec<Vec<String>> {
    let mut steps = vec![Vec::new()];
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match (quote, letter) {
            (Some(end), _) if letter == end => quote = None,
            (Some('\''), _) => word.get_or_insert_default().push(letter),
            (_, '\\') => word.get_or_insert_default().extend(letters.next()),
            (None, '\'' | '"') => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (None, ' ' | '\t' | '\n' | '|' | '&' | ';' | '(' | ')') => {
                if let (Some(word), Some(step)) = (word.take(), steps.last_mut()) {
                    step.push(word);
                }
                if !matches!(letter, ' ' | '\t') {
                    steps.push(Vec::new());
                }
            }
            _ => word.get_or_insert_default().push(letter),
        }
    }
    if let (Some(word), Some(step)) = (word, steps.last_mut()) {
        step.push(word);
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_commands_are_known_in_every_dress() {
        for command in [
            "ls",
            "ls -la /tmp",
            "/usr/bin/ls",
            "\\ls",
            "LANG=C X=1 ls",
            "sudo ls",
            "sudo -u me ls",
            "sudo --preserve-env du -sh",
            "time grep -r x .",
            "cd /tmp && ls",
            "cat notes | grep مرحبا",
            "git log --oneline",
            "git -C /tmp --no-pager diff",
            "git status",
            "tree\n",
            "Get-ChildItem -Force",
            "dir",
        ] {
            assert!(is_listing(command), "{command}");
        }
        for command in [
            "",
            "echo ls",
            "lsof-notes",
            "cat ls",
            "git commit -m log",
            "git",
            "claude",
            "X=ls",
            "echo 'one | ls'",
        ] {
            assert!(!is_listing(command), "{command}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn folders_of_disks_are_known() {
        let folder = |address| folder_in(address, "desk");
        assert_eq!(folder("file:///C%3A%2Fa%20b"), Some(r"C:\a b".into()));
        assert_eq!(folder("file://desk/C:/a"), Some(r"C:\a".into()));
        assert_eq!(folder("file://server/a"), None);
    }

    #[cfg(windows)]
    #[test]
    fn no_text_makes_us_ask_another_computer() {
        for address in [
            "file:///%2Fserver%2Fa",
            "file:////server/a",
            "file:///%5C%5Cserver/a",
        ] {
            assert_eq!(folder_in(address, "desk"), None, "{address}");
        }
        for name in [
            r"\\server\a",
            "//server/a",
            r"\/server/a",
            r"\\.\pipe\a",
            r"\\?\UNC\s\a",
        ] {
            assert!(leads_away(Path::new(name)), "{name}");
        }
        assert!(!leads_away(Path::new(r"C:\a")) && !leads_away(Path::new(r"\\?\C:\a")));
    }

    #[test]
    fn powershell_reads_our_words() {
        let ours = tempfile::tempdir().expect("a folder");
        let ours = ours.path().join("it's");
        let program = shell_program("/opt/pwsh".into(), &ours);
        let last = program.last().expect("a command").to_string_lossy();
        assert_eq!(program[1..4], ["-NoLogo", "-NoExit", "-Command"]);
        assert!(last.contains("it''s") && !last.contains('"'), "{last}");
        assert!(ours.join("integration.ps1").is_file());
        assert_eq!(shell_program("zsh".into(), &ours), ["zsh"]);
    }

    #[cfg(unix)]
    #[test]
    fn folders_of_other_computers_are_not_ours() {
        let folder = |address| folder_in(address, "desk");
        assert_eq!(folder("file://desk/a%20b"), Some("/a b".into()));
        assert_eq!(folder("file:///a"), Some("/a".into()));
        assert_eq!(folder("file://localhost/a"), Some("/a".into()));
        assert_eq!(folder("file://server/a"), None);
        assert_eq!(folder("https://desk/a"), None);
        assert_eq!(folder("file://desk"), None);
    }
}
