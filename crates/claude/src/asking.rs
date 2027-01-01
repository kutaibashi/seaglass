//! Asks Claude Code about itself. Such a question reaches no model, costs
//! nothing and is not saved. Others can be asked in the same way.

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use crate::running::usual_account;

/// How long an answer may take.
const LONGEST: Duration = Duration::from_secs(30);
/// How often somebody who waits is asked whether to go on.
const OFTEN: Duration = Duration::from_millis(50);
/// A longer answer is none.
const LARGEST: u64 = 1024 * 1024;

/// A program that can be asked about itself.
#[derive(Clone, Debug)]
pub struct Asker {
    /// The program.
    pub program: PathBuf,
    /// The person's own folder.
    pub home: PathBuf,
    /// An empty folder to ask in, so that nothing of a project is read.
    pub folder: PathBuf,
    /// The variables it finds.
    pub variables: Vec<(OsString, OsString)>,
}

/// The Claude Code that a person would start.
#[must_use]
pub fn find_program(home: &Path, path: &OsStr) -> Option<PathBuf> {
    find("claude", home, path)
}

/// The program that a person would start with a command.
#[must_use]
pub fn find(command: &str, home: &Path, path: &OsStr) -> Option<PathBuf> {
    let usual = [home.join(".local/bin"), home.join(".claude/local")];
    let folders = std::env::split_paths(path).chain(usual);
    folders
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| {
            let named = |ending: &&str| folder.join(format!("{command}{ending}"));
            ENDINGS.iter().map(named).collect::<Vec<_>>()
        })
        .find(|program| can_run(program))
}

/// How the file of a program may end.
const ENDINGS: &[&str] = if cfg!(windows) {
    &[".exe", ".cmd"]
} else {
    &[""]
};

fn can_run(program: &Path) -> bool {
    #[cfg(unix)]
    let allowed = |facts: &std::fs::Metadata| {
        std::os::unix::fs::PermissionsExt::mode(&facts.permissions()) & 0o111 != 0
    };
    // There the name says it.
    #[cfg(windows)]
    let allowed = |_: &std::fs::Metadata| true;
    std::fs::metadata(program).is_ok_and(|facts| facts.is_file() && allowed(&facts))
}

impl Asker {
    /// What starts the program in the empty folder, with the variables of the person.
    #[must_use]
    pub fn command(&self) -> Option<Command> {
        std::fs::create_dir_all(&self.folder).ok()?;
        let mut command = processes::quiet(&self.program);
        command
            .current_dir(&self.folder)
            .env_clear()
            .envs(self.variables.iter().cloned())
            .env(
                if cfg!(windows) { "USERPROFILE" } else { "HOME" },
                &self.home,
            )
            .env("PWD", &self.folder);
        Some(command)
    }

    /// Asks Claude Code something in the name of an account. `None` when no answer
    /// came, or `goes_on` said that nobody waits for it any more.
    #[must_use]
    pub fn ask(
        &self,
        account: &Path,
        question: &[&str],
        goes_on: impl Fn() -> bool,
    ) -> Option<String> {
        let mut command = self.command()?;
        command
            .arg("-p")
            .args(question)
            // None of the person's settings, so none of their plugins and hooks.
            .args(["--setting-sources", "", "--strict-mcp-config"])
            .arg("--no-session-persistence")
            .env_remove("CLAUDE_CONFIG_DIR")
            // A question is no moment to install a new version.
            .env("DISABLE_AUTOUPDATER", "1");
        if account != usual_account(&self.home) {
            command.env("CLAUDE_CONFIG_DIR", account);
        }
        hear(command, LONGEST, goes_on)
    }
}

/// Starts a program that only answers, and waits for that. `None` when no answer came
/// in time, or `goes_on` said that nobody waits for it any more.
#[must_use]
pub fn hear(mut command: Command, longest: Duration, goes_on: impl Fn() -> bool) -> Option<String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let answer = answer(&mut child, longest, goes_on);
    if answer.is_none() {
        // Fails only when it has ended already.
        let _ended = child.kill().is_err();
    }
    let worked = child.wait().is_ok_and(|status| status.success());
    answer.filter(|_| worked)
}

