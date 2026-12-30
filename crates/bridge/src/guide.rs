//! Picks the one thing to say at the foot of a session.

use std::time::Duration;

use explain::Language;
use explain::meaning::{Part, PartKind, explain, names};
use term::Shell;

use crate::ffi::{GuideData, GuideKind, GuidePart};
use crate::learned::Learned;

/// A command that runs longer than this is worth a word.
const LONG: Duration = Duration::from_secs(3);
/// While something runs, a program may ask for a password at any time.
const AGAIN: Duration = Duration::from_millis(400);

/// How the last command ended.
#[derive(Clone, Debug, Default)]
pub(crate) struct Outcome {
    pub(crate) code: Option<i32>,
    pub(crate) silent: bool,
    /// What it printed, once that is known.
    pub(crate) printed: Option<String>,
}

/// What is so in a session.
pub(crate) struct Facts<'a> {
    pub(crate) shell: &'a Shell,
    /// What stands at the prompt, and whether the shell asks for the rest.
    pub(crate) typed: &'a str,
    pub(crate) more: bool,
    /// The program reads something it doesn't show.
    pub(crate) hides: bool,
    /// The program in front.
    pub(crate) front: Option<&'a str>,
    pub(crate) runs_for: Duration,
    pub(crate) outcome: Option<&'a Outcome>,
    /// The keys of the search, if it has tasks.
    pub(crate) tasks: Option<&'a str>,
    pub(crate) language: Language,
}

/// What to say, and by which name it is learned.
pub(crate) struct Guide {
    pub(crate) data: GuideData,
    pub(crate) name: Option<String>,
}

fn nothing() -> Guide {
    Guide {
        data: GuideData::default(),
        name: None,
    }
}

fn say(kind: GuideKind, name: &str, words: impl Into<String>) -> Guide {
    let data = GuideData {
        kind,
        words: words.into(),
        ..GuideData::default()
    };
    let name = (!name.is_empty()).then(|| name.to_owned());
    Guide { data, name }
}

/// The one thing to say now.
pub(crate) fn guide(facts: &Facts, learned: &Learned) -> Guide {
    let mut guide = if facts.shell.running.is_some() {
        while_it_runs(facts)
    } else if facts.shell.at_prompt {
        at_the_prompt(facts, learned)
    } else {
        nothing()
    };
    let known = guide.name.as_ref().is_some_and(|name| learned.knows(name));
    if known {
        guide = nothing();
    }
    if facts.shell.running.is_some() {
        guide.data.again = u32::try_from(AGAIN.as_millis()).unwrap_or(u32::MAX);
    }
    guide
}

fn while_it_runs(facts: &Facts) -> Guide {
    let language = facts.language;
    if facts.hides {
        let words = language.of(
            "اكتب كلمة المرور ثم Enter. لا تظهر أثناء الكتابة، وهذا طبيعي.",
            "Type your password, then Enter. It isn't shown while you type, and that is normal.",
        );
        return say(GuideKind::Password, "@password", words);
    }
    let front = facts.front.unwrap_or_default();
    if let Some(words) = explain::programs::leaving(front, language) {
        return say(GuideKind::Leave, &format!("@leave {front}"), words);
    }
    let line = facts.shell.running.as_deref().unwrap_or_default();
    if explain::programs::waits_for_text(line) {
        let words = language.of(
            "ينتظر الأمر أن تكتب له نصًا. Ctrl+D ينهي النص، وCtrl+C يوقف الأمر.",
            "The command waits for you to type text. Ctrl+D ends the text, Ctrl+C stops the command.",
        );
        return say(GuideKind::Text, "@text", words);
    }
    if facts.runs_for >= LONG {
        let words = language.of(
            "ما زال يعمل. انتظر، أو اضغط Ctrl+C لإيقافه.",
            "Still running. Wait, or press Ctrl+C to stop it.",
        );
        return say(GuideKind::Running, "@running", words);
    }
    nothing()
}

