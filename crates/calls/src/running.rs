//! The calls that run now, found by looking at the programs of the person.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use assistants::{Assistant, folder_in};
use processes::Began;
use talks::{Name, held_in, is_read, usual_home};

/// How each program tells those it starts which conversation they belong to.
const SIGNS: [(Assistant, &str); 3] = [
    (Assistant::Claude, "CLAUDE_CODE_SESSION_ID"),
    (Assistant::Codex, "CODEX_THREAD_ID"),
    (Assistant::Antigravity, "ANTIGRAVITY_CONVERSATION_ID"),
];
/// Claude Code sets it for what a plugin runs by itself, and not for commands.
/// The chat knows nothing of that.
const BY_ITSELF: &str = "CLAUDE_PROJECT_DIR";
/// Codex can stay as a server, which then works for whoever asks it.
const SERVES: &str = "app-server";
/// Before the name of a conversation that a person goes on with.
const GOES_ON: [&str; 4] = ["resume", "--resume", "--conversation", "-r"];
/// What a program has taken up since the last look, it did so many seconds ago at
/// most.
const SINCE_LAST: i64 = 3;
/// Longer chains are nothing that happens.
const HIGHEST: usize = 64;

/// A call that runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The program that was called.
    pub process: u32,
    /// The conversation that called it.
    pub caller: Name,
    /// Its own.
    pub called: Name,
    /// The file of its own.
    pub file: PathBuf,
    /// Where it was started.
    pub folder: Option<PathBuf>,
    /// When, in seconds since 1970.
    pub started: i64,
    /// Since when it goes on with this conversation.
    pub since: i64,
    /// Others may ask it, too. Only what it was asked as it began is certainly for
    /// the one that started it.
    pub serves: bool,
}

/// A conversation that somebody else than a chat goes on with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Other {
    /// Which one.
    pub name: Name,
    /// When its program was started, in seconds since 1970.
    pub started: i64,
    /// Since when it goes on with this conversation.
    pub since: i64,
    /// A person sits at it.
    pub person: bool,
    /// What began in this program is certainly no call.
    pub certain: bool,
}

/// What goes on now.
#[derive(Debug, Default)]
pub struct Look {
    /// The calls.
    pub calls: Vec<Seen>,
    /// The others.
    pub others: Vec<Other>,
}

/// Looks for calls again and again.
#[derive(Debug)]
pub struct Lookout {
    home: PathBuf,
    known: HashMap<u32, Known>,
}

/// What was found out about a program. That doesn't change any more.
#[derive(Debug)]
struct Known {
    began: Began,
    assistant: Assistant,
    started: i64,
    by: By,
    /// What the person told it to go on with. It may leave that to a server.
    told: Option<Name>,
    /// The conversations it goes on with, and since when.
    held: HashMap<Name, i64>,
}

/// Who started a program.
#[derive(Clone, Debug)]
enum By {
    /// A chat. The program may also serve others.
    Chat { caller: Name, serves: bool },
    /// The person. That is only certain in a terminal that no AI opened.
    Person { certain: bool },
    /// A plugin or the like, without the chat. Others may ask one that stays.
    Itself { serves: bool },
    /// That can't be told.
    Unknown,
}

impl Lookout {
    /// `home` is the person's own folder.
    #[must_use]
    pub fn new(home: PathBuf) -> Self {
        Self {
            home,
            known: HashMap::new(),
        }
    }

    /// The calls that run now. `known` tells who called a conversation that is a
    /// call itself.
    pub fn look(&mut self, known: impl Fn(&Name) -> Option<Name>) -> Look {
        let mut before = std::mem::take(&mut self.known);
        let mut look = Look::default();
        for process in processes::all() {
            let Some(assistant) = Assistant::of_process(process).filter(|one| is_read(*one)) else {
                continue;
            };
            let Some(began) = processes::began(process) else {
                continue;
            };
            let same = |one: &Known| one.began == began && one.assistant == assistant;
            let (mut one, since) = match before.remove(&process).filter(same) {
                Some(one) => {
                    let since = now() - SINCE_LAST;
                    let since = since.max(one.started);
                    (one, since)
                }
                None => {
                    let by = self.by(process, assistant, &known);
                    // It is asked again the next time.
                    let (Some(by), Some(started)) = (by, processes::started(process)) else {
                        continue;
                    };
                    let told = match by {
                        By::Person { .. } => went_on_with(assistant, process, &self.home),
                        _ => None,
                    };
                    let one = Known {
                        began,
                        assistant,
                        started,
                        by,
                        told,
                        held: HashMap::new(),
                    };
                    (one, started)
                }
            };
            self.goes_on(process, &mut one, since, &mut look);
            self.known.insert(process, one);
        }
        look
    }

