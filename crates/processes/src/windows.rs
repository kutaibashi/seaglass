//! Windows is asked for all processes at once, so what it says is kept a moment.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// When a process began, in seconds since 1970.
pub type Began = u64;

/// How long what the system said is good for.
const FRESH: Duration = Duration::from_millis(400);

/// Draws the terminal of Windows, and is nothing a person has started.
const DRAWERS: [&str; 2] = ["conhost", "openconsole"];

#[derive(Clone)]
struct About {
    name: String,
    parent: u32,
    began: Began,
}

type Everyone = HashMap<u32, About>;

static KNOWN: Mutex<Option<(Instant, Everyone)>> = Mutex::new(None);

fn everyone<T>(look: impl FnOnce(&Everyone) -> T) -> T {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let is_fresh = |(at, _): &(Instant, Everyone)| at.elapsed() < FRESH;
    if !known.as_ref().is_some_and(is_fresh) {
        *known = Some((Instant::now(), ask()));
    }
    look(
        known
            .as_ref()
            .map_or(&Everyone::new(), |(_, everyone)| everyone),
    )
}

fn ask() -> Everyone {
    let Ok(mut system) = System::new() else {
        return Everyone::new();
    };
    let nothing_more = ProcessRefreshKind::nothing();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, nothing_more);
    let about = |(process, about): (&Pid, &sysinfo::Process)| {
        let name = short(&about.name().to_string_lossy());
        let parent = about.parent().map_or(0, Pid::as_u32);
        let began = about.start_time();
        (
            process.as_u32(),
            About {
                name,
                parent,
                began,
            },
        )
    };
    system.processes().iter().map(about).collect()
}

/// `Claude.EXE` is `claude`, as it would be typed.
fn short(name: &str) -> String {
    let name = name.to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_owned()
}

/// Asks for more about one process.
fn closer<T>(
    process: u32,
    what: ProcessRefreshKind,
    look: impl FnOnce(&sysinfo::Process) -> Option<T>,
) -> Option<T> {
    let mut system = System::new().ok()?;
    let process = Pid::from_u32(process);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[process]), true, what);
    look(system.process(process)?)
}

/// The short name of a process.
#[must_use]
pub fn name(process: u32) -> Option<String> {
    everyone(|everyone| everyone.get(&process).map(|about| about.name.clone()))
}

/// The words a process was started with. `None` while they can't be told.
#[must_use]
pub fn arguments(process: u32) -> Option<Vec<String>> {
    let what = ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always);
    closer(process, what, |about| {
        let words = about.cmd().iter();
        let words: Vec<_> = words
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        (!words.is_empty()).then_some(words)
    })
}

/// One variable of a process, and no other. `None` while they can't be told, and
/// `Some(None)` where it isn't set.
#[must_use]
pub fn variable(process: u32, name: &str) -> Option<Option<OsString>> {
    let what = ProcessRefreshKind::nothing().with_environ(UpdateKind::Always);
    closer(process, what, |about| {
        let variables = about.environ();
        let value = variables.iter().find_map(|variable| {
            let (own, value) = variable.to_str()?.split_once('=')?;
            // Windows doesn't tell big letters from small ones here.
            own.eq_ignore_ascii_case(name).then(|| value.into())
        });
        (!variables.is_empty()).then_some(value)
    })
}

/// The folder a process is in. A shell such as `PowerShell` may think of another.
#[must_use]
pub fn folder(process: u32) -> Option<PathBuf> {
    let what = ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always);
    let folder = closer(process, what, |about| about.cwd().map(PathBuf::from))?;
    // It may be told with a stroke at its end.
    Some(folder.components().collect())
}

/// The files that a process holds open. Windows doesn't tell.
#[must_use]
pub fn open_files(_process: u32) -> Vec<PathBuf> {
    Vec::new()
}

/// Whether a process belongs to a terminal. Windows doesn't tell, so each does.
#[must_use]
pub fn has_terminal(_process: u32) -> bool {
    true
}

/// Every process there is.
#[must_use]
pub fn all() -> Vec<u32> {
    everyone(|everyone| everyone.keys().copied().collect())
}

/// The process that started another.
#[must_use]
pub fn parent(process: u32) -> Option<u32> {
    everyone(|everyone| {
        let about = everyone.get(&process)?;
        // Its number may be another one's by now.
        let above = everyone.get(&about.parent)?;
        (about.parent != process && above.began <= about.began).then_some(about.parent)
    })
}

/// What a process has started itself and what still runs, the oldest first.
#[must_use]
pub fn below(process: u32) -> Vec<u32> {
    everyone(|everyone| {
        let Some(above) = everyone.get(&process) else {
            return Vec::new();
        };
        let is_below = |(other, about): &(&u32, &About)| {
            about.parent == process
                && **other != process
                && about.began >= above.began
                && !DRAWERS.contains(&&*about.name)
        };
        let mut below: Vec<_> = everyone.iter().filter(is_below).collect();
        below.sort_by_key(|(process, about)| (about.began, **process));
        below.into_iter().map(|(process, _)| *process).collect()
    })
}

/// When a process began.
#[must_use]
pub fn began(process: u32) -> Option<Began> {
    everyone(|everyone| Some(everyone.get(&process)?.began))
}

/// The same as a number that can be counted with.
#[must_use]
pub fn started(process: u32) -> Option<i64> {
    began(process)?.try_into().ok()
}

/// What the shell that leads a terminal has started and what still runs.
#[must_use]
pub fn in_terminal_of(leader: u32) -> Vec<u32> {
    below(leader)
}

/// Ends a process.
pub fn end(process: u32) {
    let nothing_more = ProcessRefreshKind::nothing();
    // It is gone already when this fails.
    let _gone = closer(process, nothing_more, |about| Some(about.kill())).is_none();
}