fn at_the_prompt(facts: &Facts, learned: &Learned) -> Guide {
    let language = facts.language;
    if facts.more {
        let words = match explain::line::read(facts.typed).open {
            Some('"') => language.of(
                "ما زالت علامة الاقتباس \" مفتوحة. أغلقها، أو اضغط Ctrl+C لتبدأ من جديد.",
                "The quote \" is still open. Close it, or press Ctrl+C to begin again.",
            ),
            Some(_) => language.of(
                "ما زالت علامة الاقتباس ' مفتوحة. أغلقها، أو اضغط Ctrl+C لتبدأ من جديد.",
                "The quote ' is still open. Close it, or press Ctrl+C to begin again.",
            ),
            None => language.of(
                "لم يكتمل الأمر بعد. أكمله، أو اضغط Ctrl+C لتبدأ من جديد.",
                "The command isn't whole yet. Go on, or press Ctrl+C to begin again.",
            ),
        };
        return say(GuideKind::More, "", words);
    }
    if !facts.typed.trim().is_empty() {
        return typing(facts, learned);
    }
    let Some(outcome) = facts.outcome else {
        return idle(facts);
    };
    if outcome.code == Some(0) {
        if outcome.silent {
            let words = language.of(
                "تم. لا تظهر أي رسالة عندما ينجح هذا الأمر.",
                "Done. This command says nothing when all went well.",
            );
            return say(GuideKind::Done, "@done", words);
        }
        return idle(facts);
    }
    let Some(printed) = &outcome.printed else {
        return nothing();
    };
    let meaning = explain::errors::meaning(outcome.code, printed, language);
    let unknown = language.of(
        "لم ينجح الأمر. السبب مكتوب فوق.",
        "It didn't work. The reason is written above.",
    );
    say(GuideKind::Failed, "", meaning.unwrap_or(unknown))
}

fn idle(facts: &Facts) -> Guide {
    let language = facts.language;
    let mut words = language
        .of(
            "اكتب أمرًا ثم اضغط Enter.",
            "Type a command and press Enter.",
        )
        .to_owned();
    if let Some(keys) = facts.tasks.filter(|keys| !keys.is_empty()) {
        let search = language.of(
            " لا تعرف أي أمر تحتاج؟ اضغط {} واكتب ما تريد فعله.",
            " Not sure which one? Press {} and say what you want to do.",
        );
        words += &search.replace("{}", &format!("\u{2068}{keys}\u{2069}"));
    }
    say(GuideKind::Idle, "@idle", words)
}

/// What the parts of the command mean that the person doesn't know yet.
fn typing(facts: &Facts, learned: &Learned) -> Guide {
    let parts = explain(facts.typed, facts.language);
    let mut command = String::new();
    let mut fresh = false;
    let mut told: Vec<Part> = Vec::new();
    // The names of what isn't known yet since the last command.
    for part in parts {
        let known = match part.kind {
            PartKind::Command | PartKind::Unknown => {
                command.clone_from(&part.text);
                learned.knows(&part.text)
            }
            PartKind::Choice => learned.knows(&choice(&command, &part.text)),
            PartKind::Place | PartKind::Join => learned.knows(&part.text),
        };
        fresh |= !known && part.kind != PartKind::Unknown;
        told.push(part);
    }
    if !fresh {
        return nothing();
    }
    let parts = told
        .into_iter()
        .filter(|part| part.kind != PartKind::Unknown);
    let mut guide = say(GuideKind::Typing, "", "");
    guide.data.parts = parts
        .map(|part| GuidePart {
            text: part.text,
            words: part.words,
        })
        .collect();
    guide
}

/// The name an option is learned by, without its value.
fn choice(command: &str, option: &str) -> String {
    let bare = option.split([' ', '=']).next().unwrap_or(option);
    format!("{command} {bare}")
}

