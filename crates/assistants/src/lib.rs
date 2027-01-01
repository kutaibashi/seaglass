//! Which AI program a process is, with which profile it runs, and what it asks.

use std::path::{Path, PathBuf};

pub use asked::{Asked, asked};
pub use choices::{Choice, choices};

mod asked;
mod choices;

/// An AI program that people talk to in a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Assistant {
    /// Claude Code.
    Claude,
    /// Codex of `OpenAI`.
    Codex,
    /// Antigravity of Google.
    Antigravity,
    /// Gemini CLI of Google.
    Gemini,
    /// Copilot of GitHub.
    Copilot,
    /// `OpenCode`.
    OpenCode,
    /// The agent of Cursor.
    Cursor,
    /// Qwen Code.
    Qwen,
}

/// The commands that start them. A name that other programs have as well is not
/// among them.
const COMMANDS: [(&str, Assistant); 8] = [
    ("claude", Assistant::Claude),
    ("codex", Assistant::Codex),
    ("agy", Assistant::Antigravity),
    ("gemini", Assistant::Gemini),
    ("copilot", Assistant::Copilot),
    ("opencode", Assistant::OpenCode),
    ("cursor-agent", Assistant::Cursor),
    ("qwen", Assistant::Qwen),
];

/// The folders that `npm` puts some of them into.
const PACKAGES: [(&str, Assistant); 4] = [
    ("claude-code", Assistant::Claude),
    ("codex", Assistant::Codex),
    ("gemini-cli", Assistant::Gemini),
    ("qwen-code", Assistant::Qwen),
];

/// What a process is called while it runs a script.
const RUNNERS: [&str; 4] = ["node", "node-MainThread", "MainThread", "bun"];

impl Assistant {
    /// The one that a command starts.
    #[must_use]
    pub fn of_command(command: &str) -> Option<Self> {
        let known = COMMANDS.iter().find(|(name, _)| *name == command);
        known.map(|(_, assistant)| *assistant)
    }

    /// The one that calls itself so when it says how it stands.
    #[must_use]
    pub fn of_report(app: &str) -> Option<Self> {
        match app {
            "claude-code" => Some(Self::Claude),
            "antigravity" => Some(Self::Antigravity),
            app => Self::of_command(app),
        }
    }

    /// The command that starts it.
    #[must_use]
    pub fn command(self) -> &'static str {
        let known = COMMANDS.iter().find(|(_, assistant)| *assistant == self);
        known.map_or("", |(name, _)| *name)
    }

    /// Every one there is.
    pub fn all() -> impl Iterator<Item = Self> {
        COMMANDS.iter().map(|(_, assistant)| *assistant)
    }

    /// What its maker calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
            Self::Gemini => "Gemini",
            Self::Copilot => "Copilot",
            Self::OpenCode => "OpenCode",
            Self::Cursor => "Cursor",
            Self::Qwen => "Qwen Code",
        }
    }

    /// The one that a process is.
    #[must_use]
    pub fn of_process(process: u32) -> Option<Self> {
        let name = processes::name(process)?;
        Self::of_command(&name).or_else(|| {
            RUNNERS
                .contains(&&*name)
                .then(|| of_script(&processes::arguments(process)?))?
        })
    }

    /// The profile it runs with, empty for its usual one. `None` where it has no
    /// profiles, and while it can't be told.
    #[must_use]
    pub fn profile(self, process: u32) -> Option<String> {
        let of_variable = |name| Some(self.named(&folder_in(process, name)?));
        match self {
            Self::Claude => of_variable("CLAUDE_CONFIG_DIR"),
            Self::Codex => {
                chosen(&processes::arguments(process)?).or_else(|| of_variable("CODEX_HOME"))
            }
            _ => None,
        }
    }

    /// The profile whose things are in a folder: `work` for `~/.claude-work`,
    /// and nothing for `~/.claude`.
    #[must_use]
    pub fn named(self, folder: &Path) -> String {
        let usual = match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            _ => "",
        };
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let name = name.trim_start_matches('.');
        let own = match name.strip_prefix(usual) {
            Some("") => "",
            // Another word may only begin like it.
            Some(rest) => rest.strip_prefix(['-', '_', '.']).unwrap_or(name),
            None => name,
        };
        own.to_owned()
    }
}