    /// Adds the conversations that a program goes on with. It has taken up the new
    /// ones at `since`.
    fn goes_on(&self, process: u32, one: &mut Known, since: i64, look: &mut Look) {
        let mut names = self.conversations(process, one.assistant);
        names.extend(one.told.iter().cloned());
        names.sort_unstable();
        names.dedup();
        one.held.retain(|name, _| names.contains(name));
        for called in names {
            let since = *one.held.entry(called.clone()).or_insert(since);
            let (person, certain) = match &one.by {
                By::Chat { caller, serves } => {
                    // One that is started through another program of its name
                    // stands there twice.
                    let is_there = look.calls.iter().any(|one| one.called == called);
                    if called != *caller
                        && !is_there
                        && let Some(file) = called.file()
                    {
                        look.calls.push(Seen {
                            process,
                            caller: caller.clone(),
                            called,
                            file,
                            folder: processes::folder(process),
                            started: one.started,
                            // One that was only started for this may not have
                            // opened it at once.
                            since: if *serves { since } else { one.started },
                            serves: *serves,
                        });
                    }
                    continue;
                }
                By::Person { certain } => (true, *certain),
                By::Itself { serves } => (false, !serves),
                By::Unknown => (false, false),
            };
            look.others.push(Other {
                name: called,
                started: one.started,
                since,
                person,
                certain,
            });
        }
    }

    /// Nothing while that can't be told yet.
    fn by(
        &self,
        process: u32,
        assistant: Assistant,
        known: &impl Fn(&Name) -> Option<Name>,
    ) -> Option<By> {
        let serves = processes::arguments(process)?
            .iter()
            .any(|word| word == SERVES);
        // A program that is just starting has its name before its variables.
        if processes::variable(process, BY_ITSELF)?.is_some() {
            return Some(By::Itself { serves });
        }
        let mut told = Vec::new();
        for (assistant, name) in SIGNS {
            if let Some(id) = processes::variable(process, name)? {
                told.push((assistant, id));
            }
        }
        let above = std::iter::successors(processes::parent(process), |one| {
            processes::parent(*one).filter(|above| *above > 1)
        });
        let mut above = above.take(HIGHEST).filter_map(|one| {
            let assistant = Assistant::of_process(one)?;
            Some((assistant, one))
        });
        if told.is_empty() {
            // One of its own name may only have been on the way. Another one may have
            // started it, without saying for whom.
            let by_another = above.any(|(above, _)| above != assistant);
            return Some(match processes::has_terminal(process) {
                false if by_another => By::Unknown,
                sits => By::Person {
                    certain: sits && !by_another,
                },
            });
        }
        if let Some((assistant, above, id)) = nearest(above, &told) {
            let home = home_of(assistant, above, &self.home)?;
            let caller = id.to_str().and_then(|id| Name::new(assistant, home, id));
            return Some(caller.map_or(By::Unknown, |caller| By::Chat { caller, serves }));
        }
        if processes::has_terminal(process) {
            // In a terminal that came from such a program.
            return Some(By::Person { certain: false });
        }
        // It was started apart, and what started it may be gone.
        let told = told.iter();
        let named = told.filter_map(|(assistant, id)| {
            let own = home_of(*assistant, process, &self.home);
            self.named(*assistant, own, id.to_str()?)
        });
        let named: Vec<_> = named.collect();
        innermost(&named, known).map(|caller| By::Chat {
            caller,
            serves: true,
        })
    }

