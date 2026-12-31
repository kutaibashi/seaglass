//! Real Bash with our script, in a home of its own.

// These start the programs of Linux. For Windows, see `windows.rs`.
#![cfg(unix)]

mod common;

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use assistants::Assistant;
use common::{LIMIT, line, wait_for};
use grid::{OnTop, Role, Screen};
use tempfile::TempDir;
use term::{
    At, Command, Copied, MouseButton, MouseEvent, MouseKind, Origin, Reason, Session,
    SessionOptions, shell_program,
};

const BASHRC: &str = r#"
alias hi='echo مرحبا'
alias ll='ls -l'
turn=0
PROMPT_COMMAND='turn=$((turn + 1)); PS1="me$turn> "'
"#;

struct Desk {
    session: Session,
    home: TempDir,
    _ours: TempDir,
}

impl Desk {
    fn new() -> Self {
        let home = TempDir::new().expect("a folder");
        std::fs::write(home.path().join(".bashrc"), BASHRC).expect("written");
        std::fs::write(home.path().join("تقرير.txt"), "سطر").expect("written");
        let ours = TempDir::new().expect("a folder");
        let mut variable = OsString::from("HOME=");
        variable.push(home.path());
        let mut program = vec!["/usr/bin/env".into(), variable];
        program.extend(shell_program("/bin/bash".into(), ours.path()));
        let session = Session::start(SessionOptions {
            program,
            folder: home.path().to_owned(),
            cols: 80,
            rows: 24,
            before: String::new(),
            keep: None,
            lines: term::USUAL_LINES,
            variables: vec![
                (
                    "SEAGLASS_ACCOUNT".into(),
                    Some(home.path().join("account").into()),
                ),
                ("CLAUDE_CONFIG_DIR".into(), None),
            ],
        })
        .expect("Bash starts");
        let desk = Self {
            session,
            home,
            _ours: ours,
        };
        desk.shows("me1>");
        desk
    }