/// What an AI tells through the title of its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// It works.
    Works,
    /// It asks the person something.
    Asks,
    /// Neither of them.
    Nothing,
}

/// Reads the title of an AI: one that works has a turning sign before it.
#[must_use]
pub fn told_by(title: &str) -> Told {
    let title = title.trim_start();
    if title.starts_with('[') && title.contains("Action Required") {
        return Told::Asks;
    }
    let turns = title.starts_with(|sign| ('\u{2801}'..='\u{28ff}').contains(&sign));
    if turns { Told::Works } else { Told::Nothing }
}

/// The folder that one variable of a process names, empty where it names none.
/// `None` while it can't be told: a process that is just starting has its name
/// before it has its variables.
#[must_use]
pub fn folder_in(process: u32, variable: &str) -> Option<PathBuf> {
    let folder = processes::variable(process, variable)?;
    Some(folder.unwrap_or_default().into())
}

/// What the script is that a program such as `node` runs.
fn of_script(words: &[String]) -> Option<Assistant> {
    let script = words.iter().skip(1).find(|word| !word.starts_with('-'))?;
    let script = Path::new(script);
    let name = script.file_stem()?.to_str()?;
    // Windows shows the file itself, where Linux shows the name of a link to it.
    let of_package = |part: &std::ffi::OsStr| PACKAGES.iter().find(|(name, _)| part == *name);
    let package = || script.iter().find_map(of_package);
    Assistant::of_command(name).or_else(|| package().map(|(_, assistant)| *assistant))
}

/// The profile named in the words Codex was started with.
fn chosen(words: &[String]) -> Option<String> {
    let mut words = words
        .iter()
        .skip(1)
        .map(String::as_str)
        .take_while(|word| *word != "--");
    while let Some(word) = words.next() {
        let name = match word {
            "-p" | "--profile" => words.next(),
            _ => word.strip_prefix("--profile="),
        };
        if let Some(name) = name.filter(|name| !name.is_empty()) {
            return Some(name.to_owned());
        }
    }
    None
}

