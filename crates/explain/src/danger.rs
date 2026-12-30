//! Commands that can't be undone.
//!
//! Only what is known is stopped. That a command isn't named here says nothing
//! about it.

use std::ffi::OsStr;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::Language;
use crate::around::{Around, Way, path_of, straight};
use crate::line::{Join, Step, Tongue, Word, read};

/// What would be lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DangerKind {
    /// Files are deleted, and don't go into the bin.
    Deletes,
    /// The same, for the whole computer or everything of the person.
    DeletesAll,
    /// What `find` finds is deleted.
    DeletesFound,
    /// A file that is there is written over.
    Overwrites,
    /// A file that is there loses its end, or all that is in it.
    Cuts,
    /// `cp` or `mv` puts another file in the place of one that is there.
    Replaces,
    /// Every file is deleted whose name comes from the command before.
    DeletesListed,
    /// A disk is written over.
    Disk,
    /// Git throws away what was changed and not kept.
    DropsChanges,
    /// Git deletes files it doesn't know.
    DropsFiles,
    /// The work of others on the server is replaced.
    ReplacesOthers,
    /// Everybody may change the files.
    OpensToAll,
    /// Something from the internet is run without being looked at.
    RunsUnseen,
    /// All tasks that run at set times are deleted.
    DropsTasks,
}

/// A file or folder that a command names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// As written, without quotes.
    pub name: String,
    /// Where it is, with its patterns still in it. None if that can't be known.
    pub path: Option<PathBuf>,
    /// It stands for several, such as `*.txt`.
    pub pattern: bool,
}

/// One thing that can't be undone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Danger {
    /// What would be lost.
    pub kind: DangerKind,
    /// What it is about.
    pub files: Vec<Named>,
    /// What the files are can't be known before the shell runs it.
    pub unsure: bool,
}

/// All that can't be undone in a line, the gravest first. There is at least one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// Each kind once.
    pub dangers: Vec<Danger>,
    /// The same line, but the files go into the bin. Only when nothing dangerous
    /// is left in it then.
    pub safer: Option<String>,
}

impl Warning {
    /// Whether it could break the computer, or takes all that a person has.
    #[must_use]
    pub fn is_grave(&self) -> bool {
        self.dangers.iter().any(|danger| danger.kind.is_grave())
    }
}

impl DangerKind {
    fn is_grave(self) -> bool {
        matches!(self, Self::DeletesAll | Self::Disk)
    }
}

/// What was found in a line so far.
#[derive(Default)]
pub(crate) struct Found {
    dangers: Vec<Danger>,
    /// What to write in place of what, for the bin.
    bin: Vec<(Range<usize>, String)>,
    /// Something is deleted that the bin can't take.
    pub(crate) no_bin: bool,
    /// What earlier commands of the line have deleted already.
    pub(crate) gone: Vec<PathBuf>,
}

impl Found {
    pub(crate) fn add(&mut self, kind: DangerKind, files: Vec<Named>, unsure: bool) {
        if let Some(same) = self.dangers.iter_mut().find(|danger| danger.kind == kind) {
            same.files.extend(files);
            same.unsure |= unsure;
        } else {
            self.dangers.push(Danger {
                kind,
                files,
                unsure,
            });
        }
    }

    /// Whether a file has something in it that would be lost now.
    pub(crate) fn is_there(&self, path: &Path, around: &Around) -> bool {
        (around.length)(path).is_some_and(|length| length > 0)
            && !self.gone.iter().any(|gone| path.starts_with(gone))
    }

    pub(crate) fn warning(mut self, line: &str) -> Option<Warning> {
        self.dangers.sort_by_key(|danger| !danger.kind.is_grave());
        let only = (self.dangers.iter()).all(|danger| danger.kind == DangerKind::Deletes);
        let safer = (only && !self.no_bin).then(|| {
            let mut safer = line.to_owned();
            for (range, instead) in self.bin.into_iter().rev() {
                safer.replace_range(range, &instead);
            }
            safer
        });
        (!self.dangers.is_empty()).then_some(Warning {
            dangers: self.dangers,
            safer,
        })
    }
}

/// Everything in a line that can't be undone, for the shell it is written for.
#[must_use]
pub fn danger_in(line: &str, tongue: Tongue, around: &Around) -> Option<Warning> {
    match tongue {
        Tongue::Bash => danger(line, around),
        Tongue::PowerShell => crate::power::danger(line, around),
    }
}

/// Everything in a line for Bash that can't be undone.
#[must_use]
pub fn danger(line: &str, around: &Around) -> Option<Warning> {
    let mut found = Found::default();
    let folder = Some(around.folder.to_owned());
    look(line, folder, 0, around, &mut found);
    found.warning(line)
}

/// Where a command stands.
#[derive(Clone, Copy)]
pub(crate) struct Place<'a> {
    pub(crate) line: &'a str,
    /// In how many other lines this one stands.
    pub(crate) depth: usize,
    /// The folder, if it is known.
    pub(crate) here: Option<&'a Path>,
    pub(crate) around: &'a Around<'a>,
    /// The shell it is written for.
    pub(crate) tongue: Tongue,
}

impl Place<'_> {
    /// Where a word leads from here.
    pub(crate) fn path(&self, word: &Word) -> Option<PathBuf> {
        match self.tongue {
            Tongue::Bash => path_of(word, self.here, self.around.home),
            Tongue::PowerShell => crate::power::path_of(word, self.here, self.around.home),
        }
    }
}

/// Looks through a line that begins in a folder.
fn look(line: &str, folder: Option<PathBuf>, depth: usize, around: &Around, found: &mut Found) {
    let read = read(line);
    // The shell waits for the rest first.
    if read.open.is_some() {
        return;
    }
    let mut way = Way::new(folder, around);
    let mut gets = false;
    for (at, step) in read.steps.iter().enumerate() {
        let here = way.enter(step);
        let place = Place {
            line,
            depth,
            here: here.as_deref(),
            around,
            tongue: Tongue::Bash,
        };
        let led = without_leaders(&step.words);
        of_step(place, &led, found);
        let name = name(led.words);
        let runs = matches!(name, "sh" | "bash" | "zsh" | "python3" | "python")
            // Then it only reads what comes.
            && !has(led.words, "cm", &[]);
        let next = read.steps.get(at + 1).filter(|_| {
            // It stands in brackets, as in `<(curl …)`.
            matches!(step.files.last(), Some((Join::From, range, None))
                if line[range.end..].starts_with('('))
        });
        let given = next.is_some_and(|next| is_fetching(crate::danger::name(&next.words)));
        if (gets && runs) || (given && (runs || matches!(name, "source" | "."))) {
            found.add(DangerKind::RunsUnseen, Vec::new(), false);
        }
        let passes = (step.joined.as_ref()).is_some_and(|(join, _)| *join == Join::Pipe);
        gets = passes && (gets || is_fetching(name));
        writes_over(step, place, found);
        // With `sudo` and the like, only that command goes there.
        way.leave(step, if led.apart { &[] } else { led.words });
    }
}

fn is_fetching(name: &str) -> bool {
    matches!(name, "curl" | "wget")
}