    /// The conversation of this name, in the place where it really is. Only for a
    /// caller that can't be asked: what it started may have been told another place.
    fn named(&self, assistant: Assistant, own: Option<PathBuf>, id: &str) -> Option<Name> {
        let own = own.or_else(|| usual_home(assistant, &self.home))?;
        let name = Name::new(assistant, own, id)?;
        if assistant != Assistant::Claude || name.file().is_some() {
            return Some(name);
        }
        let others = claude::accounts(&self.home).into_iter();
        let others = others.filter_map(|account| Name::new(assistant, account, id));
        Some(
            { others }
                .find(|other| other.file().is_some())
                .unwrap_or(name),
        )
    }

    /// The conversations that a program holds now. Mostly that is one.
    fn conversations(&self, process: u32, assistant: Assistant) -> Vec<Name> {
        if assistant == Assistant::Claude {
            let Some(account) = home_of(assistant, process, &self.home) else {
                return Vec::new();
            };
            let running = claude::running(&account, process);
            let id = running.and_then(|running| running.conversation);
            let name = id.and_then(|id| {
                let account = as_known(assistant, account, &self.home);
                Name::new(assistant, account, &id)
            });
            return name.into_iter().collect();
        }
        let own = home_of(assistant, process, &self.home);
        // A file is known by the place where it really is. The program may have
        // been told a link.
        let real = own.as_ref().and_then(|own| own.canonicalize().ok());
        let held = processes::open_files(process).into_iter();
        let mut held: Vec<_> = held
            .filter_map(|file| {
                let (home, id) = held_in(assistant, &file)?;
                let home = own
                    .clone()
                    .filter(|_| real.as_ref() == Some(&home))
                    .unwrap_or(home);
                Name::new(assistant, home, &id)
            })
            .collect();
        if cfg!(windows) {
            // Windows doesn't tell what a program holds open.
            held.extend(self.by_commands(process, assistant));
        }
        held.sort_unstable();
        held.dedup();
        held
    }

    /// The conversation that a program names to a command it runs.
    fn by_commands(&self, process: u32, assistant: Assistant) -> Option<Name> {
        let (_, sign) = SIGNS.iter().find(|(one, _)| *one == assistant)?;
        let mut below = processes::below(process);
        for _ in 0..HIGHEST {
            let one = below.pop()?;
            // What it has from above is another one's.
            let own = processes::variable(one, sign).flatten();
            let given = processes::variable(process, sign).flatten();
            if let Some(id) = own.filter(|own| Some(own) != given.as_ref()) {
                let home = home_of(assistant, process, &self.home)?;
                return Name::new(assistant, home, id.to_str()?);
            }
            below.extend(processes::below(one));
        }
        None
    }
}

/// The conversation that a program was told to go on with as it was started. `home` is
/// the person's own folder.
#[must_use]
pub fn went_on_with(assistant: Assistant, process: u32, home: &Path) -> Option<Name> {
    let words = processes::arguments(process)?;
    let mut words = { words.iter() }
        .flat_map(|word| word.split('='))
        .skip_while(|word| !GOES_ON.contains(word));
    let id = words
        .find(|word| word.len() == 36 && word.bytes().filter(|byte| *byte == b'-').count() == 4)?;
    let own = as_known(assistant, home_of(assistant, process, home)?, home);
    Name::new(assistant, own, id).filter(|name| name.file().is_some())
}

/// Where a program keeps its things, as it was told. `home` is the person's own
/// folder. Nothing while that can't be told yet.
#[must_use]
pub fn home_of(assistant: Assistant, process: u32, home: &Path) -> Option<PathBuf> {
    let variable = match assistant {
        Assistant::Claude => "CLAUDE_CONFIG_DIR",
        Assistant::Codex => "CODEX_HOME",
        _ => return usual_home(assistant, home),
    };
    let told = folder_in(process, variable)?;
    if told.as_os_str().is_empty() {
        return usual_home(assistant, home);
    }
    // The window knows each chat of Claude Code under the name its program was
    // told.
    Some(match assistant {
        Assistant::Claude => told,
        _ => as_known(assistant, told, home),
    })
}

