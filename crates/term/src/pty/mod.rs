//! The device a program believes is its terminal.

use std::path::PathBuf;

use assistants::Assistant;

#[cfg(unix)]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use linux as system;
#[cfg(windows)]
use windows as system;

pub(crate) use system::{Device, Front, Handed, hides_typing, process_in_front};

/// What the program does, told from the device's own threads.
pub(crate) trait Listener: Send + Sync + 'static {
    /// The program printed something. `false` stops the listening.
    fn printed(&self, bytes: &[u8]) -> bool;
    /// Everything the program printed has been told.
    fn silent(&self);
    /// The program ended, with the code a shell would show.
    fn ended(&self, code: i32);
    /// The keeper is gone, and nobody knows what became of the program.
    fn lost(&self) {}
}

/// Sixteen letters nobody can guess.
pub(crate) fn secret() -> std::io::Result<String> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(std::io::Error::other)?;
    Ok(format!("{:016x}", u64::from_ne_bytes(bytes)))
}

/// The name of the program that reads the keyboard now.
pub(crate) fn name_in_front(front: &Front) -> Option<String> {
    processes::name(process_in_front(front)?)
}

/// The folder that program is in.
pub(crate) fn folder_in_front(front: &Front) -> Option<PathBuf> {
    processes::folder(process_in_front(front)?)
}

/// An AI that another process started, a few steps down at most, with its process.
pub(crate) fn assistant_below(process: u32, steps: u8) -> Option<(Assistant, u32)> {
    let started = processes::below(process);
    let known = |process: &u32| Some((Assistant::of_process(*process)?, *process));
    started.iter().find_map(known).or_else(|| {
        let steps = steps.checked_sub(1)?;
        started
            .iter()
            .find_map(|process| assistant_below(*process, steps))
    })
}

pub(crate) fn run(name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .map(drop)
}