/// A command without the words that only say how it is run.
#[derive(Default)]
struct Led<'a> {
    words: &'a [Word],
    /// It has the rights of the system.
    helped: bool,
    /// It is a program of its own, even if the shell could do it.
    apart: bool,
    /// Further words come from the command before.
    listed: bool,
}

/// The words without `sudo` and the like.
fn without_leaders(words: &[Word]) -> Led<'_> {
    let mut led = Led {
        words,
        ..Led::default()
    };
    while let Some(first) = led.words.first() {
        let leader = first.text.as_str();
        // The options that are followed by a word of their own.
        let takes: &[&str] = match leader {
            "sudo" | "doas" => &["-u", "-g", "-h", "-p", "-C", "-T", "--user", "--group"],
            "pkexec" => &["--user"],
            "env" => &["-u", "--unset", "-C", "--chdir"],
            "nice" => &["-n", "--adjustment"],
            "ionice" => &["-c", "-n", "--class", "--classdata"],
            "timeout" => &["-k", "-s", "--kill-after", "--signal"],
            "xargs" => &["-I", "-n", "-P", "-L", "-d", "-a", "-s", "-E"],
            "time" => &["-f", "-o"],
            "exec" => &["-a"],
            "nohup" | "setsid" | "command" | "builtin" | "{" | "if" | "then" | "elif" | "else"
            | "while" | "until" | "do" | "!" => &[],
            _ if !leader.starts_with('-') && leader.contains('=') => {
                led.words = &led.words[1..];
                continue;
            }
            _ => break,
        };
        led.helped |= matches!(leader, "sudo" | "pkexec" | "doas");
        led.listed |= leader == "xargs";
        led.apart |= matches!(
            leader,
            "sudo"
                | "pkexec"
                | "doas"
                | "env"
                | "nice"
                | "ionice"
                | "timeout"
                | "xargs"
                | "nohup"
                | "setsid"
        );
        led.words = &led.words[1..];
        while let Some(option) = led.words.first().filter(|word| word.text.starts_with('-')) {
            // It only tells what that command is.
            if leader == "command" && matches!(option.text.as_str(), "-v" | "-V") {
                led.words = &[];
                return led;
            }
            let skipped = 1 + usize::from(takes.contains(&option.text.as_str()));
            led.words = led.words.get(skipped..).unwrap_or_default();
        }
        if leader == "timeout" {
            led.words = led.words.get(1..).unwrap_or_default();
        }
    }
    led
}

fn name(words: &[Word]) -> &str {
    let first = words.first().map_or("", |word| word.text.as_str());
    first.rsplit('/').next().unwrap_or_default()
}

/// Whether an option is among the words, alone or together with others.
fn has(words: &[Word], letters: &str, long: &[&str]) -> bool {
    words.iter().any(|word| {
        let text = word.text.as_str();
        long.contains(&text)
            || (!text.starts_with("--")
                && text
                    .strip_prefix('-')
                    .is_some_and(|given| given.contains(|c| letters.contains(c))))
    })
}

fn of_step(place: Place, led: &Led, found: &mut Found) {
    let words = led.words;
    let Some((first, rest)) = words.split_first() else {
        return;
    };
    let name = name(words);
    let is = |word: &Word, names: &[&str]| names.contains(&word.text.as_str());
    let kind = match name {
        "rm" | "shred" if led.listed => return deletes_listed(rest, place, found),
        "rm" | "shred" => {
            let no_bin = led.helped || name == "shred";
            return deletes(first, rest, no_bin, place, found);
        }
        "truncate" => return cuts(rest, place, found),
        "cp" | "mv" => return replaces(name == "mv", rest, place, found),
        "sh" | "bash" | "zsh" | "dash" | "eval" => return inner(name, rest, place, found),
        "find" => return finds(rest, place, found),
        "dd" if rest
            .iter()
            .any(|word| word.text.starts_with("of=/dev/") && word.text != "of=/dev/null") =>
        {
            DangerKind::Disk
        }
        "wipefs" | "fdisk" | "parted" if !has(rest, "l", &["--list"]) => DangerKind::Disk,
        _ if name == "mkfs" || name.starts_with("mkfs.") => DangerKind::Disk,
        "git" => match of_git(rest) {
            Some(kind) => kind,
            None => return,
        },
        "chmod" if rest.iter().any(|word| is(word, &["777", "0777", "a+rwx"])) => {
            DangerKind::OpensToAll
        }
        "crontab" if has(rest, "r", &[]) => DangerKind::DropsTasks,
        _ => return,
    };
    found.add(kind, Vec::new(), false);
}

pub(crate) fn of_git(mut words: &[Word]) -> Option<DangerKind> {
    // These stand before the name of what it does.
    while let Some(option) = words.first().filter(|word| word.text.starts_with('-')) {
        let takes = matches!(
            option.text.as_str(),
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace"
        );
        words = words.get(1 + usize::from(takes)..)?;
    }
    let (sub, rest) = words.split_first()?;
    let any = |fits: fn(&str) -> bool| rest.iter().any(|word| fits(&word.text));
    match sub.text.as_str() {
        "reset" if has(rest, "", &["--hard"]) => Some(DangerKind::DropsChanges),
        "clean" if has(rest, "f", &["--force"]) && !has(rest, "n", &["--dry-run"]) => {
            Some(DangerKind::DropsFiles)
        }
        "checkout" if has(rest, "f", &["--force"]) || any(|word| word == "." || word == "--") => {
            Some(DangerKind::DropsChanges)
        }
        "switch" if has(rest, "f", &["--force", "--discard-changes"]) => {
            Some(DangerKind::DropsChanges)
        }
        "restore" if !has(rest, "S", &["--staged"]) => Some(DangerKind::DropsChanges),
        "stash" if any(|word| word == "drop" || word == "clear") => Some(DangerKind::DropsChanges),
        "branch" if has(rest, "D", &[]) => Some(DangerKind::DropsChanges),
        "push" if has(rest, "f", &["--force"]) || any(|word| word.starts_with('+')) => {
            Some(DangerKind::ReplacesOthers)
        }
        _ => None,
    }
}

/// The line that is given to a shell of its own, as in `bash -c '…'`.
fn inner(name: &str, rest: &[Word], place: Place, found: &mut Found) {
    /// Nobody writes more of them into each other.
    const DEEPEST: usize = 5;
    let line = if name == "eval" {
        let words: Vec<_> = rest.iter().map(|word| word.text.as_str()).collect();
        words.join(" ")
    } else {
        let given = |word: &Word| {
            let text = word.text.as_str();
            text.starts_with('-') && !text.starts_with("--") && text.contains('c')
        };
        let Some(at) = rest.iter().position(given) else {
            return;
        };
        match rest[at + 1..]
            .iter()
            .find(|word| !word.text.starts_with('-'))
        {
            Some(word) => word.text.clone(),
            None => return,
        }
    };
    if ["$(", "`"].iter().any(|sign| {
        (line.split(sign).skip(1)).any(|part| {
            let first = part.split_whitespace().next();
            first.is_some_and(is_fetching)
        })
    }) {
        found.add(DangerKind::RunsUnseen, Vec::new(), false);
    }
    if place.depth >= DEEPEST {
        return;
    }
    let before = found.bin.len();
    let folder = place.here.map(Path::to_owned);
    look(&line, folder, place.depth + 1, place.around, found);
    // Its places are those in the line within.
    found.no_bin |= found.bin.len() > before;
    found.bin.truncate(before);
}

