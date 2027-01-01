//! Picks the one thing to say at the foot of a session.

use std::time::Duration;

use assistants::Assistant;
use explain::Language;
use explain::line::Tongue;
use explain::meaning::{Part, PartKind, explain_in, names_in};
use term::Shell;

use crate::ffi::{GuideData, GuideKind, GuidePart, WayKind, WishData, WishKind};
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
    pub(crate) ai: Option<Ai<'a>>,
    /// What to do in the practice folder.
    pub(crate) lesson: Option<&'a str>,
    /// They came for Claude Code, which doesn't run here yet.
    pub(crate) wants_claude: bool,
    pub(crate) language: Language,
    /// The shell.
    pub(crate) tongue: Tongue,
}

/// What is so while an AI has the keyboard.
pub(crate) struct Ai<'a> {
    pub(crate) assistant: Assistant,
    pub(crate) asked: &'a WishData,
    /// What the command would do that can't be undone, and what is worth knowing.
    pub(crate) danger: Option<(String, String)>,
    /// It waits for a message.
    pub(crate) rests: bool,
    /// It waits for an answer.
    pub(crate) asks: bool,
    /// It runs in the home folder, and not in one for its work.
    pub(crate) at_home: bool,
}

/// What to say, and by which name it is learned.
pub(crate) struct Guide {
    pub(crate) data: GuideData,
    pub(crate) name: Option<String>,
}

fn is_arabic(letter: char) -> bool {
    ('\u{600}'..='\u{6FF}').contains(&letter)
}

fn nothing() -> Guide {
    Guide {
        data: GuideData::default(),
        name: None,
    }
}