/// Everything in a command that went well, by the names it is learned by.
pub(crate) fn lessons_of(line: &str) -> Vec<String> {
    let mut command = String::new();
    let parts = explain(line, Language::English).into_iter();
    let mut learned: Vec<_> = parts
        .map(|part| match part.kind {
            PartKind::Command | PartKind::Unknown => {
                command.clone_from(&part.text);
                part.text
            }
            PartKind::Choice => choice(&command, &part.text),
            PartKind::Place | PartKind::Join => part.text,
        })
        .collect();
    learned.extend(names(line));
    learned.sort_unstable();
    learned.dedup();
    learned
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Room {
        shell: Shell,
        outcome: Option<Outcome>,
        learned: Learned,
    }

    impl Room {
        fn waiting() -> Self {
            let shell = Shell {
                marked: true,
                at_prompt: true,
                ..Shell::default()
            };
            Self {
                shell,
                outcome: None,
                learned: Learned::default(),
            }
        }

        fn running(line: &str) -> Self {
            let mut room = Self::waiting();
            room.shell.at_prompt = false;
            room.shell.running = Some(line.to_owned());
            room
        }

        fn ask(&self, change: impl FnOnce(&mut Facts<'_>)) -> Guide {
            let mut facts = Facts {
                shell: &self.shell,
                typed: "",
                more: false,
                hides: false,
                front: None,
                runs_for: Duration::ZERO,
                outcome: self.outcome.as_ref(),
                tasks: None,
                language: Language::English,
            };
            change(&mut facts);
            guide(&facts, &self.learned)
        }
    }

    #[test]
    fn the_command_being_typed_is_explained() {
        let guide = Room::waiting().ask(|facts| facts.typed = "rm -r old");
        assert_eq!(guide.data.kind, GuideKind::Typing);
        let parts: Vec<_> = guide
            .data
            .parts
            .iter()
            .map(|part| part.text.as_str())
            .collect();
        assert_eq!(parts, ["rm", "-r"]);
        let arabic = Room::waiting().ask(|facts| {
            facts.typed = "ls";
            facts.language = Language::Arabic;
        });
        assert_eq!(arabic.data.parts[0].words, "يعرض ما في المجلد");
        // Half a word is nothing to talk about.
        assert_eq!(
            Room::waiting().ask(|facts| facts.typed = "mkdi").data.kind,
            GuideKind::Nothing
        );
    }

    #[test]
    fn what_is_known_is_no_longer_explained() {
        let mut room = Room::waiting();
        for _ in 0..5 {
            for name in lessons_of("ls -l") {
                room.learned.seen(&name);
            }
        }
        assert_eq!(
            room.ask(|facts| facts.typed = "ls -l").data.kind,
            GuideKind::Nothing
        );
        // With something new in it, all of it is told.
        let guide = room.ask(|facts| facts.typed = "ls -la");
        assert_eq!(guide.data.parts.len(), 3);
        for _ in 0..5 {
            room.learned.seen("@idle");
        }
        assert_eq!(room.ask(|_| {}).data.kind, GuideKind::Nothing);
    }

    #[test]
    fn a_program_that_runs_is_talked_about() {
        let kind = |line: &str, change: &dyn Fn(&mut Facts<'_>)| {
            Room::running(line).ask(|facts| change(facts)).data.kind
        };
        assert_eq!(
            kind("sudo apt update", &|facts| facts.hides = true),
            GuideKind::Password
        );
        assert_eq!(
            kind("man ls", &|facts| facts.front = Some("less")),
            GuideKind::Leave
        );
        assert_eq!(
            kind("cat", &|facts| facts.front = Some("cat")),
            GuideKind::Text
        );
        assert_eq!(kind("make", &|_| {}), GuideKind::Nothing);
        assert_eq!(
            kind("make", &|facts| facts.runs_for = LONG),
            GuideKind::Running
        );
        // The window asks again, because nothing tells when a password is wanted.
        assert!(Room::running("make").ask(|_| {}).data.again > 0);
        assert_eq!(Room::waiting().ask(|_| {}).data.again, 0);
    }

    #[test]
    fn the_end_of_a_command_is_told() {
        let mut room = Room::waiting();
        let mut kind = |code, silent, printed: Option<&str>| {
            let printed = printed.map(str::to_owned);
            room.outcome = Some(Outcome {
                code,
                silent,
                printed,
            });
            let guide = room.ask(|_| {});
            (guide.data.kind, guide.data.words)
        };
        assert_eq!(kind(Some(0), true, None).0, GuideKind::Done);
        assert_eq!(kind(Some(0), false, None).0, GuideKind::Idle);
        assert_eq!(kind(Some(1), false, None).0, GuideKind::Nothing);
        let (failed, words) = kind(Some(1), false, Some("cat: a: No such file or directory"));
        assert!(failed == GuideKind::Failed && words.starts_with("Nothing here has this name"));
        assert!(
            kind(Some(3), false, Some("odd"))
                .1
                .starts_with("It didn't work")
        );
    }

    #[test]
    fn a_command_that_is_not_whole_says_what_is_missing() {
        let words = |typed: &'static str| {
            let guide = Room::waiting().ask(|facts| {
                facts.typed = typed;
                facts.more = true;
            });
            guide.data.words
        };
        assert!(words("echo 'a\nb").contains("quote '"));
        assert!(words("echo \"a\nb").contains("quote \""));
        assert!(words("for a in b\ndo").contains("isn't whole"));
    }

    #[test]
    fn whoever_has_tasks_is_told_where() {
        let guide = Room::waiting().ask(|facts| facts.tasks = Some("Ctrl+Shift+P"));
        assert!(guide.data.words.contains("Ctrl+Shift+P"));
    }
}