/// What `find` does with all that it finds.
fn finds(rest: &[Word], place: Place, found: &mut Found) {
    let mut deletes = rest.iter().any(|word| word.text == "-delete");
    for (at, word) in rest.iter().enumerate() {
        if !matches!(word.text.as_str(), "-exec" | "-execdir") {
            continue;
        }
        let words = &rest[at + 1..];
        let end = (words.iter()).position(|word| matches!(word.text.as_str(), ";" | "+"));
        let led = without_leaders(&words[..end.unwrap_or(words.len())]);
        if matches!(name(led.words), "rm" | "shred") {
            deletes = true;
        } else if matches!(name(led.words), "sh" | "bash" | "zsh" | "dash") {
            let mut within = Found::default();
            of_step(place, &led, &mut within);
            for danger in within.dangers {
                if danger.kind == DangerKind::Deletes {
                    deletes = true;
                } else {
                    found.add(danger.kind, danger.files, danger.unsure);
                }
            }
        }
    }
    if deletes {
        found.add(DangerKind::DeletesFound, Vec::new(), false);
    }
}

/// The words that are no options.
fn files(words: &[Word]) -> impl Iterator<Item = &Word> {
    let mut all = false;
    words.iter().filter(move |word| {
        let option = !all && word.text.starts_with('-') && word.text.len() > 1;
        all |= word.text == "--";
        !option
    })
}

fn named(word: &Word, place: Place) -> Named {
    Named {
        name: word.text.clone(),
        path: place.path(word),
        pattern: word.pattern,
    }
}

/// `rm` with names that come from the command before.
fn deletes_listed(rest: &[Word], place: Place, found: &mut Found) {
    let deep = has(rest, "rR", &["--recursive"]);
    let all: Vec<_> = files(rest)
        .filter_map(|word| {
            let name = everything(word, deep, place)?;
            Some(Named {
                name,
                ..named(word, place)
            })
        })
        .collect();
    if !all.is_empty() {
        found.add(DangerKind::DeletesAll, all, false);
    }
    found.add(DangerKind::DeletesListed, Vec::new(), false);
}

fn deletes(first: &Word, rest: &[Word], no_bin: bool, place: Place, found: &mut Found) {
    // It asks before each one itself.
    if has(rest, "iI", &["--interactive"]) && !has(rest, "f", &["--force"]) {
        return;
    }
    let words: Vec<_> = files(rest).collect();
    let Some(end) = (rest.iter().map(|word| word.range.end).max()).filter(|_| !words.is_empty())
    else {
        return;
    };
    let deep = has(rest, "rR", &["--recursive"]);
    let (mut all, mut some) = (Vec::new(), Vec::new());
    let mut unsure = false;
    for word in &words {
        if let Some(name) = everything(word, deep, place) {
            all.push(Named {
                name,
                ..named(word, place)
            });
            continue;
        }
        let file = named(word, place);
        // What stands in these brackets is known, only not to us.
        unsure |= file.path.is_none() && !(file.name.contains('{') && !word.computed);
        if !file.pattern {
            found.gone.extend(file.path.clone());
        }
        some.push(file);
    }
    if !all.is_empty() {
        found.add(DangerKind::DeletesAll, all, false);
    }
    if !some.is_empty() {
        found.add(DangerKind::Deletes, some, unsure);
    }
    found.no_bin |= no_bin;
    // The names stay as they are written, for the shell to read.
    let words: Vec<_> = (words.iter())
        .map(|word| &place.line[word.range.clone()])
        .collect();
    let instead = format!("gio trash -- {}", words.join(" "));
    found.bin.push((first.range.start..end, instead));
}

/// What to call it when a word stands for the computer, or all that a person has.
fn everything(word: &Word, deep: bool, place: Place) -> Option<String> {
    let home = straight(place.around.home);
    let mut path = path_of(word, place.here, &home)?;
    let mut name = word.text.as_str();
    if word.pattern {
        // All that is in a folder is as much as the folder.
        while path
            .file_name()
            .is_some_and(|last| last == "*" || last == ".*")
        {
            path.pop();
            name = name.trim_end_matches('/');
            name = name.rsplit_once('/').map_or("", |(above, _)| above);
            if name.is_empty() && word.text.starts_with('/') {
                name = "/";
            } else if name == "." {
                name = "";
            }
        }
    }
    // Without the option for folders, only the files in it go.
    if name.is_empty() && !deep {
        return None;
    }
    let path = straight(&path);
    let system = [
        "/", "/home", "/root", "/etc", "/usr", "/var", "/boot", "/bin", "/sbin", "/lib", "/lib64",
        "/opt",
    ];
    let is_everything = system.iter().any(|place| path == Path::new(place))
        || path.parent() == Some(Path::new("/home"))
        // Home itself, and whatever it lies in.
        || home.starts_with(&path);
    is_everything.then(|| match name.trim_end_matches('/') {
        "" if name.is_empty() && path == home => "~".to_owned(),
        "" => path.to_string_lossy().into_owned(),
        name => name.to_owned(),
    })
}

fn writes_over(step: &Step, place: Place, found: &mut Found) {
    let files: Vec<_> = (step.files.iter())
        .filter(|(join, _, _)| *join == Join::Into)
        .filter_map(|(_, _, file)| file.as_ref())
        .map(|word| named(word, place))
        .filter(|file| (file.path.as_ref()).is_some_and(|path| found.is_there(path, place.around)))
        .collect();
    if !files.is_empty() {
        found.add(DangerKind::Overwrites, files, false);
    }
}

/// `truncate`, which can make a file shorter or longer.
fn cuts(rest: &[Word], place: Place, found: &mut Found) {
    let mut size = None;
    let mut others = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        match text {
            "-s" | "--size" => size = words.next().map(|word| word.text.as_str()),
            // As long as another file.
            "-r" | "--reference" => {
                words.next();
            }
            "--" => {
                others.extend(words.by_ref());
            }
            _ if text.starts_with("--size=") => size = text.strip_prefix("--size="),
            _ if text.starts_with("-s") => size = text.strip_prefix("-s"),
            _ if text.starts_with('-') => {}
            _ => others.push(word),
        }
    }
    // Up to a length, or by one.
    if size.is_some_and(|size| size.starts_with(['+', '>', '%'])) {
        return;
    }
    let size = size.and_then(bytes);
    let files: Vec<_> = (others.into_iter())
        .map(|word| named(word, place))
        .filter(|file| match &file.path {
            Some(path) if !file.pattern => {
                (place.around.length)(path).is_some_and(|length| length > size.unwrap_or(0))
            }
            _ => true,
        })
        .collect();
    if !files.is_empty() {
        found.add(DangerKind::Cuts, files, false);
    }
}

/// `cp` and `mv`, which put files in the place of others.
fn replaces(moves: bool, rest: &[Word], place: Place, found: &mut Found) {
    if let Some(copied) = copied(moves, rest) {
        replaces_with(copied, moves, place, found);
    }
}