/// A folder under the name where the person has it. A program may have been told
/// where a link leads.
fn as_known(assistant: Assistant, told: PathBuf, home: &Path) -> PathBuf {
    let known = match assistant {
        Assistant::Claude => claude::accounts(home),
        _ => usual_home(assistant, home).into_iter().collect(),
    };
    if known.contains(&told) {
        return told;
    }
    let Ok(real) = told.canonicalize() else {
        return told;
    };
    let same = |one: &PathBuf| one.canonicalize().is_ok_and(|one| one == real);
    known.into_iter().find(same).unwrap_or(told)
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// The nearest program above that is one of those which are told. Others above it
/// may only have been on the way, such as a script of the same name.
fn nearest(
    above: impl Iterator<Item = (Assistant, u32)>,
    told: &[(Assistant, OsString)],
) -> Option<(Assistant, u32, &OsString)> {
    let mut above = above.filter_map(|(assistant, process)| {
        let (_, id) = told.iter().find(|(one, _)| *one == assistant)?;
        Some((assistant, process, id))
    });
    above.next()
}

/// The one that was called by all others, directly or through one another.
fn innermost(named: &[Name], known: impl Fn(&Name) -> Option<Name>) -> Option<Name> {
    let has_all = |one: &&Name| {
        let callers = std::iter::successors(known(one), &known);
        let callers: Vec<_> = callers.take(HIGHEST).collect();
        named
            .iter()
            .all(|other| other == *one || callers.contains(other))
    };
    named.iter().find(has_all).cloned()
}

// Those that start programs do it with scripts.
#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    use tempfile::TempDir;

    use super::*;

    const ONE: &str = "11111111-0000-4000-8000-123456789abc";
    const TWO: &str = "22222222-0000-4000-8000-123456789abc";
    const THREE: &str = "33333333-0000-4000-8000-123456789abc";
    const FOUR: &str = "44444444-0000-4000-8000-123456789abc";

    /// Stands in for each of the three, as far as we look at them.
    const AI: &str = include_str!("../tests/ai.sh");

    fn at(home: &Path, assistant: Assistant, id: &str) -> Name {
        let own = usual_home(assistant, home).expect("a folder");
        Name::new(assistant, own, id).expect("a name")
    }

    struct Room {
        home: TempDir,
        running: Vec<Child>,
        lookout: Lookout,
    }

    impl Drop for Room {
        fn drop(&mut self) {
            for mut child in self.running.drain(..) {
                // The last of them waits for this and ends, and so do all above it.
                drop(child.stdin.take());
                let _gone = child.wait().is_ok();
            }
        }
    }

    impl Room {
        fn new() -> Self {
            let home = tempfile::tempdir().expect("a folder");
            let bin = home.path().join("bin");
            std::fs::create_dir(&bin).expect("made");
            let waits = "#!/bin/bash\nread -r _\n:\n";
            for (name, does) in [
                ("claude", AI),
                ("codex", AI),
                ("agy", AI),
                ("app-server", waits),
            ] {
                let file = bin.join(name);
                std::fs::write(&file, does).expect("written");
                std::fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).expect("allowed");
            }
            let lookout = Lookout::new(home.path().to_owned());
            Self {
                home,
                running: Vec::new(),
                lookout,
            }
        }

        /// Starts a line such as `claude ID codex ID`.
        fn start(&mut self, line: &str) {
            let path = format!("{}/bin:/usr/bin:/bin", self.home.path().display());
            let child = Command::new("/bin/bash")
                .args(["-c", line])
                .env_clear()
                .env("HOME", self.home.path())
                .env("PATH", path)
                .current_dir(self.home.path())
                .stdin(Stdio::piped())
                .spawn()
                .expect("started");
            self.running.push(child);
        }

        fn at(&self, assistant: Assistant, id: &str) -> Name {
            at(self.home.path(), assistant, id)
        }

        /// What is seen once `number` conversations have begun and a moment later.
        fn sees(&mut self, number: usize) -> Vec<(Name, Name)> {
            let calls = self.looks(number).calls.into_iter();
            let mut calls: Vec<_> = calls.map(|one| (one.caller, one.called)).collect();
            calls.sort_unstable();
            calls
        }

        fn looks(&mut self, number: usize) -> Look {
            let begun = || std::fs::read_to_string(self.home.path().join("begun"));
            let begin = Instant::now();
            while begun().unwrap_or_default().lines().count() < number {
                assert!(begin.elapsed() < Duration::from_secs(5), "never began");
                std::thread::sleep(Duration::from_millis(5));
            }
            let home = self.home.path().to_owned();
            let first = self.lookout.look(|_| None).calls.into_iter();
            let calls: HashMap<Name, Name> = first.map(|one| (one.called, one.caller)).collect();
            // What is called by one that was called is known in the second look.
            let mut look = self.lookout.look(|name| calls.get(name).cloned());
            // Others may run on this computer.
            look.calls.retain(|one| one.called.home.starts_with(&home));
            look.others.retain(|one| one.name.home.starts_with(&home));
            look
        }
    }

    use Assistant::{Antigravity, Claude, Codex};

    #[test]
    fn a_program_that_a_chat_starts_is_its_call() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} codex {TWO}"));
        room.start(&format!("claude {ONE} bash -c 'echo; agy {THREE}; :'"));
        let one = room.at(Claude, ONE);
        assert_eq!(
            room.sees(4),
            [
                (one.clone(), room.at(Codex, TWO)),
                (one, room.at(Antigravity, THREE))
            ]
        );
    }

    #[test]
    fn a_call_that_goes_on_by_itself_keeps_its_chat() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} setsid --fork codex {TWO}"));
        assert_eq!(room.sees(2), [(room.at(Claude, ONE), room.at(Codex, TWO))]);
    }

    #[test]
    fn one_that_stays_may_work_for_others() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} setsid --fork codex {TWO}"));
        room.start(&format!("claude {ONE} codex {THREE}"));
        // This one still stands below its chat, but it says what it is.
        room.start(&format!("claude {ONE} codex {FOUR} app-server"));
        let begun = processes::started(std::process::id()).expect("a time");
        let look = room.looks(6);
        let serves = |id| {
            let name = room.at(Codex, id);
            let one = look.calls.iter().find(|one| one.called == name);
            one.map(|one| (one.serves, (begun..begun + 600).contains(&one.started)))
        };
        assert_eq!(serves(TWO), Some((true, true)));
        assert_eq!(serves(THREE), Some((false, true)));
        assert_eq!(serves(FOUR), Some((true, true)));
    }

    #[test]
    fn the_nearest_one_has_called() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} codex {TWO} agy {THREE}"));
        room.start(&format!("codex {FOUR} claude {ONE}2 agy {THREE}2"));
        let all = room.sees(6);
        let call = |a, a_id: &str, b, b_id: &str| (room.at(a, a_id), room.at(b, b_id));
        let mut wanted = [
            call(Claude, ONE, Codex, TWO),
            call(Codex, TWO, Antigravity, THREE),
            call(Codex, FOUR, Claude, &format!("{ONE}2")),
            call(
                Claude,
                &format!("{ONE}2"),
                Antigravity,
                &format!("{THREE}2"),
            ),
        ];
        wanted.sort_unstable();
        assert_eq!(all, wanted);
    }

    #[test]
    fn a_program_may_call_itself() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} claude {TWO}"));
        room.start(&format!("codex {THREE} codex {FOUR}"));
        assert_eq!(
            room.sees(4),
            [
                (room.at(Claude, ONE), room.at(Claude, TWO)),
                (room.at(Codex, THREE), room.at(Codex, FOUR)),
            ]
        );
    }

    #[test]
    fn chats_in_one_folder_are_told_apart() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} codex {THREE}"));
        room.start(&format!("claude {TWO} codex {FOUR}"));
        assert_eq!(
            room.sees(4),
            [
                (room.at(Claude, ONE), room.at(Codex, THREE)),
                (room.at(Claude, TWO), room.at(Codex, FOUR)),
            ]
        );
    }

    #[test]
    fn a_call_stays_with_its_chat_when_another_one_begins_there() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} codex {TWO}"));
        let wanted = [(room.at(Claude, ONE), room.at(Codex, TWO))];
        assert_eq!(room.sees(2), wanted);
        // `/clear` gives the same program another conversation.
        let sessions = room.home.path().join(".claude/sessions");
        for file in std::fs::read_dir(sessions).expect("a folder").flatten() {
            let text = std::fs::read_to_string(file.path()).expect("read");
            std::fs::write(file.path(), text.replace(ONE, FOUR)).expect("written");
        }
        room.lookout = Lookout::new(room.home.path().to_owned());
        assert_eq!(room.sees(2), wanted);
    }

    /// Runs a line in a terminal of its own, apart from what runs the tests.
    fn in_terminal(line: &str) -> String {
        format!("setsid --fork script -qec '{line}' /dev/null")
    }

    #[test]
    fn what_a_plugin_or_the_person_starts_is_no_call() {
        let mut room = Room::new();
        room.start(&in_terminal(&format!("codex {ONE}")));
        room.start(&in_terminal(&format!(
            "claude {TWO} env CLAUDE_PROJECT_DIR=/x claude {THREE}"
        )));
        let look = room.looks(3);
        assert_eq!(look.calls, []);
        let of = |assistant, id| {
            let name = room.at(assistant, id);
            let other = look.others.iter().find(|one| one.name == name);
            other.map(|one| (one.person, one.certain))
        };
        assert_eq!(of(Codex, ONE), Some((true, true)));
        assert_eq!(of(Claude, TWO), Some((true, true)));
        assert_eq!(of(Claude, THREE), Some((false, true)));
    }

    #[test]
    fn what_may_still_be_a_call_is_not_certain_to_be_none() {
        let mut room = Room::new();
        // Without a terminal, without its variables, and with the server of a
        // plugin.
        room.start(&format!("setsid --fork codex {ONE}"));
        let bare = "env -i HOME=$HOME PATH=$PATH";
        room.start(&format!("setsid --fork claude {FOUR} {bare} codex {TWO}"));
        let plugin = "env CLAUDE_PROJECT_DIR=/x";
        room.start(&format!("claude {FOUR}2 {plugin} codex {THREE} app-server"));
        let look = room.looks(5);
        assert_eq!(look.calls, []);
        let of = |id| {
            let name = room.at(Codex, id);
            let other = look.others.iter().find(|one| one.name == name);
            other.map(|one| (one.person, one.certain))
        };
        assert_eq!(of(ONE), Some((true, false)));
        assert_eq!(of(TWO), Some((false, false)));
        assert_eq!(of(THREE), Some((false, false)));
    }

    #[test]
    fn it_is_known_who_took_a_conversation_up_and_when() {
        let mut room = Room::new();
        // The person goes on with one that a server of the chat still has, and
        // leaves the work to another server.
        room.start(&format!("claude {ONE} codex {TWO} app-server"));
        room.looks(2);
        room.start(&format!("codex {THREE}"));
        room.looks(3);
        let name = room.at(Codex, TWO);
        let begun = now();
        let waits = "bash -c \"read -r _; :\"";
        room.start(&format!(
            "SAVES=nothing setsid --fork codex {FOUR} {waits} resume {TWO}"
        ));
        let look = room.looks(4);
        assert!(look.calls.iter().any(|one| one.called == name));
        let other = look.others.iter().find(|one| one.name == name);
        let other = other.expect("the person's");
        assert!(other.person && other.since >= begun - 1);
        // One that runs for long takes up another one: that is new, its start is
        // not.
        let account = room.home.path().join(".claude/sessions");
        let old = processes::started(std::process::id()).expect("a time") - 900;
        let process = *(room.lookout.known.iter())
            .find(|(_, one)| one.held.contains_key(&room.at(Claude, ONE)))
            .expect("it runs")
            .0;
        let chat = room.at(Claude, ONE);
        let known = room.lookout.known.get_mut(&process).expect("known");
        known.started = old;
        known.held.insert(chat, old);
        let file = account.join(format!("{process}.json"));
        let text = std::fs::read_to_string(&file).expect("read");
        std::fs::write(&file, text.replace(ONE, FOUR)).expect("written");
        let look = room.looks(4);
        let (one, other) = (room.at(Claude, ONE), room.at(Claude, FOUR));
        let since = |name: &Name| {
            let mut others = look.others.iter();
            let found = others.find(|one| one.name == *name);
            found.map(|one| (one.started, one.since >= begun - SINCE_LAST))
        };
        assert_eq!((since(&one), since(&other)), (None, Some((old, true))));
    }

    #[test]
    fn a_folder_that_is_a_link_is_one_place() {
        let mut room = Room::new();
        let own = room.home.path().join(".codex");
        let real = room.home.path().join("dotfiles/codex");
        std::fs::create_dir_all(&real).expect("made");
        std::os::unix::fs::symlink(&real, &own).expect("linked");
        room.start(&format!("claude {ONE} codex {TWO}"));
        // It may be told where the link leads, too.
        let told = real.display();
        room.start(&format!("claude {ONE} env CODEX_HOME={told} codex {THREE}"));
        let one = room.at(Claude, ONE);
        let wanted = [
            (one.clone(), room.at(Codex, TWO)),
            (one, room.at(Codex, THREE)),
        ];
        assert_eq!(room.sees(4), wanted);
    }

    #[test]
    fn a_chat_of_another_account_is_found_there() {
        let mut room = Room::new();
        let work = room.home.path().join(".claude-work");
        let line = format!(
            "CLAUDE_CONFIG_DIR={} claude {ONE} codex {TWO}",
            work.display()
        );
        room.start(&line);
        let caller = Name::new(Claude, work, ONE).expect("a name");
        assert_eq!(room.sees(2), [(caller, room.at(Codex, TWO))]);
    }

    #[test]
    fn only_a_caller_that_is_gone_is_looked_for_in_other_accounts() {
        let mut room = Room::new();
        let work = room.home.path().join(".claude-work");
        let set = format!("CLAUDE_CONFIG_DIR={}", work.display());
        let apart = "env -u CLAUDE_CONFIG_DIR setsid --fork";
        room.start(&format!("{set} claude {ONE} {apart} codex {TWO}"));
        room.start(&format!("{set} claude {THREE} codex {FOUR}"));
        let named = |id| Name::new(Claude, work.clone(), id).expect("a name");
        let wanted = [
            (named(ONE), room.at(Codex, TWO)),
            (named(THREE), room.at(Codex, FOUR)),
        ];
        assert_eq!(room.sees(4), wanted);
        // Another account has one of the same name, and its own is not saved yet.
        let other = room.home.path().join(".claude/projects/x");
        std::fs::create_dir_all(&other).expect("made");
        let file = format!("{THREE}.jsonl");
        std::fs::rename(work.join("projects/x").join(&file), other.join(&file)).expect("moved");
        room.lookout = Lookout::new(room.home.path().to_owned());
        assert_eq!(room.sees(4), wanted);
    }

    #[test]
    fn a_program_may_hold_several_or_none() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} env ALSO={THREE} codex {TWO}"));
        room.start(&format!("claude {ONE} env SAVES=nothing codex {FOUR}"));
        let one = room.at(Claude, ONE);
        assert_eq!(
            room.sees(4),
            [
                (one.clone(), room.at(Codex, TWO)),
                (one, room.at(Codex, THREE))
            ]
        );
    }

    #[test]
    fn a_command_names_the_conversation_it_belongs_to() {
        let mut room = Room::new();
        room.start(&format!("claude {ONE} codex {TWO} bash -c 'read -r _; :'"));
        room.sees(2);
        let codex = *(room.lookout.known.iter())
            .find(|(process, one)| {
                one.assistant == Codex
                    && processes::folder(**process).as_deref() == Some(room.home.path())
            })
            .expect("it runs")
            .0;
        assert_eq!(
            room.lookout.by_commands(codex, Codex),
            Some(room.at(Codex, TWO))
        );
        assert_eq!(room.lookout.by_commands(codex, Antigravity), None);
    }

    #[test]
    fn of_several_the_innermost_has_called() {
        let home = Path::new("/home/me");
        let (claude, codex) = (at(home, Claude, ONE), at(home, Codex, TWO));
        let known = |name: &Name| (*name == codex).then(|| claude.clone());
        let both = [claude.clone(), codex.clone()];
        assert_eq!(innermost(&both, known), Some(codex.clone()));
        assert_eq!(innermost(&both, |_| None), None);
        assert_eq!(innermost(&both[..1], |_| None), Some(claude.clone()));
        assert_eq!(innermost(&[], known), None);
    }
}
