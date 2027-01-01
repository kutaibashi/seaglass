//! Linux shows every process as a folder of files.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// When a process began, as the system counts. Numbers of processes are used
/// again, but not together with this.
pub type Began = String;

fn about(process: u32) -> PathBuf {
    Path::new("/proc").join(process.to_string())
}

/// The short name of a process.
#[must_use]
pub fn name(process: u32) -> Option<String> {
    let name = std::fs::read(about(process).join("comm")).ok()?;
    Some(String::from_utf8_lossy(&name).trim_end().to_owned())
}

/// The words a process was started with. `None` while they can't be told: a
/// process that is just starting has its name before it has its words.
#[must_use]
pub fn arguments(process: u32) -> Option<Vec<String>> {
    let words = std::fs::read(about(process).join("cmdline")).ok()?;
    let words = words.strip_suffix(&[0]).unwrap_or(&words);
    let told = !words.is_empty();
    let words = words.split(|byte| *byte == 0);
    told.then(|| {
        words
            .map(|word| String::from_utf8_lossy(word).into_owned())
            .collect()
    })
}

/// One variable of a process, and no other. `None` while they can't be told, as
/// with its words, and `Some(None)` where it isn't set.
#[must_use]
pub fn variable(process: u32, name: &str) -> Option<Option<OsString>> {
    let variables = std::fs::read(about(process).join("environ")).ok()?;
    (!variables.is_empty()).then(|| value(&variables, name))
}

fn value(variables: &[u8], name: &str) -> Option<OsString> {
    let value = variables.split(|byte| *byte == 0).find_map(|variable| {
        variable
            .strip_prefix(name.as_bytes())?
            .strip_prefix(b"=".as_slice())
    })?;
    Some(OsString::from_vec(value.to_vec()))
}

/// The folder a process is in.
#[must_use]
pub fn folder(process: u32) -> Option<PathBuf> {
    std::fs::read_link(about(process).join("cwd")).ok()
}

/// The files that a process holds open. Nothing of a process of somebody else.
#[must_use]
pub fn open_files(process: u32) -> Vec<PathBuf> {
    let open = std::fs::read_dir(about(process).join("fd"));
    let open = open.into_iter().flatten().flatten();
    open.filter_map(|entry| std::fs::read_link(entry.path()).ok())
        // The others are pipes and the like.
        .filter(|file| file.is_absolute())
        .collect()
}

/// Whether a process belongs to a terminal. One that was started apart from it,
/// so that it goes on by itself, does not.
#[must_use]
pub fn has_terminal(process: u32) -> bool {
    stat(process)
        .and_then(|mut about| about.nth(4))
        .is_some_and(|terminal| terminal != "0")
}

/// Every process there is.
#[must_use]
pub fn all() -> Vec<u32> {
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    entries
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .collect()
}

/// The process that started another.
#[must_use]
pub fn parent(process: u32) -> Option<u32> {
    relations(process).map(|relations| relations.parent)
}

/// What a process has started itself and what still runs.
#[must_use]
pub fn below(process: u32) -> Vec<u32> {
    let started = about(process).join(format!("task/{process}/children"));
    let started = std::fs::read_to_string(started).unwrap_or_default();
    started
        .split_ascii_whitespace()
        .filter_map(|number| number.parse().ok())
        .collect()
}

/// When a process began.
#[must_use]
pub fn began(process: u32) -> Option<Began> {
    stat(process)?.nth(19)
}

/// The same in seconds since 1970.
#[must_use]
pub fn started(process: u32) -> Option<i64> {
    /// Linux counts in these for programs, whatever it uses itself.
    const IN_A_SECOND: i64 = 100;
    let system = std::fs::read_to_string("/proc/stat").ok()?;
    let mut lines = system.lines();
    let begin: i64 = lines
        .find_map(|line| line.strip_prefix("btime "))?
        .trim()
        .parse()
        .ok()?;
    let after: i64 = began(process)?.parse().ok()?;
    Some(begin + after / IN_A_SECOND)
}

/// The groups of programs in the terminal that `leader` leads, without its own
/// group: for each, the first process that is still there.
#[must_use]
pub fn in_terminal_of(leader: u32) -> Vec<u32> {
    let mut groups: BTreeMap<u32, u32> = BTreeMap::new();
    for process in all() {
        let Some(Relations {
            group, terminal, ..
        }) = relations(process)
        else {
            continue;
        };
        if terminal == leader && group != leader {
            let first = groups.entry(group).or_insert(process);
            *first = (*first).min(process);
        }
    }
    groups.into_values().collect()
}

struct Relations {
    parent: u32,
    group: u32,
    /// The process that leads the terminal.
    terminal: u32,
}

fn relations(process: u32) -> Option<Relations> {
    let mut numbers = stat(process)?.skip(1).map(|number| number.parse().ok());
    let mut next = || numbers.next()?;
    Some(Relations {
        parent: next()?,
        group: next()?,
        terminal: next()?,
    })
}

/// What the system counts about a process, after its name.
fn stat(process: u32) -> Option<std::vec::IntoIter<String>> {
    let stat = std::fs::read_to_string(about(process).join("stat")).ok()?;
    // The name stands in brackets and may hold anything, also brackets.
    let (_, rest) = stat.rsplit_once(')')?;
    let words: Vec<String> = rest.split_ascii_whitespace().map(str::to_owned).collect();
    Some(words.into_iter())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_one_variable_is_read() {
        let variables = b"NOT_CODEX_HOME=/no\0CODEX_HOME=/home/me/.codex\0KEY=secret\0";
        assert_eq!(
            value(variables, "CODEX_HOME"),
            Some("/home/me/.codex".into())
        );
        assert_eq!(value(b"CODEX_HOME=\0A=b", "CODEX_HOME"), Some("".into()));
        assert_eq!(value(b"A=b", "CODEX_HOME"), None);
    }

    #[test]
    fn the_files_a_process_holds_are_known() {
        let me = std::process::id();
        let path = std::env::current_exe().expect("this program");
        assert!(!open_files(me).contains(&path));
        let held = std::fs::File::open(&path).expect("open");
        assert!(open_files(me).contains(&path));
        drop(held);
        assert!(!open_files(me).contains(&path));
    }

    #[test]
    fn what_goes_on_by_itself_has_no_terminal() {
        let mut apart = crate::quiet("setsid")
            .args(["--wait", "cat"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("started");
        let begin = std::time::Instant::now();
        // `setsid` only starts another one if it has to.
        let goes_apart = |process| name(process).as_deref() == Some("cat");
        let process = loop {
            let own = [apart.id()].into_iter().chain(below(apart.id()));
            if let Some(process) = own.into_iter().find(|process| goes_apart(*process)) {
                break process;
            }
            assert!(begin.elapsed().as_secs() < 5, "nothing came");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(!has_terminal(process));
        drop(apart.stdin.take());
        apart.wait().expect("gone");
    }
}