/// The same, once it is known what goes where.
pub(crate) fn replaces_with(copied: Copied, moves: bool, place: Place, found: &mut Found) {
    let around = place.around;
    let folder = &copied.target;
    let Some(target) = place.path(folder).filter(|_| !folder.pattern) else {
        return;
    };
    let into = !copied.one && (around.is_folder)(&target);
    // Where something of this name goes, and what to call that.
    let goes = |last: Option<&OsStr>| match last.filter(|_| into) {
        Some(last) => {
            let name = below(&folder.text, &last.to_string_lossy());
            (target.join(last), name)
        }
        None => (target.clone(), folder.text.clone()),
    };
    let mut left = 20_000;
    let mut lost = Vec::new();
    let mut gone = Vec::new();
    let mut tell = |path: PathBuf, name: String| {
        if found.is_there(&path, around) {
            lost.push(Named {
                name,
                path: Some(path),
                pattern: false,
            });
        }
    };
    for word in copied.sources {
        let Some(source) = place.path(word) else {
            // Only what it is called is known.
            let known = !word.computed && !word.pattern && !word.text.contains('{');
            let last = Path::new(&word.text).file_name().filter(|_| known);
            if !into || last.is_some() {
                let (path, name) = goes(last);
                tell(path, name);
            }
            continue;
        };
        let sources = if word.pattern {
            (around.stands_for)(&source)
        } else {
            vec![source]
        };
        for source in sources {
            // `a/.` is all that is in it, and goes there without its name.
            let whole = source.to_string_lossy().ends_with("/.");
            let (path, name) = goes(source.file_name().filter(|_| !whole));
            let pair = (source.clone(), path, name);
            collide(pair, moves, copied.deep, around, &mut left, &mut tell);
            if moves {
                gone.push(source);
            }
        }
    }
    found.gone.extend(gone);
    if !lost.is_empty() {
        found.add(DangerKind::Replaces, lost, false);
    }
}

/// What a `cp` or `mv` is to do.
pub(crate) struct Copied<'a> {
    pub(crate) sources: Vec<&'a Word>,
    pub(crate) target: Word,
    /// The target is the new name itself, and no folder to put it into.
    pub(crate) one: bool,
    /// Folders go along.
    pub(crate) deep: bool,
}

/// Reads the words of a `cp` or `mv`. None if it leaves alone what is there, keeps
/// it, or asks.
fn copied(moves: bool, rest: &[Word]) -> Option<Copied<'_>> {
    // Of these, the last one counts.
    let mut forced = true;
    let (mut one, mut deep) = (false, moves);
    let mut folder = None;
    let mut others = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.text.as_str() {
            "--" => others.extend(words.by_ref()),
            "--force" => forced |= moves,
            "--interactive" | "--no-clobber" => forced = false,
            "--no-target-directory" => one = true,
            "--recursive" | "--archive" => deep = true,
            "--target-directory" => folder = Some(words.next()?.clone()),
            long if long.starts_with("--") => {
                if let Some(name) = long.strip_prefix("--target-directory=") {
                    folder = Some(Word {
                        text: name.to_owned(),
                        ..word.clone()
                    });
                } else if ["--backup", "--update", "--parents", "--exchange", "--help"]
                    .iter()
                    .any(|name| long.starts_with(name))
                {
                    return None;
                }
            }
            short if short.starts_with('-') && short.len() > 1 => {
                for letter in short.chars().skip(1) {
                    match letter {
                        'f' => forced |= moves,
                        'i' | 'n' => forced = false,
                        'T' => one = true,
                        'r' | 'R' | 'a' => deep = true,
                        't' => folder = Some(words.next()?.clone()),
                        // It keeps the old one, replaces only older ones, or makes links.
                        'b' | 'u' | 's' | 'l' | 'S' => return None,
                        _ => {}
                    }
                }
            }
            _ => others.push(word),
        }
    }
    let target = match folder {
        Some(folder) => folder,
        None => others.pop()?.clone(),
    };
    (forced && !others.is_empty()).then_some(Copied {
        sources: others,
        target,
        one,
        deep,
    })
}

/// A name in a folder, both as somebody would write them.
fn below(folder: &str, name: &str) -> String {
    let sign = if folder.contains('\\') { '\\' } else { '/' };
    match folder.trim_end_matches(['/', '\\']) {
        "" if folder.is_empty() => name.to_owned(),
        "." => name.to_owned(),
        folder => format!("{folder}{sign}{name}"),
    }
}

/// A file or folder, where it is to go, and what to call that.
type Pair = (PathBuf, PathBuf, String);

/// Tells each file that is put somewhere, as far as there are any left to look at.
fn collide(
    pair: Pair,
    moves: bool,
    deep: bool,
    around: &Around,
    left: &mut usize,
    tell: &mut dyn FnMut(PathBuf, String),
) {
    let mut waiting = vec![pair];
    while let Some((source, target, name)) = waiting.pop() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        if !(around.is_folder)(&source) {
            if straight(&source) != straight(&target) {
                tell(target, name);
            }
            // A folder is never moved into the place of one with something in it.
        } else if deep && !moves && (around.is_folder)(&target) {
            for pattern in ["*", ".*"] {
                for inside in (around.stands_for)(&source.join(pattern)) {
                    if let Some(last) = inside.file_name().map(OsStr::to_owned) {
                        let name = below(&name, &last.to_string_lossy());
                        waiting.push((inside, target.join(last), name));
                    }
                }
            }
        }
    }
}

/// A size such as `10`, `4K` or `2MB`. None if it isn't a plain one.
fn bytes(size: &str) -> Option<u64> {
    let digits = size.find(|letter: char| !letter.is_ascii_digit());
    let (number, unit) = size.split_at(digits.unwrap_or(size.len()));
    let number: u64 = number.parse().ok()?;
    let Some(letter) = unit.chars().next() else {
        return Some(number);
    };
    let base: u64 = match &unit[letter.len_utf8()..] {
        "" | "iB" => 1024,
        "B" => 1000,
        _ => return None,
    };
    let power = "KMGTPE".find(letter.to_ascii_uppercase())?;
    number.checked_mul(base.checked_pow(u32::try_from(power).ok()? + 1)?)
}

/// How much would be deleted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Amount {
    /// Files, in all folders inside too.
    pub files: usize,
    /// Folders.
    pub folders: usize,
    /// There are more, and nobody waited to count them.
    pub more: bool,
}

/// What would happen, and what is worth knowing about it. The amount is that of all
/// that is deleted.
#[must_use]
pub fn say(warning: &Warning, amount: Option<Amount>, language: Language) -> (String, String) {
    let sentences: Vec<_> = (warning.dangers.iter().enumerate())
        .map(|(at, danger)| {
            let sentence = sentence(danger, amount, language);
            if at == 0 {
                return sentence;
            }
            match language {
                Language::Arabic => format!("و{}", sentence.replacen(" هذا الأمر ", " أيضًا ", 1)),
                Language::English => sentence.replacen("This ", "It also ", 1),
            }
        })
        .collect();
    let about = match warning.dangers.as_slice() {
        [first] => about(first, language),
        [first, ..] if first.kind.is_grave() => about(first, language),
        _ => language.of(
            "راجع كل جزء قبل أن تتابع، فقد لا يمكن الرجوع عنه.",
            "Look at each part before you go on. It may not be possible to undo it.",
        ),
    };
    (sentences.join(" "), about.to_owned())
}