fn answer(child: &mut Child, longest: Duration, goes_on: impl Fn() -> bool) -> Option<String> {
    let output = child.stdout.take()?;
    let (tell, told) = channel();
    std::thread::Builder::new()
        .name("answer".to_owned())
        .spawn(move || {
            let mut text = String::new();
            let read = output.take(LARGEST).read_to_string(&mut text);
            // Nobody may wait for it any more.
            let _late = tell.send(read.is_ok().then_some(text)).is_err();
        })
        .ok()?;
    let end = Instant::now() + longest;
    while goes_on() && Instant::now() < end {
        match told.recv_timeout(OFTEN) {
            Ok(answer) => return answer,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
    None
}

// They stand in for it with scripts.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct Desk {
        folder: tempfile::TempDir,
        asker: Asker,
    }

    impl Desk {
        fn new(script: &str) -> Self {
            let folder = tempfile::tempdir().expect("a folder");
            let program = folder.path().join("bin/claude");
            std::fs::create_dir(folder.path().join("bin")).expect("a folder");
            std::fs::write(&program, format!("#!/bin/bash\n{script}\n")).expect("written");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
                .expect("allowed");
            let asker = Asker {
                program,
                home: folder.path().to_owned(),
                folder: folder.path().join("empty"),
                variables: vec![
                    ("PATH".into(), "/usr/bin:/bin".into()),
                    ("CLAUDE_CONFIG_DIR".into(), "/another".into()),
                ],
            };
            Self { folder, asker }
        }
    }

    #[test]
    fn the_account_is_asked_in_an_empty_folder() {
        let desk = Desk::new(r#"echo "${CLAUDE_CONFIG_DIR-none} ${PWD##*/} $#: $*""#);
        let work = Path::new("/home/me/.claude-work");
        let options = "--setting-sources  --strict-mcp-config --no-session-persistence";
        assert_eq!(
            desk.asker.ask(work, &["/usage"], || true),
            Some(format!(
                "/home/me/.claude-work empty 6: -p /usage {options}\n"
            ))
        );
        // The usual account works only without its name.
        let usual = desk.folder.path().join(".claude");
        let answer = desk
            .asker
            .ask(&usual, &["/context", "--model", "opus"], || true);
        assert_eq!(
            answer,
            Some(format!(
                "none empty 8: -p /context --model opus {options}\n"
            ))
        );
    }

    #[test]
    fn nobody_waits_for_an_answer_that_does_not_come() {
        let begin = Instant::now();
        let slow = Desk::new("sleep 20");
        let enough = || begin.elapsed() < Duration::from_millis(200);
        assert_eq!(slow.asker.ask(Path::new("/a"), &["/usage"], enough), None);
        assert!(begin.elapsed() < Duration::from_secs(5));
        let failed = Desk::new("echo no; exit 1");
        assert_eq!(
            failed.asker.ask(Path::new("/a"), &["/usage"], || true),
            None
        );
        let mut gone = failed.asker;
        gone.program = "/no/such/program".into();
        assert_eq!(gone.ask(Path::new("/a"), &["/usage"], || true), None);
    }

    #[test]
    fn the_program_of_the_person_is_found() {
        let desk = Desk::new("");
        let home = desk.folder.path();
        let bin = home.join("bin");
        assert_eq!(find_program(home, OsStr::new("/no/such:relative")), None);
        assert_eq!(
            find_program(home, bin.as_os_str()),
            Some(bin.join("claude"))
        );
        std::fs::create_dir_all(home.join(".local/bin")).expect("a folder");
        std::fs::copy(bin.join("claude"), home.join(".local/bin/claude")).expect("copied");
        assert_eq!(
            find_program(home, OsStr::new("")),
            Some(home.join(".local/bin/claude"))
        );
    }
}