    fn script(&self, name: &str, text: &str) {
        let path = self.home.path().join(name);
        std::fs::write(&path, text).expect("written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("allowed");
    }

    /// Chooses the account of Claude Code for this session.
    fn account(&self, folder: &str) {
        let new = self.home.path().join("account.new");
        std::fs::write(&new, format!("{folder}\0")).expect("written");
        std::fs::rename(new, self.home.path().join("account")).expect("moved");
        self.session.account_changed();
    }

    /// Waits for a row with exactly this text.
    fn shows(&self, text: &str) -> (Screen, usize) {
        let screen = wait_for(&self.session, |screen| row_of(screen, text).is_some());
        let row = row_of(&screen, text).expect("it was just there");
        (screen, row)
    }

    /// Runs a command and waits for the prompt after it.
    fn run(&self, command: &str, next_prompt: &str) -> Screen {
        self.session
            .send(Command::Input(format!("{command}\n").into()));
        self.shows(next_prompt).0
    }

    fn until(&self, what: &str, mut done: impl FnMut(&Session) -> bool) {
        let begin = Instant::now();
        while !done(&self.session) {
            assert!(
                begin.elapsed() < LIMIT,
                "{what}: {:?}",
                self.session.shell()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn row_of(screen: &Screen, text: &str) -> Option<usize> {
    (0..screen.lines.len()).find(|row| line(screen, *row) == text)
}

/// Whether the row that begins with a text belongs to a listing.
fn lists(screen: &Screen, beginning: &str) -> bool {
    let row = (0..screen.lines.len())
        .rfind(|row| line(screen, *row).starts_with(beginning))
        .expect("the row is there");
    screen.listing[row]
}

#[test]
fn the_persons_own_settings_still_work() {
    let desk = Desk::new();
    let screen = desk.run("hi", "me2>");
    assert_eq!(line(&screen, 1), "مرحبا");
    assert_eq!(line(&screen, 0), "me1> hi");
}

#[test]
fn prompt_typed_text_and_output_are_told_apart() {
    let desk = Desk::new();
    let screen = desk.run("hi", "me2>");
    let roles = |row: usize, cells: std::ops::Range<usize>| {
        let cells = &screen.lines[row].cells[cells];
        assert!(cells.iter().all(|cell| cell.role == cells[0].role));
        cells[0].role
    };
    assert_eq!(roles(0, 0..4), Role::Prompt);
    assert_eq!(roles(0, 5..7), Role::Input);
    assert_eq!(roles(1, 0..5), Role::Output);
}

#[test]
fn the_shell_says_how_commands_end_and_where_it_is() {
    let desk = Desk::new();
    desk.until("at the first prompt", |session| session.shell().at_prompt);
    assert_eq!(desk.session.shell().last_code, None);
    desk.run("false", "me2>");
    desk.until("false gives 1", |session| {
        session.shell().last_code == Some(1)
    });
    desk.run("true", "me3>");
    desk.until("true gives 0", |session| {
        session.shell().last_code == Some(0)
    });

    let folder = desk.home.path().join("مجلد 100%; جديد");
    std::fs::create_dir(&folder).expect("a folder");
    desk.run("cd مجلد*", "me4>");
    desk.until("the folder is known", |session| {
        session.shell().folder.as_ref() == Some(&folder)
    });
    desk.run("cd /tmp", "me5>");
    desk.until("the next folder is known", |session| {
        session.shell().folder == Some(PathBuf::from("/tmp"))
    });
}

#[test]
fn a_running_command_is_known() {
    let desk = Desk::new();
    desk.session.send(Command::Input("hi; read -r x\n".into()));
    desk.until("it runs", |session| session.shell().running.is_some());
    let shell = desk.session.shell();
    // The alias is written out, because its name says nothing.
    assert_eq!(shell.running.as_deref(), Some("echo مرحبا; read -r x"));
    assert!(!shell.at_prompt);
    desk.session.send(Command::Input("\n".into()));
    desk.until("it ended", |session| {
        session.shell().at_prompt && session.shell().running.is_none()
    });
}

#[test]
fn an_empty_line_is_no_command() {
    let desk = Desk::new();
    desk.run("false", "me2>");
    desk.run("", "me3>");
    desk.until("the prompt is back", |session| session.shell().at_prompt);
    assert_eq!(desk.session.shell().last_code, Some(1));
}

#[test]
fn only_the_output_of_listing_commands_is_a_listing() {
    let desk = Desk::new();
    let screen = desk.run("ls", "me2>");
    assert!(lists(&screen, "تقرير"));
    assert!(!lists(&screen, "me1>"));
    assert!(!lists(&screen, "me2>"));

    let screen = desk.run("hi", "me3>");
    assert!(!lists(&screen, "مرحبا"));
    assert!(screen.listing[1], "the first listing stays one");

    let screen = desk.run("ll", "me4>");
    assert!(lists(&screen, "-rw"));
    let screen = desk.run("X=1 ls -1 | cat", "me5>");
    let row = row_of(&screen, "me5>").expect("the prompt");
    assert!(screen.listing[row - 1]);
}

#[test]
fn a_cleared_listing_marks_nothing_new() {
    let desk = Desk::new();
    desk.run("ls", "me2>");
    desk.session
        .send(Command::Input("printf '\\033[2J\\033[H'\n".into()));
    wait_for(&desk.session, |screen| line(screen, 0) == "me3>");
    let screen = desk.run("hi", "me4>");
    assert_eq!(line(&screen, 1), "مرحبا");
    assert!(screen.listing.iter().all(|listing| !listing));
}

#[test]
fn a_listing_in_a_pager_is_one_too() {
    let desk = Desk::new();
    desk.script(
        "tree",
        "#!/bin/sh\nprintf '\\033[?1049hملف'\nread -r x\nprintf '\\033[?1049l'\n",
    );
    desk.session.send(Command::Input("./tree\n".into()));
    let (screen, row) = desk.shows("ملف");
    assert!(screen.listing[row]);
    desk.session.send(Command::Input("\n".into()));
    let screen = desk.shows("me2>").0;
    assert!(!lists(&screen, "me2>"));
}

#[test]
fn nothing_of_the_persons_is_changed() {
    let desk = Desk::new();
    desk.run("hi", "me2>");
    let names = |folder: &Path| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .expect("readable")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into()
            })
            // Bash's own.
            .filter(|name| name != ".bash_history")
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(desk.home.path()), [".bashrc", "تقرير.txt"]);
    let bashrc = std::fs::read_to_string(desk.home.path().join(".bashrc")).expect("readable");
    assert_eq!(bashrc, BASHRC);
}

#[test]
fn the_program_in_front_is_known() {
    let desk = Desk::new();
    assert!(in_front(&desk.session, "bash", None));
    desk.script("claude", "#!/bin/sh\nread -r x\n");
    desk.session.send(Command::Input("./claude\n".into()));
    desk.until("claude is in front", |session| {
        in_front(session, "claude", Some(Assistant::Claude))
    });
    desk.session.send(Command::Input("\n".into()));
    desk.until("Bash is back", |session| in_front(session, "bash", None));
}

fn in_front(session: &Session, name: &str, assistant: Option<Assistant>) -> bool {
    session
        .foreground()
        .is_some_and(|program| program.name == name && program.assistant == assistant)
}

#[test]
fn claude_started_by_a_script_is_found() {
    let desk = Desk::new();
    desk.script("claude", "#!/bin/sh\nread -r x\n");
    desk.script("start-claude", "#!/bin/sh\n./claude\n:\n");
    desk.session.send(Command::Input("./start-claude\n".into()));
    desk.until("claude is found", |session| {
        in_front(session, "claude", Some(Assistant::Claude))
    });
    let process = desk.session.foreground().map(|program| program.process);
    let name = std::fs::read_to_string(format!("/proc/{}/comm", process.unwrap_or_default()));
    assert_eq!(name.ok().as_deref(), Some("claude\n"));
}

#[test]
fn other_assistants_are_told_apart() {
    let desk = Desk::new();
    desk.script("codex", "#!/bin/sh\nread -r x\n");
    desk.script("agy", "#!/bin/sh\nread -r x\n");
    desk.script("start-agy", "#!/bin/sh\n./agy\n:\n");
    desk.session.send(Command::Input("./codex\n".into()));
    desk.until("codex is in front", |session| {
        in_front(session, "codex", Some(Assistant::Codex))
    });
    desk.session.send(Command::Input("\n./start-agy\n".into()));
    desk.until("the other is in front", |session| {
        in_front(session, "agy", Some(Assistant::Antigravity))
    });
}

#[test]
fn programs_in_front_and_behind_are_listed() {
    let desk = Desk::new();
    assert_eq!(desk.session.programs(), []);
    desk.session
        .send(Command::Input("sleep 50 & cat | sort\n".into()));
    let names = |session: &Session| -> Vec<String> {
        let mut names: Vec<_> = session
            .programs()
            .into_iter()
            .map(|program| program.name)
            .collect();
        names.sort();
        names
    };
    // One name for each group of programs that work together.
    desk.until("both are listed", |session| {
        names(session) == ["cat", "sleep"]
    });
}

#[test]
fn the_shell_counts_its_commands_and_their_time() {
    let desk = Desk::new();
    desk.until("the marks are known", |session| session.shell().marked);
    assert_eq!(desk.session.shell().ended, 0);
    desk.run("sleep 0.3", "me2>");
    desk.until("one ended", |session| session.shell().ended == 1);
    let took = desk.session.shell().took;
    // Its beginning can be heard a little late.
    assert!(took >= Duration::from_millis(250), "{took:?}");
    desk.run("true; true", "me3>");
    desk.until("two ended", |session| session.shell().ended == 2);
    assert!(desk.session.shell().took < Duration::from_millis(250));
    // An empty line runs nothing.
    desk.run("", "me4>");
    assert_eq!(desk.session.shell().ended, 2);
}

#[test]
fn it_is_known_whether_something_stands_at_the_prompt() {
    let desk = Desk::new();
    let is = |prompts: u64, typed: bool| {
        desk.until("another state", |session| {
            let shell = session.shell();
            shell.at_prompt && (shell.prompts, shell.typed) == (prompts, typed)
        });
    };
    is(1, false);
    write(&desk, "ملف");
    is(1, true);
    write(&desk, "\u{15}");
    is(1, false);
    // Without a command, too, it begins to wait again.
    write(&desk, "\r");
    is(2, false);
    // What was typed while another command ran.
    write(&desk, "sleep 0.3\r");
    desk.until("it runs", |session| !session.shell().at_prompt);
    write(&desk, "echo");
    is(3, true);
}

#[test]
fn a_command_with_a_blank_in_front_is_not_named() {
    let desk = Desk::new();
    desk.run("HISTCONTROL=ignoreboth", "me2>");
    desk.run("ls", "me3>");
    desk.session.send(Command::Input(" read -r x\n".into()));
    desk.until("it runs", |session| session.shell().running.is_some());
    // The history holds only the one before it.
    assert_eq!(desk.session.shell().running.as_deref(), Some(""));
    desk.session.send(Command::Input("\n".into()));
    desk.shows("me4>");
    // Neither does it hold a command twice, but this one is no secret.
    desk.run("read -r x < .bashrc", "me5>");
    desk.session.send(Command::Input("read -r x\n".into()));
    desk.until("it runs", |session| session.shell().running.is_some());
    desk.session.send(Command::Input("\n".into()));
    desk.shows("me6>");
    desk.session.send(Command::Input("read -r x\n".into()));
    desk.until("it runs again", |session| {
        session.shell().running.as_deref() == Some("read -r x")
    });
}

fn shown(screen: &Screen, text: &str) {
    let rows: Vec<_> = (0..screen.lines.len())
        .map(|row| line(screen, row))
        .collect();
    assert!(rows.contains(&text), "{text}: {rows:#?}");
}

/// Programs that say whether they were told that pictures can be drawn here.
fn telling() -> Desk {
    let desk = Desk::new();
    std::fs::create_dir(desk.home.path().join("bin")).expect("made");
    for name in ["claude", "tmux", "screen"] {
        let text = format!(
            "#!/bin/sh\necho \"{name} ${{CLAUDE_CODE_IMAGE_THUMBNAILS-no}} \
             ${{CLAUDE_CODE_FORCE_TERMINAL_IMAGES-no}} $*\"\n"
        );
        desk.script(&format!("bin/{name}"), &text);
    }
    desk.run("PATH=~/bin:$PATH", "me2>");
    desk
}

#[test]
fn only_claude_is_told_that_pictures_can_be_drawn() {
    let desk = telling();
    let screen = desk.run("claude 'a  b' c", "me3>");
    shown(&screen, "claude 1 1 a  b c");
    let screen = desk.run("CLAUDE_CONFIG_DIR=/x claude --resume 1", "me4>");
    shown(&screen, "claude 1 1 --resume 1");
    // Inside of these, no picture gets through, and only empty boxes would be left.
    let screen = desk.run("tmux; screen", "me5>");
    shown(&screen, "tmux no no");
    shown(&screen, "screen no no");
    let screen = desk.run("env | grep -c IMAGES", "me6>");
    shown(&screen, "0");
}

#[test]
fn whoever_wants_no_pictures_gets_none() {
    let desk = telling();
    desk.run("export CLAUDE_CODE_IMAGE_THUMBNAILS=0", "me3>");
    let screen = desk.run("claude", "me4>");
    shown(&screen, "claude 0 1");
    // What the person made of the name stays theirs.
    let own = "function claude { echo mine; }; alias claude='claude --own'\n";
    std::fs::write(desk.home.path().join(".bashrc"), format!("{BASHRC}{own}")).expect("written");
    let script = desk._ours.path().join("integration.bash");
    desk.run(&format!("exec bash --rcfile {}", script.display()), "me1>");
    let screen = desk.run("clear; claude", "me2>");
    shown(&screen, "mine");
    let own = "alias claude='claude --own'\n";
    std::fs::write(desk.home.path().join(".bashrc"), format!("{BASHRC}{own}")).expect("written");
    desk.run(&format!("exec bash --rcfile {}", script.display()), "me1>");
    let screen = desk.run("clear; claude", "me2>");
    shown(&screen, "claude 0 1 --own");
}

#[test]
fn a_claude_that_is_not_there_is_missed_in_the_usual_words() {
    let desk = Desk::new();
    desk.run("PATH=/nowhere", "me2>");
    let said = |command: &str, prompt: &str| {
        let screen = desk.run(command, prompt);
        let row = row_of(&screen, prompt).expect("it was just there");
        line(&screen, row - 1).to_owned()
    };
    let usual = said("nobody", "me3>");
    assert!(usual.contains("not found"), "{usual}");
    assert_eq!(said("claude", "me4>"), usual.replace("nobody", "claude"));
}

#[test]
fn other_shells_run_as_they_are() {
    let folder = TempDir::new().expect("a folder");
    assert_eq!(
        shell_program("/usr/bin/zsh".into(), folder.path()),
        [OsString::from("/usr/bin/zsh")]
    );
}

#[test]
fn what_runs_unseen_waits_at_the_prompt() {
    let desk = Desk::new();
    desk.until("the prompt is known", |session| session.shell().at_prompt);
    let line = "echo curl a.example";
    desk.session.send(Command::PasteUnseen(line.to_owned()));
    let mut question = None;
    let begin = Instant::now();
    while question.is_none() && begin.elapsed() < LIMIT {
        question = desk.session.take_question();
        std::thread::sleep(Duration::from_millis(5));
    }
    let question = question.expect("a question");
    assert_eq!(question.reason, Reason::RunsUnseen);
    assert_eq!(question.shown, line);
    desk.session.send(Command::PasteAnyway(question.text));
    desk.shows(&format!("me1> {line}"));
}

#[test]
fn lines_that_would_run_at_once_are_shown_first() {
    let desk = Desk::new();
    desk.run("bind 'set enable-bracketed-paste off'", "me2>");
    desk.run("", "me3>");
    desk.until("the prompt is known", |session| session.shell().at_prompt);
    desk.session.send(Command::Paste("hi\nfalse\n".to_owned()));
    let mut question = None;
    let begin = Instant::now();
    while question.is_none() && begin.elapsed() < LIMIT {
        question = desk.session.take_question();
        std::thread::sleep(Duration::from_millis(5));
    }
    let question = question.expect("a question");
    assert_eq!(question.reason, Reason::SeveralLines);
    desk.session.send(Command::PasteAnyway(question.text));
    desk.shows("me5>");
}

#[test]
fn a_program_cannot_pretend_to_be_the_shell() {
    let desk = Desk::new();
    desk.script(
        "far",
        r"#!/bin/bash
printf '\e]133;D;0\a\e]133;A\afar> \e]133;C;cmdline_url=touch%%20planted\areached\n'
env | grep -c TERMINAL_MARK
sleep 50
",
    );
    desk.session.send(Command::Input("./far\n".into()));
    // The secret of the marks is nobody else's.
    let (screen, row) = desk.shows("0");
    assert_eq!(line(&screen, row - 1), "far> reached");
    let shell = desk.session.shell();
    assert_eq!(shell.running.as_deref(), Some("./far"));
    assert_eq!((shell.at_prompt, shell.ended), (false, 0));
}

#[test]
fn a_command_too_long_to_tell_is_not_told_by_half() {
    let desk = Desk::new();
    let long = format!("sleep 50 # {}", "x".repeat(4100));
    desk.session
        .send(Command::Input(format!("{long}\n").into()));
    desk.until("it runs", |session| session.shell().running.is_some());
    assert_eq!(desk.session.shell().running.as_deref(), Some(""));
}

#[test]
fn every_command_is_told_with_its_place_and_end() {
    let desk = Desk::new();
    std::fs::create_dir(desk.home.path().join("موقعي")).expect("made");
    desk.run("cd موقعي", "me2>");
    desk.run("true; (exit 3)", "me3>");
    desk.run(" echo secret", "me4>");
    let runs = desk.session.take_runs();
    let told: Vec<_> = (runs.iter())
        .map(|run| (&*run.line, run.folder.clone(), run.code))
        .collect();
    let home = desk.home.path().to_owned();
    assert_eq!(
        told,
        [
            ("cd موقعي", Some(home.clone()), Some(0)),
            ("true; (exit 3)", Some(home.join("موقعي")), Some(3)),
        ]
    );
    assert!(runs[1].at.elapsed().expect("no jump") < LIMIT);
    assert_eq!(desk.session.take_runs(), []);
}

fn copied_output(desk: &Desk) -> Copied {
    desk.session.send(Command::CopyOutput);
    let begin = Instant::now();
    loop {
        if let Some(copied) = desk.session.take_copied() {
            return copied;
        }
        assert!(begin.elapsed() < LIMIT, "nothing was said about the output");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What the person wanted to copy.
fn by_hand(text: &str) -> Copied {
    Copied {
        text: text.to_owned(),
        origin: Origin::LastOutput,
    }
}

#[test]
fn the_keys_go_from_command_to_command() {
    let desk = Desk::new();
    desk.run("seq 101 160", "me2>");
    desk.run("seq 201 260", "me3>");
    let at_the_top = |text: &str| {
        wait_for(&desk.session, |screen| line(screen, 0) == text);
    };
    desk.session.send(Command::GoToCommand(-1));
    at_the_top("me2> seq 201 260");
    desk.session.send(Command::GoToCommand(-1));
    at_the_top("me1> seq 101 160");
    // There is none before the first one.
    desk.session.send(Command::GoToCommand(-1));
    desk.session.send(Command::GoToCommand(1));
    at_the_top("me2> seq 201 260");
    // The last one waits at the end.
    desk.session.send(Command::GoToCommand(1));
    desk.shows("me3>");
}

#[test]
fn everything_there_is_can_be_taken() {
    let desk = Desk::new();
    desk.run("seq 1 200; echo مرحبا", "me2>");
    desk.session.send(Command::TakeEverything);
    let begin = Instant::now();
    let taken = loop {
        if let Some(copied) = desk.session.take_copied() {
            break copied;
        }
        assert!(begin.elapsed() < LIMIT, "nothing came");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(taken.origin, Origin::Everything);
    let lines: Vec<_> = taken.text.lines().collect();
    assert_eq!(
        lines[1..=200],
        (1..=200).map(|n| n.to_string()).collect::<Vec<_>>()
    );
    assert_eq!(lines[201..], ["مرحبا", "me2>"]);
    assert!(taken.text.ends_with(">\n"));
}

#[test]
fn the_last_output_is_copied_whole_and_marked() {
    let desk = Desk::new();
    desk.run("echo before", "me2>");
    desk.run("seq 1 60; echo مرحبا", "me3>");
    let mut lines: Vec<String> = (1..=60).map(|number| number.to_string()).collect();
    lines.push("مرحبا".to_owned());
    assert_eq!(copied_output(&desk), by_hand(&lines.join("\n")));
    // The person sees what was taken: the output, and neither prompt.
    let screen = wait_for(&desk.session, |screen| {
        screen.selected.iter().any(Option::is_some)
    });
    let prompt = row_of(&screen, "me3>").expect("it is at the end");
    assert_eq!(screen.selected[prompt], None);
    assert!(screen.selected[prompt - 1].is_some());
}

#[test]
fn a_command_that_said_nothing_is_passed_over() {
    let desk = Desk::new();
    desk.run("echo one", "me2>");
    desk.run("true", "me3>");
    desk.session.send(Command::Input(b"half a command".into()));
    desk.shows("me3> half a command");
    assert_eq!(copied_output(&desk), by_hand("one"));
}

#[test]
fn the_output_of_a_running_command_is_copied_as_far_as_it_is() {
    let desk = Desk::new();
    desk.session
        .send(Command::Input(b"echo so far; sleep 20\n".into()));
    desk.shows("so far");
    assert_eq!(copied_output(&desk), by_hand("so far"));
}

#[test]
fn without_any_output_it_says_so() {
    let desk = Desk::new();
    assert_eq!(copied_output(&desk), by_hand(""));
}

#[test]
fn an_output_longer_than_what_is_kept_is_copied_as_far_as_it_is_there() {
    let desk = Desk::new();
    desk.run("seq 100000", "me2>");
    let text = copied_output(&desk).text;
    assert!(text.ends_with("\n99999\n100000"));
    assert!(text.lines().count() > 5000);
}

/// The left button goes down and up on a letter, in its first or second half.
fn click(desk: &Desk, row: usize, cell: usize, after: bool) {
    let press = MouseEvent {
        button: Some(MouseButton::Left),
        clicks: 1,
        at: At {
            row: u16::try_from(row).expect("on the screen"),
            cell: u16::try_from(cell).expect("on the screen"),
        },
        after,
        ..MouseEvent::default()
    };
    desk.session.send(Command::Mouse(press));
    desk.session.send(Command::Mouse(MouseEvent {
        kind: MouseKind::Release,
        ..press
    }));
}

fn write(desk: &Desk, text: &str) {
    desk.session.send(Command::Input(text.into()));
}

#[test]
fn a_click_puts_the_cursor_into_the_command() {
    let desk = Desk::new();
    write(&desk, "echo one three");
    let (_, row) = desk.shows("me1> echo one three");
    click(&desk, row, 14, false);
    write(&desk, "two ");
    desk.shows("me1> echo one two three");
    // The second half of a letter is the place behind it.
    click(&desk, row, 12, true);
    write(&desk, "s");
    desk.shows("me1> echo ones two three");
    // Beside the command is its nearer end.
    click(&desk, row, 70, false);
    write(&desk, "!");
    desk.shows("me1> echo ones two three!");
    click(&desk, row, 1, false);
    write(&desk, ": ");
    desk.shows("me1> : echo ones two three!");
}

#[test]
fn a_click_counts_letters_and_not_cells() {
    let desk = Desk::new();
    // Signs above letters have no cell of their own, and some letters have two.
    write(&desk, "echo مُحَمَّد 日本 x");
    let (_, row) = desk.shows("me1> echo مُحَمَّد 日本 x");
    click(&desk, row, 10, false);
    write(&desk, "يا ");
    desk.shows("me1> echo يا مُحَمَّد 日本 x");
    // The last letter, behind six cells of Arabic, two wide letters and blanks.
    click(&desk, row, 23, false);
    write(&desk, "y");
    desk.shows("me1> echo يا مُحَمَّد 日本 yx");
    click(&desk, row, 20, false);
    write(&desk, "z");
    desk.shows("me1> echo يا مُحَمَّد 日z本 yx");
}

#[test]
fn a_click_finds_its_way_over_several_rows() {
    let desk = Desk::new();
    // 75 letters fit beside the prompt.
    let long = format!("echo {}", "0123456789".repeat(16));
    write(&desk, &long);
    let (_, last) = desk.shows("0123456789");
    click(&desk, last - 2, 10, false);
    write(&desk, "A");
    let (screen, last) = desk.shows("90123456789");
    assert_eq!(
        line(&screen, last - 2),
        format!("me1> echo A{}", &long[5..74])
    );
    click(&desk, last, 1, false);
    write(&desk, "B");
    desk.shows("9B0123456789");
}

#[test]
fn a_click_finds_its_way_over_lines_of_one_command() {
    let desk = Desk::new();
    write(&desk, "echo 'one\ntwo'\n");
    desk.shows("me2>");
    // The arrow up brings back both lines.
    write(&desk, "\x1b[A");
    let (_, row) = desk.shows("me2> echo 'one");
    click(&desk, row, 11, false);
    write(&desk, "A");
    desk.shows("me2> echo 'Aone");
    click(&desk, row + 1, 0, false);
    write(&desk, "B");
    let (screen, _) = desk.shows("Btwo'");
    assert_eq!(line(&screen, row), "me2> echo 'Aone");
}

#[test]
fn a_line_that_was_sent_is_out_of_reach() {
    let desk = Desk::new();
    write(&desk, "echo 'one\nmore");
    let (screen, more) = desk.shows("> more");
    let row = more - 1;
    assert_eq!(line(&screen, row), "me1> echo 'one");
    click(&desk, row, 7, false);
    write(&desk, "A");
    desk.shows("> moreA");
    click(&desk, row + 1, 2, false);
    write(&desk, "B");
    desk.shows("> BmoreA");
}

#[test]
fn a_click_elsewhere_types_nothing() {
    let desk = Desk::new();
    let screen = desk.run("echo output", "me2>");
    let row = row_of(&screen, "output").expect("it was printed");
    write(&desk, "abc");
    desk.shows("me2> abc");
    click(&desk, row, 2, false);
    click(&desk, row + 5, 2, false);
    write(&desk, "d");
    desk.shows("me2> abcd");
    // A drag selects, and Shift leaves the cursor alone.
    let press = MouseEvent {
        button: Some(MouseButton::Left),
        clicks: 1,
        at: At {
            row: u16::try_from(row + 1).expect("small"),
            cell: 5,
        },
        ..MouseEvent::default()
    };
    let to = At {
        cell: 7,
        ..press.at
    };
    for (kind, at) in [
        (MouseKind::Press, press.at),
        (MouseKind::Move, to),
        (MouseKind::Release, to),
    ] {
        desk.session
            .send(Command::Mouse(MouseEvent { kind, at, ..press }));
    }
    for kind in [MouseKind::Press, MouseKind::Release] {
        desk.session.send(Command::Mouse(MouseEvent {
            kind,
            shift: true,
            ..press
        }));
    }
    write(&desk, "e");
    desk.shows("me2> abcde");
    // A program that reads text would get the arrows as text.
    write(&desk, "\x15cat\n");
    desk.until("it runs", |session| {
        session.shell().running.as_deref() == Some("cat")
    });
    write(&desk, "typed");
    let (_, row) = desk.shows("typed");
    click(&desk, row, 1, false);
    write(&desk, "!");
    desk.shows("typed!");
}

#[test]
fn a_shell_learns_of_another_account_at_once() {
    let desk = Desk::new();
    let said = |screen: Screen, text: &str| {
        let lines: Vec<_> = screen.lines.iter().map(|line| &line.text).collect();
        assert!(row_of(&screen, text).is_some(), "{text}: {lines:?}");
    };
    said(
        desk.run("echo \"<${CLAUDE_CONFIG_DIR-none}>\"", "me2>"),
        "<none>",
    );
    // Also in the middle of a line.
    desk.session
        .send(Command::Input("echo \"[$CLAUDE_CON".into()));
    desk.shows("me2> echo \"[$CLAUDE_CON");
    desk.account("/tmp/حساب آخر");
    said(desk.run("FIG_DIR]\"", "me3>"), "[/tmp/حساب آخر]");
    // The one without a name is used when nothing is set.
    let usual = desk.home.path().join(".claude");
    desk.account(&usual.to_string_lossy());
    said(
        desk.run("echo \"(${CLAUDE_CONFIG_DIR-none})\"", "me4>"),
        "(none)",
    );
    // Without a choice, the shell has its own again.
    desk.account("/tmp/one");
    desk.account("");
    said(
        desk.run("echo \"{${CLAUDE_CONFIG_DIR-none}}\"", "me5>"),
        "{none}",
    );
    // Programs get what they need and nothing of ours.
    said(desk.run("env | grep -c TERMINAL_ACCOUNT", "me6>"), "0");
}

#[test]
fn failed_commands_are_known_where_they_began() {
    let desk = Desk::new();
    let failed = |screen: &Screen| -> Vec<(u32, i32)> {
        let failed = screen.failed.iter();
        failed.map(|failed| (failed.row, failed.code)).collect()
    };
    assert_eq!(failed(&desk.run("(sleep 0.2; exit 3)", "me2>")), [(0, 3)]);
    let screen = desk.run("hi", "me3>");
    assert_eq!(failed(&screen), [(0, 3)]);
    let took = screen.failed[0].took;
    assert!(took >= Duration::from_millis(200) && took < LIMIT);
    // Stopped by the person.
    desk.session.send(Command::Input("sleep 9\n".into()));
    desk.until("it runs", |session| session.shell().running.is_some());
    desk.session.send(Command::Input("\x03".into()));
    assert_eq!(failed(&desk.shows("me4>").0), [(0, 3)]);
    // They move with their text, and go with it.
    let screen = desk.run("seq 100; false", "me5>");
    let row = u32::try_from(row_of(&screen, "me5>").expect("the prompt")).expect("few");
    assert_eq!(failed(&screen), [(0, 3), (screen.bar.above + row - 101, 1)]);
    desk.session
        .send(Command::Input("printf '\\033[3J\\033[2J\\033[H'\n".into()));
    let screen = wait_for(&desk.session, |screen| line(screen, 0) == "me6>");
    assert_eq!(failed(&screen), []);
}

#[test]
fn the_command_stays_above_its_output() {
    let desk = Desk::new();
    desk.run("seq 5", "me2>");
    let screen = desk.run("seq 100", "me3>");
    assert_eq!(screen.on_top, None, "only when wanted");
    desk.session.send(Command::KeepOnTop(true));
    let above = |line: &str, row: u32| {
        Some(OnTop {
            row,
            line: line.into(),
        })
    };
    let shows = |on_top: Option<OnTop>| {
        wait_for(&desk.session, |screen| screen.on_top == on_top);
    };
    shows(above("seq 100", 6));
    // Its own row is there, and then the output of the one before.
    desk.session.send(Command::ScrollTo(6));
    shows(None);
    desk.session.send(Command::ScrollTo(2));
    shows(above("seq 5", 0));
    // One that is kept to oneself is not shown.
    desk.session.send(Command::Input(" seq 100\n".into()));
    assert_eq!(desk.shows("me4>").0.on_top, None);
    desk.session.send(Command::KeepOnTop(false));
    desk.session.send(Command::ScrollTo(2));
    shows(None);
}

#[test]
fn only_a_failure_is_handed_over() {
    let desk = Desk::new();
    let printed = || {
        desk.session.send(Command::TakeFailure);
        let mut taken = None;
        desk.until("it comes", |session| {
            taken = session.take_failure();
            taken.is_some()
        });
        taken.expect("it came")
    };
    desk.run("echo before; (exit 3)", "me2>");
    assert_eq!(printed(), "before");
    desk.run("(exit 3)", "me3>");
    // That was printed by the one before it.
    assert_eq!(printed(), "");
    desk.run("echo fine", "me4>");
    assert_eq!(printed(), "");
    desk.run("seq 9000; echo last; (exit 3)", "me5>");
    let long = printed();
    assert!(long.ends_with("9000\nlast"));
    assert!(long.len() <= 8 * 1024);
}

#[test]
fn the_output_comes_by_commands() {
    let desk = Desk::new();
    desk.run("printf 'one\\n\\nمرحبا\\n\\n'", "me2>");
    desk.run("printf '%0100d\\n' 7; false", "me3>");
    desk.run("true", "me4>");
    desk.session.send(Command::TakeOutline);
    let mut taken = None;
    desk.until("it comes", |session| {
        taken = session.take_outline();
        taken.is_some()
    });
    let sections = taken.expect("it came");
    let lines: Vec<_> = sections
        .iter()
        .map(|section| section.line.as_str())
        .collect();
    assert_eq!(
        lines,
        [
            "printf 'one\\n\\nمرحبا\\n\\n'",
            "printf '%0100d\\n' 7; false",
            "true"
        ]
    );
    let printed = [(1, "one".into()), (2, String::new()), (3, "مرحبا".into())];
    assert_eq!(sections[0].lines, printed);
    assert_eq!(sections[0].row, 0);
    // One line, although it takes several rows.
    assert_eq!(sections[1].lines, [(6, format!("{:0100}", 7))]);
    let failed: Vec<_> = sections.iter().map(|section| section.failed).collect();
    assert_eq!(failed, [false, true, false]);
    assert_eq!(sections[2].lines, []);
}

#[test]
fn what_is_being_typed_is_told() {
    let desk = Desk::new();
    let typed = |what: &str| {
        let longest = Duration::from_secs(1);
        desk.until(what, |session| {
            let shown = session.look(longest).and_then(|shown| shown.typed);
            shown.is_some_and(|typed| typed.text + if typed.more { "+" } else { "" } == what)
        });
    };
    write(&desk, "ls");
    desk.shows("me1> ls");
    assert_eq!(desk.session.look(LIMIT).expect("a screen").typed, None);
    desk.session.send(Command::FollowTyping(true));
    typed("ls");
    write(&desk, " -la 'مرحبا بك'");
    typed("ls -la 'مرحبا بك'");
    // The cursor may stand anywhere in it.
    write(&desk, "\x1b[D\x1b[D");
    typed("ls -la 'مرحبا بك'");
    write(&desk, "\x05\x15");
    typed("");
    write(&desk, "true\r");
    desk.shows("me2>");
    write(&desk, "echo 'a\rb");
    typed("echo 'a\nb+");
}

#[test]
fn a_program_that_hides_what_is_typed_is_known() {
    let desk = Desk::new();
    assert!(!desk.session.hides_typing());
    write(&desk, "read -s word\r");
    desk.until("it hides", Session::hides_typing);
    write(&desk, "secret\r");
    desk.shows("me2>");
    desk.until("it shows again", |session| !session.hides_typing());
}

#[test]
fn it_is_known_whether_a_command_said_anything() {
    let desk = Desk::new();
    for (command, silent) in [
        ("cd .", true),
        ("echo a", false),
        ("mkdir b", true),
        ("cat x", false),
    ] {
        write(&desk, &format!("{command}\r"));
        let mut runs = Vec::new();
        desk.until(command, |session| {
            runs.extend(session.take_runs());
            !runs.is_empty()
        });
        assert_eq!((runs[0].line.as_str(), runs[0].silent), (command, silent));
    }
}

#[test]
fn one_key_copies_or_stops() {
    let desk = Desk::new();
    let key = || {
        // C, held down with Ctrl.
        let press = term::KeyPress {
            position: 46,
            ctrl: true,
            text: String::new(),
            ..term::KeyPress::default()
        };
        Command::CopyOrKey(press)
    };
    write(&desk, "echo word");
    let (_, row) = desk.shows("me1> echo word");
    let word = MouseEvent {
        button: Some(MouseButton::Left),
        clicks: 2,
        at: At {
            row: u16::try_from(row).expect("on the screen"),
            cell: 11,
        },
        ..MouseEvent::default()
    };
    desk.session.send(Command::Mouse(word));
    desk.session.send(Command::Mouse(MouseEvent {
        kind: MouseKind::Release,
        ..word
    }));
    let copied = |what: &str| {
        let mut last = None;
        desk.until(what, |session| {
            last = session.take_copied().or(last.take());
            last.is_some()
        });
        last.expect("it was just there").text
    };
    desk.session.send(key());
    assert_eq!(copied("it is copied"), "word");
    // Nothing is selected any more, so it stops what is being typed.
    desk.session.send(key());
    desk.shows("me2>");
}