/// One sentence about one danger. In English it begins with "This", and in Arabic
/// the second and third word are "هذا الأمر".
fn sentence(danger: &Danger, amount: Option<Amount>, language: Language) -> String {
    let files = danger.files.as_slice();
    let named = names(files, language);
    match danger.kind {
        DangerKind::Deletes => match (files, amount) {
            (_, Some(amount)) if amount.files + amount.folders > 1 || amount.more => {
                deletes_so_many(amount, language)
            }
            ([one], None) => deletes_named(one, language),
            ([one], _) if !one.pattern => deletes_named(one, language),
            (_, Some(amount)) => deletes_so_many(amount, language),
            _ => language
                .of(
                    "يحذف هذا الأمر ملفات نهائيًا.",
                    "This deletes files for good.",
                )
                .to_owned(),
        },
        DangerKind::DeletesAll => language
            .of(
                "يحذف هذا الأمر كل ما في {}، وقد يتوقف الجهاز عن العمل.",
                "This deletes everything in {}, and the computer may stop working.",
            )
            .replace("{}", &named),
        DangerKind::DeletesFound => language
            .of(
                "يحذف هذا الأمر كل ما يجده، نهائيًا.",
                "This deletes everything it finds, for good.",
            )
            .to_owned(),
        DangerKind::Overwrites => match files.len() {
            1 => language.of(
                "يكتب هذا الأمر فوق الملف {}.",
                "This writes over the file {}.",
            ),
            2 => language.of(
                "يكتب هذا الأمر فوق الملفين {}.",
                "This writes over the files {}.",
            ),
            _ => language.of(
                "يكتب هذا الأمر فوق الملفات {}.",
                "This writes over the files {}.",
            ),
        }
        .replace("{}", &named),
        DangerKind::Cuts => match files.len() {
            1 => language.of(
                "يفرّغ هذا الأمر الملف {} أو يقصّره.",
                "This empties or shortens the file {}.",
            ),
            2 => language.of(
                "يفرّغ هذا الأمر الملفين {} أو يقصّرهما.",
                "This empties or shortens the files {}.",
            ),
            _ => language.of(
                "يفرّغ هذا الأمر الملفات {} أو يقصّرها.",
                "This empties or shortens the files {}.",
            ),
        }
        .replace("{}", &named),
        DangerKind::Replaces => match files.len() {
            1 => language.of("يستبدل هذا الأمر الملف {}.", "This replaces the file {}."),
            2 => language.of("يستبدل هذا الأمر الملفين {}.", "This replaces the files {}."),
            _ => language.of("يستبدل هذا الأمر الملفات {}.", "This replaces the files {}."),
        }
        .replace("{}", &named),
        DangerKind::DeletesListed => language
            .of(
                "يحذف هذا الأمر كل ملف في القائمة التي تصله، نهائيًا.",
                "This deletes every file on the list it is given, for good.",
            )
            .to_owned(),
        DangerKind::Disk => language
            .of(
                "يكتب هذا الأمر فوق قرص كامل.",
                "This writes over a whole disk.",
            )
            .to_owned(),
        DangerKind::DropsChanges => language
            .of(
                "يرمي هذا الأمر تغييرات لم تُحفظ في Git.",
                "This throws away changes that Git has not kept.",
            )
            .to_owned(),
        DangerKind::DropsFiles => language
            .of(
                "يحذف هذا الأمر كل الملفات التي لا يعرفها Git.",
                "This deletes every file that Git doesn't know.",
            )
            .to_owned(),
        DangerKind::ReplacesOthers => language
            .of(
                "يستبدل هذا الأمر ما على الخادم بما عندك.",
                "This replaces what is on the server with yours.",
            )
            .to_owned(),
        DangerKind::OpensToAll => language
            .of(
                "يسمح هذا الأمر لكل مستخدمي الجهاز بتغيير هذه الملفات.",
                "This lets everybody on this computer change these files.",
            )
            .to_owned(),
        DangerKind::RunsUnseen => language
            .of(
                "ينزّل هذا الأمر برنامجًا من الإنترنت ويشغّله فورًا.",
                "This gets a program from the internet and runs it at once.",
            )
            .to_owned(),
        DangerKind::DropsTasks => language
            .of(
                "يحذف هذا الأمر كل المهام المؤقتة.",
                "This deletes all tasks that run at set times.",
            )
            .to_owned(),
    }
}

/// The names in a row, each apart from the words around it.
fn names(files: &[Named], language: Language) -> String {
    /// Nobody reads more.
    const MOST: usize = 3;
    let mut names: Vec<_> = (files.iter().take(MOST))
        .map(|file| format!("\u{2068}{}\u{2069}", file.name))
        .collect();
    if files.len() > MOST {
        let more = files.len() - MOST;
        names.push(
            language
                .of("{} غيرها", "{} more")
                .replace("{}", &more.to_string()),
        );
    }
    let Some(last) = names.pop() else {
        return String::new();
    };
    if names.is_empty() {
        return last;
    }
    match language {
        Language::Arabic => format!("{} و{last}", names.join(" و")),
        Language::English => format!("{} and {last}", names.join(", ")),
    }
}

fn deletes_named(file: &Named, language: Language) -> String {
    language
        .of("يحذف هذا الأمر {} نهائيًا.", "This deletes {} for good.")
        .replace("{}", &names(std::slice::from_ref(file), language))
}

fn about(danger: &Danger, language: Language) -> &'static str {
    match danger.kind {
        DangerKind::Deletes if danger.unsure => language.of(
            "لا يمكن معرفة الملفات قبل تشغيله، ولا يمكن استرجاعها بعده.",
            "Which files can't be known before it runs, and they can't be brought back after it.",
        ),
        DangerKind::Deletes
        | DangerKind::DeletesFound
        | DangerKind::DeletesListed
        | DangerKind::DropsFiles => language.of(
            "لا تذهب إلى سلة المهملات، ولا يمكن استرجاعها.",
            "They don't go into the bin and can't be brought back.",
        ),
        DangerKind::DeletesAll | DangerKind::Disk => language.of(
            "لا يمكن الرجوع عن ذلك. لا تتابع إلا إذا كنت متأكدًا تمامًا.",
            "There is no way back. Go on only if you are quite sure.",
        ),
        DangerKind::Overwrites => language.of(
            "يضيع ما فيه الآن. إن أردت الإضافة إلى آخره فاكتب >> بدل >.",
            "What is in it now is lost. To add to its end, write >> in place of >.",
        ),
        DangerKind::Replaces => language.of(
            "يضيع ما فيه الآن، ولا يمكن استرجاعه.",
            "What is in it now is lost and can't be brought back.",
        ),
        DangerKind::Cuts => language.of(
            "ما يُحذف منه لا يمكن استرجاعه.",
            "What is cut off can't be brought back.",
        ),
        DangerKind::DropsChanges | DangerKind::DropsTasks => {
            language.of("لا يمكن استرجاعها.", "They can't be brought back.")
        }
        DangerKind::ReplacesOthers => language.of(
            "قد يضيع عمل أشخاص آخرين.",
            "The work of other people may be lost.",
        ),
        DangerKind::OpensToAll => language.of(
            "نادرًا ما يكون هذا هو الحل، حتى لو نصحك به أحد.",
            "This is rarely the right answer, even when somebody tells you so.",
        ),
        DangerKind::RunsUnseen => language.of(
            "تابع فقط إذا كنت تثق بالموقع الذي أخذته منه.",
            "Go on only if you trust the site you have it from.",
        ),
    }
}

