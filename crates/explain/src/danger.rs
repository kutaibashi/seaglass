//! Commands that can't be undone.
//!
//! Only what is known is stopped. That a command isn't named here says nothing
//! about it.

use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::Language;
use crate::around::{Around, Way, path_of, straight};
use crate::line::{Join, Step, Word, read};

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
struct Found {
    dangers: Vec<Danger>,
    /// What to write in place of what, for the bin.
    bin: Vec<(Range<usize>, String)>,
    /// Something is deleted that the bin can't take.
    no_bin: bool,
    /// What earlier commands of the line have deleted already.
    gone: Vec<PathBuf>,
}

impl Found {
    fn add(&mut self, kind: DangerKind, files: Vec<Named>, unsure: bool) {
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

    fn warning(mut self, line: &str) -> Option<Warning> {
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

/// Everything in a line that can't be undone.
#[must_use]
pub fn danger(line: &str, around: &Around) -> Option<Warning> {
    let read = read(line);
    // The shell waits for the rest first.
    if read.open.is_some() {
        return None;
    }
    let mut found = Found::default();
    let mut way = Way::new(around);
    let mut gets = false;
    for step in &read.steps {
        let here = way.enter(step);
        let here = here.as_deref();
        let (words, helped) = without_leaders(&step.words);
        of_step(line, words, helped, here, around, &mut found);
        let name = name(words);
        if gets && matches!(name, "sh" | "bash" | "zsh" | "python3" | "python") {
            found.add(DangerKind::RunsUnseen, Vec::new(), false);
        }
        let passes = (step.joined.as_ref()).is_some_and(|(join, _)| *join == Join::Pipe);
        gets = passes && (gets || matches!(name, "curl" | "wget"));
        writes_over(step, here, around, &mut found);
        // With `sudo`, only that command goes there.
        way.leave(step, if helped { &[] } else { words });
    }
    found.warning(line)
}

/// The words without `sudo` and the like, and whether there was one.
fn without_leaders(words: &[Word]) -> (&[Word], bool) {
    let mut words = words;
    let mut helped = false;
    while let Some(first) = words.first() {
        let leader = matches!(
            first.text.as_str(),
            "sudo" | "pkexec" | "env" | "time" | "nohup"
        );
        let setting = !first.text.starts_with('-') && first.text.contains('=');
        if !leader && !setting {
            break;
        }
        helped |= leader && matches!(first.text.as_str(), "sudo" | "pkexec");
        words = &words[1..];
        while leader && words.first().is_some_and(|word| word.text.starts_with('-')) {
            let takes = matches!(words[0].text.as_str(), "-u" | "-g" | "--user" | "--group");
            words = words.get(1 + usize::from(takes)..).unwrap_or_default();
        }
    }
    (words, helped)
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

fn of_step(
    line: &str,
    words: &[Word],
    helped: bool,
    here: Option<&Path>,
    around: &Around,
    found: &mut Found,
) {
    let Some((first, rest)) = words.split_first() else {
        return;
    };
    let name = name(words);
    let sub = rest.iter().find(|word| !word.text.starts_with('-'));
    let sub = sub.map_or("", |word| word.text.as_str());
    let kind = match name {
        "rm" | "shred" => {
            let no_bin = helped || name == "shred";
            return deletes(line, first, rest, no_bin, here, around, found);
        }
        "truncate" => return cuts(rest, here, around, found),
        "find" if rest.iter().any(|word| word.text == "-delete") => DangerKind::DeletesFound,
        "find"
            if rest
                .windows(2)
                .any(|pair| pair[0].text == "-exec" && pair[1].text == "rm") =>
        {
            DangerKind::DeletesFound
        }
        "dd" if rest
            .iter()
            .any(|word| word.text.starts_with("of=/dev/") && word.text != "of=/dev/null") =>
        {
            DangerKind::Disk
        }
        "wipefs" | "fdisk" | "parted" if !has(rest, "l", &["--list"]) => DangerKind::Disk,
        _ if name == "mkfs" || name.starts_with("mkfs.") => DangerKind::Disk,
        "git" => match sub {
            "reset" if has(rest, "", &["--hard"]) => DangerKind::DropsChanges,
            "clean" if has(rest, "f", &["--force"]) && !has(rest, "n", &["--dry-run"]) => {
                DangerKind::DropsFiles
            }
            "checkout"
                if rest
                    .iter()
                    .any(|word| word.text == "." || word.text == "--") =>
            {
                DangerKind::DropsChanges
            }
            "restore" if !has(rest, "S", &["--staged"]) => DangerKind::DropsChanges,
            "stash"
                if rest
                    .iter()
                    .any(|word| matches!(word.text.as_str(), "drop" | "clear")) =>
            {
                DangerKind::DropsChanges
            }
            "branch" if has(rest, "D", &[]) => DangerKind::DropsChanges,
            "push" if has(rest, "f", &["--force"]) => DangerKind::ReplacesOthers,
            _ => return,
        },
        "chmod"
            if rest
                .iter()
                .any(|word| matches!(word.text.as_str(), "777" | "0777" | "a+rwx")) =>
        {
            DangerKind::OpensToAll
        }
        "crontab" if has(rest, "r", &[]) => DangerKind::DropsTasks,
        _ => return,
    };
    found.add(kind, Vec::new(), false);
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

fn named(word: &Word, here: Option<&Path>, around: &Around) -> Named {
    Named {
        name: word.text.clone(),
        path: path_of(word, here, around.home),
        pattern: word.pattern,
    }
}

fn deletes(
    line: &str,
    first: &Word,
    rest: &[Word],
    no_bin: bool,
    here: Option<&Path>,
    around: &Around,
    found: &mut Found,
) {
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
        if let Some(name) = everything(word, deep, here, around) {
            all.push(Named {
                name,
                ..named(word, here, around)
            });
            continue;
        }
        let file = named(word, here, around);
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
        .map(|word| &line[word.range.clone()])
        .collect();
    let instead = format!("gio trash -- {}", words.join(" "));
    found.bin.push((first.range.start..end, instead));
}

/// What to call it when a word stands for the computer, or all that a person has.
fn everything(word: &Word, deep: bool, here: Option<&Path>, around: &Around) -> Option<String> {
    let mut path = path_of(word, here, around.home)?;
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
        || straight(around.home).starts_with(&path);
    is_everything.then(|| match name.trim_end_matches('/') {
        "" if name.is_empty() && path == straight(around.home) => "~".to_owned(),
        "" => path.to_string_lossy().into_owned(),
        name => name.to_owned(),
    })
}

fn writes_over(step: &Step, here: Option<&Path>, around: &Around, found: &mut Found) {
    let files: Vec<_> = (step.files.iter())
        .filter(|(join, _, _)| *join == Join::Into)
        .filter_map(|(_, _, file)| file.as_ref())
        .map(|word| named(word, here, around))
        .filter(|file| {
            let there = |path: &PathBuf| {
                (around.length)(path).is_some_and(|length| length > 0)
                    && !found.gone.iter().any(|gone| path.starts_with(gone))
            };
            file.path.as_ref().is_some_and(there)
        })
        .collect();
    if !files.is_empty() {
        found.add(DangerKind::Overwrites, files, false);
    }
}

/// `truncate`, which can make a file shorter or longer.
fn cuts(rest: &[Word], here: Option<&Path>, around: &Around, found: &mut Found) {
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
        .map(|word| named(word, here, around))
        .filter(|file| match &file.path {
            Some(path) if !file.pattern => {
                (around.length)(path).is_some_and(|length| length > size.unwrap_or(0))
            }
            _ => true,
        })
        .collect();
    if !files.is_empty() {
        found.add(DangerKind::Cuts, files, false);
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
        DangerKind::Deletes | DangerKind::DeletesFound | DangerKind::DropsFiles => language.of(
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

#[cfg(test)]
mod tests {
    use super::*;

    /// In `/w`, with `notes.txt` of ten bytes in it and in the folder `old`.
    fn told(line: &str) -> Option<Warning> {
        let around = Around {
            folder: Path::new("/w"),
            home: Path::new("/data/me"),
            is_folder: &|path| !path.ends_with("missing"),
            length: &|path| {
                let path = straight(path);
                let there = ["/w/notes.txt", "/w/old/notes.txt"].map(PathBuf::from);
                there.contains(&path).then_some(10)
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
