//! Commands that can't be undone.
//!
//! Only what is known is stopped. That a command isn't named here says nothing
//! about it.

use crate::Language;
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

/// A command that can't be undone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Danger {
    /// What would be lost.
    pub kind: DangerKind,
    /// The files it is about, as written, without quotes.
    pub files: Vec<String>,
    /// What the files are can't be known before the shell runs it.
    pub unsure: bool,
    /// The same line, but the files go into the bin.
    pub safer: Option<String>,
}

impl Danger {
    fn of(kind: DangerKind) -> Self {
        Self {
            kind,
            files: Vec::new(),
            unsure: false,
            safer: None,
        }
    }
}

/// The first thing in a line that can't be undone. `is_there` says whether a
/// file is there and has something in it, by its name as written.
#[must_use]
pub fn danger(line: &str, is_there: &dyn Fn(&str) -> bool) -> Option<Danger> {
    let read = read(line);
    // The shell waits for the rest first.
    if read.open.is_some() {
        return None;
    }
    let mut steps = read.steps.iter().peekable();
    let mut gets = false;
    while let Some(step) = steps.next() {
        let (words, helped) = without_leaders(&step.words);
        if let Some(danger) = of_step(line, words, helped) {
            return Some(danger);
        }
        let name = name(words);
        if gets && matches!(name, "sh" | "bash" | "zsh" | "python3" | "python") {
            return Some(Danger::of(DangerKind::RunsUnseen));
        }
        let passes = (step.joined.as_ref()).is_some_and(|(join, _)| *join == Join::Pipe);
        gets = passes && (gets || matches!(name, "curl" | "wget"));
        if let Some(danger) = writes_over(step, is_there) {
            return Some(danger);
        }
    }
    None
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

fn of_step(line: &str, words: &[Word], helped: bool) -> Option<Danger> {
    let (first, rest) = words.split_first()?;
    let name = name(words);
    let sub = rest.iter().find(|word| !word.text.starts_with('-'));
    let sub = sub.map_or("", |word| word.text.as_str());
    let kind = match name {
        "rm" | "shred" => {
            return deletes(line, first, rest, helped || name == "shred");
        }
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
            _ => return None,
        },
        "chmod"
            if rest
                .iter()
                .any(|word| matches!(word.text.as_str(), "777" | "0777" | "a+rwx")) =>
        {
            DangerKind::OpensToAll
        }
        "crontab" if has(rest, "r", &[]) => DangerKind::DropsTasks,
        "truncate" => DangerKind::Overwrites,
        _ => return None,
    };
    let mut danger = Danger::of(kind);
    if kind == DangerKind::Overwrites {
        danger.files = files(rest).map(|word| word.text.clone()).collect();
    }
    Some(danger)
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

fn deletes(line: &str, first: &Word, rest: &[Word], no_bin: bool) -> Option<Danger> {
    // It asks before each one itself.
    if has(rest, "iI", &["--interactive"]) && !has(rest, "f", &["--force"]) {
        return None;
    }
    let files: Vec<_> = files(rest).collect();
    let last = files.last()?;
    let all = files.iter().any(|word| is_everything(&word.text));
    let kind = if all {
        DangerKind::DeletesAll
    } else {
        DangerKind::Deletes
    };
    let mut danger = Danger::of(kind);
    danger.unsure = files.iter().any(|word| word.computed);
    if !no_bin && !all {
        // The names stay as they are written, for the shell to read.
        let named: Vec<_> = files.iter().map(|word| &line[word.range.clone()]).collect();
        let (before, after) = (&line[..first.range.start], &line[last.range.end..]);
        let end = rest.iter().map(|word| word.range.end).max()?;
        let after = if end > last.range.end {
            &line[end..]
        } else {
            after
        };
        danger.safer = Some(format!("{before}gio trash -- {}{after}", named.join(" ")));
    }
    danger.files = files.into_iter().map(|word| word.text.clone()).collect();
    Some(danger)
}

/// The computer, or all that a person has.
fn is_everything(path: &str) -> bool {
    let bare = path.trim_end_matches(['/', '*']);
    matches!(
        bare,
        "" | "~" | "$HOME" | "/home" | "/etc" | "/usr" | "/var" | "/boot" | "/bin" | "/lib"
    ) && !matches!(path, "" | "*")
        && !path.starts_with('*')
}

fn writes_over(step: &Step, is_there: &dyn Fn(&str) -> bool) -> Option<Danger> {
    let (_, _, file) = (step.files.iter()).find(|(join, _, file)| {
        *join == Join::Into
            && file
                .as_ref()
                .is_some_and(|word| !word.computed && is_there(&word.text))
    })?;
    let mut danger = Danger::of(DangerKind::Overwrites);
    danger.files = file.iter().map(|word| word.text.clone()).collect();
    Some(danger)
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

/// What would happen, and what is worth knowing about it.
#[must_use]
pub fn say(danger: &Danger, amount: Option<Amount>, language: Language) -> (String, String) {
    let one = (danger.files.first()).filter(|_| danger.files.len() == 1);
    let named = one.map_or_else(String::new, |file| format!("\u{2068}{file}\u{2069}"));
    let title = match danger.kind {
        DangerKind::Deletes => match amount {
            Some(amount) if amount.files + amount.folders > 1 || amount.more => {
                deletes_so_many(amount, language)
            }
            _ if one.is_some() => language
                .of("يحذف هذا الأمر {} نهائيًا.", "This deletes {} for good.")
                .replace("{}", &named),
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
            .replace("{}", &named_or(&named, language)),
        DangerKind::DeletesFound => language
            .of(
                "يحذف هذا الأمر كل ما يجده، نهائيًا.",
                "This deletes everything it finds, for good.",
            )
            .to_owned(),
        DangerKind::Overwrites => language
            .of(
                "يكتب هذا الأمر فوق الملف {}.",
                "This writes over the file {}.",
            )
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
    };
    (title, about(danger, language).to_owned())
}

fn named_or(named: &str, language: Language) -> String {
    if named.is_empty() {
        language.of("هذا المكان", "this place").to_owned()
    } else {
        named.to_owned()
    }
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
        DangerKind::DropsChanges => language.of("لا يمكن استرجاعها.", "They can't be brought back."),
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
        DangerKind::DropsTasks => language.of("لا يمكن استرجاعها.", "They can't be brought back."),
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

    fn kind(line: &str) -> Option<DangerKind> {
        danger(line, &|name| name == "notes.txt").map(|danger| danger.kind)
    }

    #[test]
    fn deleting_is_stopped_and_the_bin_offered() {
        let found = danger("rm -rf 'my files' *.log", &|_| false).expect("a danger");
        assert_eq!(found.kind, DangerKind::Deletes);
        assert_eq!(found.files, ["my files", "*.log"]);
        assert_eq!(
            found.safer.as_deref(),
            Some("gio trash -- 'my files' *.log")
        );
        let safer = |line: &str| danger(line, &|_| false).and_then(|danger| danger.safer);
        assert_eq!(
            safer("cd a && rm b -r && ls").as_deref(),
            Some("cd a && gio trash -- b && ls")
        );
        assert_eq!(safer("rm -- -odd").as_deref(), Some("gio trash -- -odd"));
        // The bin of the person can't take what belongs to the system.
        assert_eq!(safer("sudo rm /opt/x"), None);
        assert!(danger("rm $X", &|_| false).is_some_and(|danger| danger.unsure));
    }

    #[test]
    fn deleting_everything_is_worse() {
        for line in [
            "rm -rf /",
            "sudo rm -rf /*",
            "rm -r ~",
            "rm -rf ~/",
            "rm -rf $HOME",
            "rm -rf /etc",
        ] {
            let found = danger(line, &|_| false).expect(line);
            assert_eq!(
                (found.kind, found.safer),
                (DangerKind::DeletesAll, None),
                "{line}"
            );
        }
        assert_eq!(kind("rm -rf *"), Some(DangerKind::Deletes));
        assert_eq!(kind("rm -rf ./build/"), Some(DangerKind::Deletes));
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
            assert_eq!(kind(line), Some(expected), "{line}");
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
            assert_eq!(kind(line), None, "{line}");
        }
    }

    #[test]
    fn it_is_said_in_words() {
        let found = danger("rm -r old", &|_| false).expect("a danger");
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