// Those that start programs do it with scripts.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    /// A program of this name that waits, until it is dropped.
    struct Fake {
        child: Child,
        _folder: tempfile::TempDir,
    }

    impl Fake {
        fn start(name: &str, words: &[&str], variables: &[(&str, &str)]) -> Self {
            let folder = tempfile::tempdir().expect("a folder");
            let path = folder.path().join(name);
            // `read` is part of the shell, so nothing else is started.
            std::fs::write(&path, "#!/bin/bash\nread -r _\n").expect("written");
            std::fs::set_permissions(&path, PermissionsExt::from_mode(0o755)).expect("allowed");
            let mut command = Command::new(&path);
            command
                .args(words)
                .env_remove("CLAUDE_CONFIG_DIR")
                .env_remove("CODEX_HOME")
                .envs(variables.iter().copied())
                .stdin(Stdio::piped());
            // A program that another test starts in this moment holds the script open
            // for a blink.
            let child = soon(|| command.spawn().ok()).expect("started");
            Self {
                child,
                _folder: folder,
            }
        }

        fn assistant(&self) -> Option<Assistant> {
            soon(|| Assistant::of_process(self.child.id()))
        }

        fn profile(&self) -> Option<String> {
            let assistant = self.assistant()?;
            soon(|| assistant.profile(self.child.id()))
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _gone = self.child.kill().is_ok() && self.child.wait().is_ok();
        }
    }

    /// It takes a moment until a process is the program that was started.
    fn soon<T>(mut look: impl FnMut() -> Option<T>) -> Option<T> {
        let begin = Instant::now();
        loop {
            let found = look();
            if found.is_some() || begin.elapsed() > Duration::from_secs(5) {
                return found;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn a_running_program_is_known_by_its_name() {
        for (command, assistant) in COMMANDS {
            assert_eq!(Fake::start(command, &[], &[]).assistant(), Some(assistant));
        }
        assert_eq!(Assistant::of_process(std::process::id()), None);
        assert_eq!(Assistant::of_process(0), None);
    }

    #[test]
    fn a_title_tells_who_works_and_who_asks() {
        assert_eq!(told_by("⠹ موقعي"), Told::Works);
        assert_eq!(told_by("[ ! ] Action Required | موقعي"), Told::Asks);
        assert_eq!(told_by("[ . ] Action Required"), Told::Asks);
        assert_eq!(told_by("موقعي"), Told::Nothing);
        assert_eq!(told_by("fix: Action Required"), Told::Nothing);
        assert_eq!(told_by(""), Told::Nothing);
    }

    #[test]
    fn a_report_names_its_ai() {
        assert_eq!(Assistant::of_report("claude-code"), Some(Assistant::Claude));
        assert_eq!(Assistant::of_report("codex"), Some(Assistant::Codex));
        assert_eq!(
            Assistant::of_report("antigravity"),
            Some(Assistant::Antigravity)
        );
        assert_eq!(Assistant::of_report("make"), None);
        for assistant in Assistant::all() {
            assert_eq!(Assistant::of_command(assistant.command()), Some(assistant));
        }
    }

    #[test]
    fn a_script_is_known_by_its_file() {
        let of = |line| of_script(&words(line));
        assert_eq!(of("node /usr/bin/gemini"), Some(Assistant::Gemini));
        assert_eq!(
            of("node --no-warnings /opt/x/qwen.js -p"),
            Some(Assistant::Qwen)
        );
        let installed = "node /usr/lib/node_modules/@anthropic-ai/claude-code/cli.js";
        assert_eq!(of(installed), Some(Assistant::Claude));
        assert_eq!(of("node server.js gemini"), None);
        assert_eq!(of("node"), None);
    }

    #[test]
    fn the_folder_of_claude_names_the_profile() {
        let named = |folder: &str| Assistant::Claude.named(Path::new(folder));
        assert_eq!(named("/home/me/.claude"), "");
        assert_eq!(named("/home/me/.claude-work"), "work");
        assert_eq!(named("/home/me/.claude_عمل/"), "عمل");
        assert_eq!(named("/home/me/accounts/second"), "second");
        assert_eq!(named("/home/me/claudette"), "claudette");
        assert_eq!(named("/"), "");
    }

    #[test]
    fn a_running_claude_has_the_profile_of_its_folder() {
        let folder = [("CLAUDE_CONFIG_DIR", "/home/me/.claude-work")];
        // Often, because the first moment of a process is short.
        for _ in 0..40 {
            let work = Fake::start("claude", &[], &folder);
            assert_eq!(work.profile().as_deref(), Some("work"));
        }
        let usual = Fake::start("claude", &[], &[]);
        assert_eq!(usual.profile().as_deref(), Some(""));
    }

    #[test]
    fn codex_is_told_its_profile() {
        let of = |line| chosen(&words(line));
        assert_eq!(of("codex -p review").as_deref(), Some("review"));
        assert_eq!(of("codex exec --profile=fast x").as_deref(), Some("fast"));
        assert_eq!(of("codex --profile"), None);
        assert_eq!(of("codex -- -p review"), None);
        let home = [("CODEX_HOME", "/home/me/.codex-second")];
        let second = Fake::start("codex", &[], &home);
        assert_eq!(second.assistant(), Some(Assistant::Codex));
        assert_eq!(second.profile().as_deref(), Some("second"));
        // What was typed counts more than the folder.
        // Often, because the first moment of a process is short.
        for _ in 0..200 {
            let review = Fake::start("codex", &["-p", "review"], &home);
            assert_eq!(review.profile().as_deref(), Some("review"));
        }
    }

    #[test]
    fn one_without_profiles_has_none() {
        let fake = Fake::start("agy", &["-p", "hello"], &[]);
        assert_eq!(fake.assistant(), Some(Assistant::Antigravity));
        assert_eq!(Assistant::Antigravity.profile(fake.child.id()), None);
    }
}
