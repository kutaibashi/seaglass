//! What the programs that run on this computer say about themselves.
//!
//! Linux and Windows keep this in places of their own. The rest of Seaglass asks
//! here and need not know which of them it runs on.

#[cfg(unix)]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use linux as system;
#[cfg(windows)]
use windows as system;

pub use system::{
    Began, all, arguments, began, below, folder, has_terminal, in_terminal_of, name, open_files,
    parent, started, variable,
};
#[cfg(windows)]
pub use windows::end;

/// Starts a program that works out of sight. On Windows, one that writes text
/// would open a window of its own for it.
#[must_use]
pub fn quiet(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[cfg_attr(unix, expect(unused_mut, reason = "Windows has to be told"))]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        const NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut command, NO_WINDOW);
    }
    command
}

/// Whether one process was started by another, directly or through others.
#[must_use]
pub fn is_below(process: u32, above: u32) -> bool {
    let mut process = process;
    // Longer chains are nothing a terminal has.
    for _ in 0..64 {
        match parent(process) {
            Some(parent) if parent == above => return true,
            Some(parent) if parent > 1 => process = parent,
            _ => return false,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_program_is_known() {
        let me = std::process::id();
        let words = arguments(me).expect("its words");
        assert_eq!(words.len(), std::env::args().count());
        assert!(name(me).is_some_and(|name| name.starts_with("processes")));
        assert_eq!(folder(me), std::env::current_dir().ok());
        let path = std::env::var_os("PATH").expect("a path");
        assert_eq!(variable(me, "PATH"), Some(Some(path)));
        assert_eq!(variable(me, "SEAGLASS_NOBODY_SETS_THIS"), Some(None));
        let above = parent(me).expect("somebody started it");
        assert!(is_below(me, above) && !is_below(above, me));
        assert!(began(me).is_some());
        assert_eq!(began(me), began(me));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let now = i64::try_from(now.expect("after 1970").as_secs()).expect("a number");
        assert!(started(me).is_some_and(|at| (now - 600..=now + 2).contains(&at)));
        assert!(all().contains(&me) && all().contains(&above));
    }

    #[test]
    fn what_a_shell_has_started_is_below_it() {
        let words: &[&str] = if cfg!(windows) {
            &["cmd", "/c", "findstr x & rem"]
        } else {
            &["sh", "-c", "cat; :"]
        };
        let mut shell = quiet(words[0])
            .args(&words[1..])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("a shell");
        let begin = std::time::Instant::now();
        let started = loop {
            if let [started] = below(shell.id())[..] {
                break started;
            }
            assert!(begin.elapsed().as_secs() < 5, "nothing came");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(is_below(started, shell.id()) && is_below(started, std::process::id()));
        // Both end when there is nothing more to read.
        drop(shell.stdin.take());
        shell.wait().expect("gone");
    }

    #[test]
    fn a_program_that_is_not_there_says_nothing() {
        // No system gives this number.
        let nobody = u32::MAX - 1;
        assert_eq!(name(nobody), None);
        assert_eq!(arguments(nobody), None);
        assert_eq!(variable(nobody, "PATH"), None);
        assert_eq!(folder(nobody), None);
        assert_eq!(began(nobody), None);
        assert!(below(nobody).is_empty() && in_terminal_of(nobody).is_empty());
        assert!(open_files(nobody).is_empty() && !all().contains(&nobody));
    }
}
