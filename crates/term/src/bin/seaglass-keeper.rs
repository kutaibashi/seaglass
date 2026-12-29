//! Keeps one session of Seaglass while windows come and go. The window
//! starts it; nobody else needs to.

fn main() -> std::process::ExitCode {
    term::keep_session(std::env::args_os().skip(1))
}