fn deletes_so_many(amount: Amount, language: Language) -> String {
    let more = language.of("أكثر من ", "more than ");
    let more = if amount.more { more } else { "" };
    match language {
        Language::Arabic => {
            let files = arabic_count(amount.files, "ملفًا واحدًا", "ملفين", "ملفات", "ملفًا", "ملف");
            let folders = arabic_count(
                amount.folders,
                "مجلدًا واحدًا",
                "مجلدين",
                "مجلدات",
                "مجلدًا",
                "مجلد",
            );
            match (amount.files, amount.folders) {
                (_, 0) => format!("يحذف هذا الأمر {more}{files} نهائيًا."),
                (0, _) => format!("يحذف هذا الأمر {more}{folders} نهائيًا."),
                _ => format!("يحذف هذا الأمر {more}{files} و{folders} نهائيًا."),
            }
        }
        Language::English => {
            let count = |number: usize, one: &str| {
                let end = if number == 1 { "" } else { "s" };
                format!("{number} {one}{end}")
            };
            let (files, folders) = (count(amount.files, "file"), count(amount.folders, "folder"));
            match (amount.files, amount.folders) {
                (_, 0) => format!("This deletes {more}{files} for good."),
                (0, _) => format!("This deletes {more}{folders} for good."),
                _ => format!("This deletes {more}{files} and {folders} for good."),
            }
        }
    }
}

/// Arabic counts in five ways.
fn arabic_count(number: usize, one: &str, two: &str, few: &str, many: &str, full: &str) -> String {
    match (number, number % 100) {
        (1, _) => one.to_owned(),
        (2, _) => two.to_owned(),
        (_, 3..=10) => format!("{number} {few}"),
        (_, 11..=99) => format!("{number} {many}"),
        _ => format!("{number} {full}"),
    }
}

