//! Asks the real Claude Code about its limits and about the room of its
//! cheapest model. No model is asked, so it costs nothing. Every line should
//! say "ok". Run it through `tools/check-claude.sh`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use claude::{Asker, Room, find_program, limits};

fn main() -> ExitCode {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let Some(program) = find_program(&home, &path) else {
        println!("FAILED there is no Claude Code");
        return ExitCode::FAILURE;
    };
    let chosen = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
    let account = chosen.unwrap_or_else(|| home.join(".claude"));
    let asker = Asker {
        program,
        folder: std::env::temp_dir().join("seaglass-asking"),
        home,
        variables: std::env::vars_os()
            .filter(|(name, _)| !name.to_string_lossy().starts_with("CLAUDE"))
            .collect(),
    };
    let ask = |question: &[&str]| asker.ask(&account, question, || true).unwrap_or_default();
    let begin = Instant::now();
    let found = limits(&ask(&["/usage"]));
    let first = begin.elapsed().as_secs();
    let room = Room::read(&ask(&["/context", "--model", "haiku"]));
    let named = |word: &str| found.iter().any(|limit| limit.name.starts_with(word));
    let checks = [
        (
            "Claude Code tells its limits",
            named("session") && named("week"),
            first,
        ),
        (
            "it tells how much a model can hold",
            room.is_some_and(|room| room.tokens >= 100_000 && room.spare > 0),
            begin.elapsed().as_secs() - first,
        ),
    ];
    for (what, well, took) in checks {
        println!(
            "{} {what} ({took} s)",
            if well { "ok    " } else { "FAILED" }
        );
    }
    println!("       {} limits, {room:?}", found.len());
    if checks.iter().all(|(_, well, _)| *well) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