fn say(kind: GuideKind, name: &str, words: impl Into<String>) -> Guide {
    let words = words.into();
    debug_assert!(
        !words.contains(is_arabic) || words.starts_with(is_arabic),
        "an Arabic sentence that begins with a Latin word turns around: {words}"
    );
    let data = GuideData {
        kind,
        words,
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
    if let Some(ai) = &facts.ai {
        return with_ai(ai, facts.tongue, language);
    }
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
    if explain::programs::waits_for_text(line, facts.tongue) {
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

/// `AI` in the words is its name.
fn with_ai(ai: &Ai, tongue: Tongue, language: Language) -> Guide {
    let who = match ai.assistant {
        Assistant::Claude => "Claude",
        other => other.name(),
    };
    if let Some((title, about)) = &ai.danger {
        let words = language.of("يسألك AI: {} {}", "AI asks you: {} {}");
        let words = words.replace("AI", who);
        let words = words.replacen("{}", title, 1).replacen("{}", about, 1);
        return say(GuideKind::AsksGrave, "", words);
    }
    let text = format!("\u{2068}{}\u{2069}", ai.asked.text);
    let say = |kind, name: &str, words: &str| say(kind, name, words.replace("AI", who));
    let about_file = |name: &str, words: &str| {
        let mut guide = say(GuideKind::Asks, name, words);
        guide.data.words = guide.data.words.replace("{}", &text);
        guide
    };
    match ai.asked.kind {
        WishKind::Command => {
            let words = language.of(
                "يريد AI تشغيل هذا الأمر. اضغط 1 لتوافق هذه المرة فقط، أو Esc لترفض.",
                "AI wants to run this command. Press 1 to say yes this one time, or Esc to say no.",
            );
            let mut guide = say(GuideKind::Asks, "", words);
            guide.data.parts = commands_in(&ai.asked.text, tongue, language);
            guide
        }
        WishKind::Create => about_file(
            "@asks create",
            language.of(
                "يريد AI إنشاء الملف {}. لا يُكتب شيء قبل موافقتك.",
                "AI wants to make the file {}. Nothing is written before you say yes.",
            ),
        ),
        WishKind::Edit => about_file(
            "@asks edit",
            language.of(
                "يريد AI تعديل الملف {}. تُحذف الأسطر الحمراء وتُضاف الخضراء.",
                "AI wants to change the file {}. The red lines go, and the green ones come.",
            ),
        ),
        WishKind::Read => about_file(
            "@asks read",
            language.of(
                "يريد AI قراءة الملف {}. القراءة لا تغيّر شيئًا فيه.",
                "AI wants to read the file {}. Reading changes nothing in it.",
            ),
        ),
        WishKind::Fetch => about_file(
            "@asks fetch",
            language.of(
                "يريد AI قراءة هذه الصفحة من الإنترنت: {}",
                "AI wants to read this page of the internet: {}",
            ),
        ),
        _ if ai.asks => {
            let words = language.of(
                "يسألك AI سؤالًا. اقرأه في الأعلى قبل أن تجيب.",
                "AI asks you something. Read it above before you answer.",
            );
            say(GuideKind::Asks, "", words)
        }
        _ if !ai.rests => nothing(),
        _ if ai.at_home => {
            let words = language.of(
                "يعمل AI الآن في مجلدك الشخصي كله. الأفضل أن تفتحه في مجلد خاص بعملك.",
                "AI works in all of your home folder now. It is better off in a folder of its own.",
            );
            let name = format!("@{} at home", ai.assistant.command());
            say(GuideKind::Claude, &name, words)
        }
        _ => {
            let words = language.of(
                "اكتب ما تريده بكلامك ثم Enter. Esc يوقف AI، وCtrl+C مرتين يخرج منه.",
                "Say what you want in your own words, then Enter. Esc stops AI, Ctrl+C twice leaves it.",
            );
            say(
                GuideKind::Claude,
                &format!("@{}", ai.assistant.command()),
                words,
            )
        }
    }
}

/// The commands in a line, each once. What isn't known is said to be so.
fn commands_in(line: &str, tongue: Tongue, language: Language) -> Vec<GuidePart> {
    let mut parts: Vec<GuidePart> = Vec::new();
    // On Windows, Claude Code writes for Bash as well as for PowerShell.
    let mut told = explain_in(line, Tongue::Bash, language);
    if tongue == Tongue::PowerShell {
        let unknown = |parts: &[Part]| {
            let unknown = parts.iter().filter(|part| part.kind == PartKind::Unknown);
            unknown.count()
        };
        let other = explain_in(line, tongue, language);
        if unknown(&other) < unknown(&told) {
            told = other;
        }
    }
    for part in told {
        let words = match part.kind {
            PartKind::Command => part.words,
            PartKind::Unknown => language.of("لا أعرفه", "not known here").to_owned(),
            _ => continue,
        };
        let text = part.text;
        if !parts.iter().any(|known| known.text == text) {
            parts.push(GuidePart { text, words });
        }
    }
    parts
}

fn at_the_prompt(facts: &Facts, learned: &Learned) -> Guide {
    let language = facts.language;
    if facts.more {
        let words = match explain::line::read_in(facts.typed, facts.tongue).open {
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
        let mut guide = typing(facts, learned);
        if let Some(lesson) = facts.lesson {
            // Both stay in sight: what to do, and what the command means.
            guide.data.kind = GuideKind::Lesson;
            lesson.clone_into(&mut guide.data.words);
        }
        return guide;
    }
    let Some(outcome) = facts.outcome else {
        return idle(facts);
    };
    if outcome.code == Some(0) {
        if outcome.silent && facts.lesson.is_none() {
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
    let meaning = explain::errors::meaning(outcome.code, printed, facts.tongue, language);
    let unknown = language.of(
        "لم ينجح الأمر. السبب مكتوب فوق.",
        "It didn't work. The reason is written above.",
    );
    say(GuideKind::Failed, "", meaning.unwrap_or(unknown))
}

fn idle(facts: &Facts) -> Guide {
    let language = facts.language;
    if let Some(lesson) = facts.lesson {
        return say(GuideKind::Lesson, "", lesson);
    }
    if facts.wants_claude {
        let words = language.of(
            "هنا تكتب الأوامر. لتبدأ مع Claude Code اضغط الزر.",
            "Commands are typed here. Press the button to begin with Claude Code.",
        );
        let mut guide = say(GuideKind::Idle, "", words);
        guide.data.way = WayKind::Claude;
        return guide;
    }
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
    let mut guide = say(GuideKind::Idle, "@idle", words);
    if facts.tasks.is_some() {
        guide.data.way = WayKind::Practice;
    }
    guide
}

/// What the parts of the command mean that the person doesn't know yet.
fn typing(facts: &Facts, learned: &Learned) -> Guide {
    let parts = explain_in(facts.typed, facts.tongue, facts.language);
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
pub(crate) fn lessons_of(line: &str, tongue: Tongue) -> Vec<String> {
    let mut command = String::new();
    let parts = explain_in(line, tongue, Language::English).into_iter();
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
    learned.extend(names_in(line, tongue));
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
                ai: None,
                wants_claude: false,
                lesson: None,
                language: Language::English,
                tongue: Tongue::Bash,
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
            for name in lessons_of("ls -l", Tongue::Bash) {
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
    fn what_an_ai_asks_is_put_in_plain_words() {
        let all = |assistant, kind, text: &str, danger: Option<&str>, asks| {
            let asked = WishData {
                kind,
                text: text.to_owned(),
            };
            let danger = danger.map(|title| (title.to_owned(), "No way back.".to_owned()));
            let room = Room::running("claude");
            let shell = &room.shell;
            let facts = Facts {
                shell,
                typed: "",
                more: false,
                hides: false,
                front: Some("claude"),
                runs_for: LONG,
                outcome: None,
                tasks: None,
                ai: Some(Ai {
                    assistant,
                    asked: &asked,
                    danger,
                    rests: true,
                    asks,
                    at_home: false,
                }),
                wants_claude: false,
                lesson: None,
                language: Language::English,
                tongue: Tongue::Bash,
            };
            guide(&facts, &room.learned).data
        };
        let asks = |assistant, kind, text, danger| all(assistant, kind, text, danger, false);
        let ask = |kind, text, danger| asks(Assistant::Claude, kind, text, danger);
        let told = ask(WishKind::Command, "mkdir a && frob a | mkdir b", None);
        assert_eq!(told.kind, GuideKind::Asks);
        let parts: Vec<_> = told
            .parts
            .iter()
            .map(|part| (part.text.as_str(), part.words.as_str()))
            .collect();
        assert_eq!(
            parts,
            [("mkdir", "makes a new folder"), ("frob", "not known here")]
        );
        let told = ask(WishKind::Command, "rm -rf a", Some("This deletes a."));
        assert_eq!(told.kind, GuideKind::AsksGrave);
        assert_eq!(told.words, "Claude asks you: This deletes a. No way back.");
        assert!(
            ask(WishKind::Read, "/etc/hosts", None)
                .words
                .contains("/etc/hosts")
        );
        assert_eq!(ask(WishKind::Nothing, "", None).kind, GuideKind::Claude);
        // The name is that of the program, and a file may have any.
        let told = asks(Assistant::Antigravity, WishKind::Edit, "AI.txt", None);
        let words = "Antigravity wants to change the file \u{2068}AI.txt\u{2069}.";
        assert!(told.words.starts_with(words), "{}", told.words);
        let told = asks(Assistant::Codex, WishKind::Command, "rm a", Some("AI?"));
        assert_eq!(told.words, "Codex asks you: AI? No way back.");
        // One that isn't known is not passed over.
        let told = all(Assistant::Codex, WishKind::Nothing, "", None, true);
        let words = "Codex asks you something. Read it above before you answer.";
        assert_eq!((told.kind, &*told.words), (GuideKind::Asks, words));
    }

    #[test]
    fn everything_can_be_said_in_arabic() {
        let mut told = 0;
        for kind in [
            WishKind::Nothing,
            WishKind::Command,
            WishKind::Create,
            WishKind::Edit,
            WishKind::Read,
            WishKind::Fetch,
        ] {
            for danger in [
                None,
                Some(("يحذف هذا الأمر كل شيء.".to_owned(), "لا رجوع.".to_owned())),
            ] {
                for at_home in [false, true] {
                    let asked = WishData {
                        kind,
                        text: "a.txt".to_owned(),
                    };
                    let claude = Ai {
                        assistant: Assistant::Codex,
                        asked: &asked,
                        danger: danger.clone(),
                        rests: true,
                        asks: at_home,
                        at_home,
                    };
                    let words = with_ai(&claude, Tongue::Bash, Language::Arabic).data.words;
                    assert!(words.starts_with(is_arabic), "{words}");
                    assert!(words.contains("Codex") && !words.contains("AI"), "{words}");
                    told += 1;
                }
            }
        }
        assert_eq!(told, 24);
    }

    #[test]
    fn whoever_has_tasks_is_told_where() {
        let guide = Room::waiting().ask(|facts| facts.tasks = Some("Ctrl+Shift+P"));
        assert!(guide.data.words.contains("Ctrl+Shift+P"));
    }
}