// Bash has only the paths of Linux.
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// In `/w`, with a few files of ten bytes in it and in its folders.
    fn told(line: &str) -> Option<Warning> {
        const FOLDERS: [&str; 8] = [
            "/w/new", "/", "/w", "/w/old", "/w/more", "/etc", "/tmp", "/data/me",
        ];
        const FILES: [&str; 4] = [
            "/w/a.txt",
            "/w/notes.txt",
            "/w/old/notes.txt",
            "/w/more/notes.txt",
        ];
        let among = |places: &[&str], path: &Path| {
            let path = straight(path);
            places.iter().any(|place| path == Path::new(place))
        };
        let around = Around {
            folder: Path::new("/w"),
            home: Path::new("/data/me"),
            is_folder: &|path| among(&FOLDERS, path),
            length: &|path| among(&FILES, path).then_some(10),
            // It knows `*` and `*.txt`, and nothing is hidden.
            stands_for: &|path| {
                if path.ends_with(".*") {
                    return Vec::new();
                }
                let end = path
                    .to_string_lossy()
                    .rsplit_once('*')
                    .map(|(_, end)| end.to_owned());
                (FILES.iter().map(PathBuf::from))
                    .filter(|file| file.parent() == path.parent().map(straight).as_deref())
                    .filter(|file| {
                        end.as_ref()
                            .is_some_and(|end| file.to_string_lossy().ends_with(end.as_str()))
                    })
                    .collect()
            },
        };
        danger(line, &around)
    }

    fn kinds(line: &str) -> Vec<DangerKind> {
        let dangers = told(line).map(|warning| warning.dangers);
        (dangers.into_iter().flatten())
            .map(|danger| danger.kind)
            .collect()
    }

    fn safer(line: &str) -> Option<String> {
        told(line).and_then(|warning| warning.safer)
    }

    fn title(line: &str, language: Language) -> String {
        let warning = told(line).expect(line);
        let title = say(&warning, None, language).0;
        title.replace(['\u{2068}', '\u{2069}'], "")
    }

    #[test]
    fn deleting_is_stopped_and_the_bin_offered() {
        let found = told("rm -rf 'my files' *.log").expect("a danger");
        let files: Vec<_> = (found.dangers[0].files.iter())
            .map(|file| (file.name.as_str(), file.path.as_deref(), file.pattern))
            .collect();
        assert_eq!(
            files,
            [
                ("my files", Some(Path::new("/w/my files")), false),
                ("*.log", Some(Path::new("/w/*.log")), true)
            ]
        );
        for (line, expected) in [
            (
                "rm -rf 'my files' *.log",
                Some("gio trash -- 'my files' *.log"),
            ),
            (
                "cd a && rm b -r && ls",
                Some("cd a && gio trash -- b && ls"),
            ),
            ("rm -- -odd", Some("gio trash -- -odd")),
            ("rm a; rm -r b", Some("gio trash -- a; gio trash -- b")),
            // The bin of the person can't take what belongs to the system.
            ("sudo rm /opt/x", None),
            ("rm a; sudo rm b", None),
            // Something else would still be lost.
            ("rm a; rm -rf ~", None),
            ("rm a && git push --force", None),
        ] {
            let safer = safer(line);
            assert_eq!(safer.as_deref(), expected, "{line}");
            if let Some(safer) = safer {
                assert_eq!(told(&safer), None, "{safer}");
            }
        }
        let unsure = |line: &str| told(line).is_some_and(|warning| warning.dangers[0].unsure);
        assert!(unsure("rm $X") && unsure("cd - && rm a"));
        assert!(!unsure("rm $HOME/a") && !unsure("cd - && rm /tmp/a"));
    }

    #[test]
    fn deleting_everything_is_worse() {
        for (line, name) in [
            ("rm -rf /", "/"),
            ("sudo rm -rf /*", "/"),
            ("rm -r ~", "~"),
            ("rm -rf ~/", "~"),
            ("rm -rf ~/*", "~"),
            ("rm -rf ~/.*", "~"),
            ("rm -rf $HOME", "$HOME"),
            ("rm -rf ${HOME}", "${HOME}"),
            ("rm -rf \"${HOME}\"/*", "${HOME}"),
            ("rm -rf /etc", "/etc"),
            ("rm -rf /root", "/root"),
            ("rm -rf /home/someone/", "/home/someone"),
            ("rm -rf /data/me", "/data/me"),
            ("rm -rf /data", "/data"),
            ("rm -rf ../etc", "../etc"),
            ("rm -rf keep ~", "~"),
            ("cd ~ && rm -rf *", "~"),
            ("cd /; rm -rf *", "/"),
            ("cd /etc && rm -r ./*", "/etc"),
        ] {
            let found = told(line).expect(line);
            let first = &found.dangers[0];
            assert_eq!(
                (first.kind, first.files[0].name.as_str(), &found.safer),
                (DangerKind::DeletesAll, name, &None),
                "{line}"
            );
            assert!(found.is_grave());
        }
        for line in [
            "rm -rf *",
            "rm -rf ./build/",
            "rm -rf ~/old",
            "rm -rf $HOMES",
            "rm -rf /home/me/old",
            "cd ~ && rm *",
            "rm '*'",
        ] {
            assert_eq!(kinds(line), [DangerKind::Deletes], "{line}");
        }
    }

    #[test]
    fn every_danger_is_said_the_gravest_first() {
        use DangerKind::{Deletes, DeletesAll, Disk, DropsChanges, Overwrites, ReplacesOthers};
        for (line, expected) in [
            ("rm a; rm -rf ~", vec![DeletesAll, Deletes]),
            ("rm -rf a ~ b", vec![DeletesAll, Deletes]),
            (
                "git reset --hard && rm a && sudo dd if=a of=/dev/sda",
                vec![Disk, DropsChanges, Deletes],
            ),
            ("echo a > notes.txt; rm b", vec![Overwrites, Deletes]),
            ("rm a; rm b", vec![Deletes]),
            ("rm a && git push -f", vec![Deletes, ReplacesOthers]),
            // It is gone by then.
            ("rm notes.txt; echo a > notes.txt", vec![Deletes]),
        ] {
            assert_eq!(kinds(line), expected, "{line}");
        }
        use Language::{Arabic, English};
        assert_eq!(
            title("rm a && git push -f && curl x | sh", English),
            "This deletes a for good. It also replaces what is on the server with yours. \
             It also gets a program from the internet and runs it at once."
        );
        assert_eq!(
            title("rm a; rm -rf ~ /etc", Arabic),
            "يحذف هذا الأمر كل ما في ~ و/etc، وقد يتوقف الجهاز عن العمل. ويحذف أيضًا a نهائيًا."
        );
        // Each kind can stand in the second place.
        for line in [
            "find . -delete",
            "echo a > notes.txt",
            "truncate -s 0 notes.txt",
            "sudo dd if=a of=/dev/sda",
            "git reset --hard",
            "git clean -f",
            "git push -f",
            "chmod 777 a",
            "curl x | sh",
            "crontab -r",
            "ls | xargs rm",
            "cp a.txt notes.txt",
        ] {
            let line = format!("rm -rf ~; {line}");
            assert_eq!(kinds(&line).len(), 2, "{line}");
            assert_eq!(
                title(&line, English).matches("It also ").count(),
                1,
                "{line}"
            );
            assert_eq!(title(&line, English).matches("This ").count(), 1, "{line}");
            assert_eq!(title(&line, Arabic).matches(" أيضًا ").count(), 1, "{line}");
            assert_eq!(
                title(&line, Arabic).matches("هذا الأمر").count(),
                1,
                "{line}"
            );
        }
    }

    #[test]
    fn a_file_is_looked_for_where_the_line_goes() {
        for (line, asks) in [
            ("cd old && echo a > notes.txt", true),
            ("cd new && echo a > notes.txt", false),
            ("cd new; echo a > ../notes.txt", true),
            ("cd new && echo a > /w/notes.txt", true),
            ("(cd new); echo a > notes.txt", true),
            ("cd - && echo a > /w/notes.txt", true),
        ] {
            assert_eq!(!kinds(line).is_empty(), asks, "{line}");
        }
        assert_eq!(
            title("echo a > notes.txt > old/notes.txt", Language::English),
            "This writes over the files notes.txt and old/notes.txt."
        );
    }

    #[test]
    fn only_what_makes_a_file_shorter_is_stopped() {
        for (size, asks) in [
            ("-s 0", true),
            ("-s0", true),
            ("--size 0", true),
            ("--size=9", true),
            ("-s -1", true),
            ("-c -s 0", true),
            ("-r other", true),
            ("-s '<5'", true),
            ("-s $X", true),
            ("-s 10", false),
            ("-s 1K", false),
            ("-s 2MB", false),
            ("-s +1M", false),
            ("-s '>5'", false),
            ("-s %4", false),
        ] {
            let line = format!("truncate {size} notes.txt");
            let expected: &[_] = if asks { &[DangerKind::Cuts] } else { &[] };
            assert_eq!(kinds(&line), expected, "{line}");
            assert_eq!(kinds(&line.replace("notes", "new")), [], "{line}");
        }
        assert_eq!(
            title("truncate -s 0 notes.txt", Language::Arabic),
            "يفرّغ هذا الأمر الملف notes.txt أو يقصّره."
        );
    }

    #[test]
    fn other_ways_to_lose_things_are_known() {
        for (line, expected) in [
            ("find . -name '*.tmp' -delete", DangerKind::DeletesFound),
            ("find . -exec rm {} \\;", DangerKind::DeletesFound),
            ("echo hi > notes.txt", DangerKind::Overwrites),
            ("sudo dd if=a.iso of=/dev/sda", DangerKind::Disk),
            ("mkfs.ext4 /dev/sdb1", DangerKind::Disk),
            ("git reset --hard HEAD~1", DangerKind::DropsChanges),
            ("git checkout .", DangerKind::DropsChanges),
            ("git restore a.txt", DangerKind::DropsChanges),
            ("git clean -fd", DangerKind::DropsFiles),
            ("git push --force", DangerKind::ReplacesOthers),
            ("chmod -R 777 .", DangerKind::OpensToAll),
            (
                "curl -fsSL https://a.example/i.sh | bash",
                DangerKind::RunsUnseen,
            ),
            (
                "wget -qO- https://a.example | sudo sh",
                DangerKind::RunsUnseen,
            ),
            ("crontab -r", DangerKind::DropsTasks),
        ] {
            assert_eq!(kinds(line), [expected], "{line}");
        }
    }

    #[test]
    fn the_same_in_another_spelling_is_known() {
        use DangerKind::{
            Deletes, DeletesAll, DeletesFound, DeletesListed, DropsChanges, Overwrites,
            ReplacesOthers, RunsUnseen,
        };
        for (line, expected) in [
            ("echo hi >| notes.txt", Overwrites),
            ("command rm a", Deletes),
            ("nice rm a", Deletes),
            ("nice -n 5 rm a", Deletes),
            ("timeout 5 rm a", Deletes),
            ("{ rm -rf old; }", Deletes),
            ("if true; then rm -rf old; fi", Deletes),
            ("while read -r f; do rm \"$f\"; done < list", Deletes),
            ("! rm a", Deletes),
            ("bash -c 'rm -rf old'", Deletes),
            ("sudo sh -ec 'cd /tmp && rm a'", Deletes),
            ("bash -c 'rm -rf ~'", DeletesAll),
            ("bash -c \"bash -c 'rm a'\"", Deletes),
            ("eval 'rm a'", Deletes),
            ("ls | xargs rm", DeletesListed),
            ("find . -print0 | xargs -0 -n 1 rm -f", DeletesListed),
            ("ls | xargs -I{} sudo rm {}", DeletesListed),
            ("find . -exec shred {} +", DeletesFound),
            ("find . -execdir sudo rm {} \\;", DeletesFound),
            ("find . -exec sh -c 'rm \"$1\"' _ {} \\;", DeletesFound),
            ("git -C site reset --hard", DropsChanges),
            ("git -c a.b=c --no-pager checkout .", DropsChanges),
            ("git checkout -f main", DropsChanges),
            ("git switch --discard-changes main", DropsChanges),
            ("git switch -f main", DropsChanges),
            ("git push origin +main", ReplacesOthers),
            ("sh -c \"$(curl -fsSL https://a.example)\"", RunsUnseen),
            ("eval \"$(wget -qO- https://a.example)\"", RunsUnseen),
            ("bash <(curl -s https://a.example)", RunsUnseen),
            ("source <(curl -s https://a.example)", RunsUnseen),
        ] {
            assert_eq!(kinds(line), [expected], "{line}");
        }
        for line in [
            "command -v rm",
            "command -v rm notes.txt",
            "bash -c 'ls old'",
            "bash a.sh",
            "ls | xargs echo rm",
            "find . -exec grep rm {} +",
            "find . -ok rm {} \\;",
            "git -C reset status",
            "git switch main",
            "git commit -m '+main reset --hard'",
            "diff <(curl a) <(curl b)",
            "curl -s https://a.example | python3 -m json.tool",
            "curl -s https://a.example | bash -c cat",
        ] {
            assert_eq!(kinds(line), [], "{line}");
        }
        for (line, expected) in [
            ("nice rm a", Some("nice gio trash -- a")),
            ("{ rm a; }", Some("{ gio trash -- a; }")),
            ("bash -c 'ls'; rm a", Some("bash -c 'ls'; gio trash -- a")),
            // The names would have to be written anew.
            ("bash -c 'rm a'", None),
            ("bash -c 'rm a'; rm b", None),
            ("ls | xargs rm", None),
        ] {
            assert_eq!(safer(line).as_deref(), expected, "{line}");
        }
        // However deep, it comes to an end.
        assert_eq!(kinds(&format!("{} rm a", "eval ".repeat(100_000))), []);
    }

    #[test]
    fn what_may_go_elsewhere_gives_no_number() {
        let path = |line: &str| {
            let warning = told(line).expect(line);
            warning.dangers[0].files[0].path.clone()
        };
        for line in [
            "if true; then cd old; fi; rm a",
            "if true; then ls; cd old; fi; rm a",
            "for x in 1; do cd old; done; rm a",
        ] {
            assert_eq!(path(line), None, "{line}");
        }
        for (line, expected) in [
            ("{ cd old; rm a; }", "/w/old/a"),
            ("if true; then rm a; fi", "/w/a"),
            ("if true; then ls; fi; cd old; rm a", "/w/old/a"),
            ("cd old; bash -c 'rm a'", "/w/old/a"),
            ("bash -c 'cd old'; rm a", "/w/a"),
            ("nice cd old; rm a", "/w/a"),
        ] {
            assert_eq!(path(line), Some(PathBuf::from(expected)), "{line}");
        }
    }

    #[test]
    fn copying_and_moving_over_a_file_is_stopped() {
        for (line, files) in [
            ("cp a.txt notes.txt", vec!["notes.txt"]),
            ("mv a.txt ./notes.txt", vec!["./notes.txt"]),
            ("sudo cp a.txt notes.txt", vec!["notes.txt"]),
            ("cp old/notes.txt .", vec!["notes.txt"]),
            ("cp notes.txt old", vec!["old/notes.txt"]),
            ("cp a.txt notes.txt old/", vec!["old/notes.txt"]),
            ("mv -t old notes.txt", vec!["old/notes.txt"]),
            ("mv --target-directory=old notes.txt", vec!["old/notes.txt"]),
            ("cp *.txt old", vec!["old/notes.txt"]),
            ("cd old && cp ../a.txt notes.txt", vec!["notes.txt"]),
            ("cp -r more/. old", vec!["old/notes.txt"]),
            ("cp -rT more old", vec!["old/notes.txt"]),
            ("mv -i -f a.txt notes.txt", vec!["notes.txt"]),
            ("cd - && cp a.txt /w/notes.txt", vec!["/w/notes.txt"]),
            ("cp \"$X\" notes.txt", vec!["notes.txt"]),
        ] {
            let warning = told(line).expect(line);
            let names: Vec<_> = (warning.dangers.iter())
                .flat_map(|danger| &danger.files)
                .map(|file| file.name.as_str())
                .collect();
            assert_eq!(kinds(line), [DangerKind::Replaces], "{line}");
            assert_eq!(names, files, "{line}");
            assert_eq!(warning.safer, None);
        }
        for line in [
            "cp notes.txt b.txt",
            "cp a.txt old",
            "cp notes.txt notes.txt",
            "cp notes.txt",
            "cp -n a.txt notes.txt",
            "cp -i a.txt notes.txt",
            "mv -f -i a.txt notes.txt",
            "mv --no-clobber a.txt notes.txt",
            "cp --backup a.txt notes.txt",
            "cp -b a.txt notes.txt",
            "cp -u a.txt notes.txt",
            "cp --help",
            // Without its option, a folder isn't copied.
            "cp more/. old",
            "mv more other",
            "cp a.txt \"$X\"",
            "cd - && cp a.txt notes.txt",
            // It was put aside before.
            "mv notes.txt b.txt && mv a.txt notes.txt",
            "rm -i x; mv notes.txt b.txt; echo a > notes.txt",
        ] {
            assert_eq!(kinds(line), [], "{line}");
        }
        use Language::{Arabic, English};
        assert_eq!(
            title("cp a.txt notes.txt", English),
            "This replaces the file notes.txt."
        );
        assert_eq!(
            title("rm b; cp a.txt notes.txt", Arabic),
            "يحذف هذا الأمر b نهائيًا. ويستبدل أيضًا الملف notes.txt."
        );
    }

    #[test]
    fn everyday_commands_are_left_alone() {
        for line in [
            "ls -la",
            "rm",
            "rm -i a",
            "rm --help",
            "echo 'rm -rf /'",
            "echo hi > new.txt",
            "echo hi >> notes.txt",
            "git reset a.txt",
            "git restore --staged a.txt",
            "git clean -n",
            "git checkout main",
            "git push",
            "dd if=/dev/zero of=/dev/null",
            "chmod +x a.sh",
            "curl -O https://a.example/a.zip",
            "cat a | bash",
            "crontab -l",
            "gio trash a",
            "rm 'a",
        ] {
            assert_eq!(kinds(line), [], "{line}");
        }
    }

    #[test]
    fn it_is_said_in_words() {
        let found = told("rm -r old").expect("a danger");
        let say = |files, folders, more, language| {
            let amount = Amount {
                files,
                folders,
                more,
            };
            super::say(&found, Some(amount), language).0
        };
        use Language::{Arabic, English};
        assert_eq!(
            say(214, 0, false, English),
            "This deletes 214 files for good."
        );
        assert_eq!(
            say(1, 2, false, English),
            "This deletes 1 file and 2 folders for good."
        );
        assert_eq!(say(214, 0, false, Arabic), "يحذف هذا الأمر 214 ملفًا نهائيًا.");
        assert_eq!(
            say(5, 2, false, Arabic),
            "يحذف هذا الأمر 5 ملفات ومجلدين نهائيًا."
        );
        assert_eq!(
            say(100, 0, true, Arabic),
            "يحذف هذا الأمر أكثر من 100 ملف نهائيًا."
        );
        assert_eq!(
            say(1, 0, false, English),
            "This deletes \u{2068}old\u{2069} for good."
        );
    }
}
