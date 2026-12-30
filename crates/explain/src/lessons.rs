//! Ten small lessons in a folder with made-up files.

use std::path::Path;

use crate::Language;
use crate::line::{Tongue, read_in};

/// The name of the folder. In letters every keyboard has at hand there.
pub const FOLDER: &str = "seaglass-practice";

struct Lesson {
    arabic: &'static str,
    english: &'static str,
    /// Whether it is done, from the last command and the folder of the lessons.
    done: fn(&Last, &Path) -> bool,
}

/// The command that ended last.
pub struct Last<'a> {
    /// What was typed.
    pub line: &'a str,
    /// The folder the shell is in now.
    pub folder: &'a Path,
    /// The shell.
    pub tongue: Tongue,
}

impl Last<'_> {
    /// Whether one of these commands ran, with this among its words.
    fn ran(&self, names: &[&str], with: &str) -> bool {
        read_in(self.line, self.tongue).steps.iter().any(|step| {
            let mut words = step
                .words
                .iter()
                .map(|word| word.text.trim_end_matches(['/', '\\']))
                .map(|word| word.strip_prefix(".\\").unwrap_or(word));
            words.next().is_some_and(|name| names.contains(&name))
                && (with.is_empty() || words.any(|word| word == with))
        })
    }
}

const LESSONS: [Lesson; 10] = [
    Lesson {
        arabic: "اكتب ls ثم Enter لترى ما في هذا المجلد.",
        english: "Type ls and press Enter to see what is in this folder.",
        done: |last, _| last.ran(&["ls"], ""),
    },
    Lesson {
        arabic: "الملف story.txt فيه نص. اكتب cat story.txt لتقرأه.",
        english: "story.txt is a file with text. Type cat story.txt to read it.",
        done: |last, _| last.ran(&["cat", "less", "head"], "story.txt"),
    },
    Lesson {
        arabic: "المجلد letters فيه رسائل. اكتب cd letters لتدخله.",
        english: "letters is a folder. Type cd letters to go into it.",
        done: |last, room| last.folder == room.join("letters"),
    },
    Lesson {
        arabic: "أنت الآن داخل letters. اكتب cd .. لترجع إلى المجلد الذي فوقه.",
        english: "You are inside letters now. Type cd .. to go back to the folder above.",
        done: |last, room| last.folder == room,
    },
    Lesson {
        arabic: "أنشئ مجلدًا جديدًا: mkdir trip. لن تظهر أي رسالة، وهذا يعني أنه نجح.",
        english: "Make a new folder: mkdir trip. No message comes, and that means it worked.",
        done: |_, room| room.join("trip").is_dir(),
    },
    Lesson {
        arabic: "انسخ القصة إلى المجلد الجديد: cp story.txt trip",
        english: "Copy the story into the new folder: cp story.txt trip",
        done: |_, room| room.join("trip/story.txt").exists(),
    },
    Lesson {
        arabic: "انقل القائمة إليه أيضًا: mv shopping.txt trip. لن تبقى هنا بعد ذلك.",
        english: "Move the list there, too: mv shopping.txt trip. Then it isn't here any more.",
        done: |_, room| {
            room.join("trip/shopping.txt").exists() && !room.join("shopping.txt").exists()
        },
    },
    Lesson {
        arabic: "اضغط السهم الأعلى ليعود أمر سابق، ثم Enter لتشغيله مرة أخرى. جرّب ذلك مع ls.",
        english: "The arrow up brings back an earlier command, and Enter runs it again. Try it with ls.",
        done: |last, _| last.ran(&["ls"], ""),
    },
    Lesson {
        arabic: "افتح القصة صفحة بعد صفحة: less story.txt. للخروج اضغط q.",
        english: "Open the story page by page: less story.txt. Press q to leave.",
        done: |last, _| last.ran(&["less", "more"], "story.txt"),
    },
    Lesson {
        arabic: "احذف المجلد الذي أنشأته: rm -r trip. {}",
        english: "Delete the folder you made: rm -r trip. {}",
        done: |_, room| !room.join("trip").exists(),
    },
];

/// What is different in PowerShell, by the number of the lesson.
const IN_POWERSHELL: [(usize, Lesson); 2] = [
    (
        4,
        Lesson {
            arabic: "أنشئ مجلدًا جديدًا: mkdir trip. يعرض الأمر المجلد الذي أنشأه.",
            english: "Make a new folder: mkdir trip. The command shows you the folder it made.",
            done: |_, room| room.join("trip").is_dir(),
        },
    ),
    (
        8,
        Lesson {
            arabic: "امسح الشاشة: clear. لا يُحذف أي ملف.",
            english: "Empty the screen: clear. No file is deleted by that.",
            done: |last, _| last.ran(&["clear", "cls"], ""),
        },
    ),
];

fn lesson(number: usize, tongue: Tongue) -> Option<&'static Lesson> {
    let own = IN_POWERSHELL.iter().find(|(at, _)| *at == number);
    let own = own.filter(|_| tongue == Tongue::PowerShell);
    own.map(|(_, lesson)| lesson)
        .or_else(|| LESSONS.get(number))
}

/// How many there are.
#[must_use]
pub fn count() -> usize {
    LESSONS.len()
}

/// What to do in a lesson, counted from 0, or the last words after all of them.
/// `asks` says whether a command that deletes waits for a second word.
#[must_use]
pub fn words(number: usize, asks: bool, tongue: Tongue, language: Language) -> String {
    let Some(this) = lesson(number, tongue) else {
        return language
            .of(
                "انتهى التدريب. بهذه الأوامر تستطيع التنقل بين مجلداتك والعمل على ملفاتك. يمكنك حذف مجلد التدريب متى شئت.",
                "That was the last one. With these you find your way through your own folders. You can delete the practice folder whenever you like.",
            )
            .to_owned();
    };
    let count = LESSONS.len();
    let number = number + 1;
    let deletes = if asks {
        language.of(
            "سيُطلب منك التأكيد قبل الحذف.",
            "You are asked before it happens.",
        )
    } else {
        language.of(
            "يُحذف فورًا ولا يذهب إلى سلة المهملات.",
            "It is gone at once, and doesn't go into the bin.",
        )
    };
    let what = language.of(this.arabic, this.english);
    let what = what.replace("{}", deletes);
    match language {
        Language::Arabic => format!("تدريب {number} من {count}: {what}"),
        Language::English => format!("Lesson {number} of {count}: {what}"),
    }
}

/// Whether a lesson is done.
#[must_use]
pub fn is_done(number: usize, last: &Last, room: &Path) -> bool {
    lesson(number, last.tongue).is_some_and(|this| (this.done)(last, room))
}

/// Puts the files for the lessons into a folder. What the person made there in
/// the meantime stays.
///
/// # Errors
///
/// When the folder can't be written.
pub fn prepare(room: &Path, language: Language) -> std::io::Result<()> {
    std::fs::create_dir_all(room.join("letters"))?;
    // Short lines, so that none is cut in a small window.
    let story = language.of(
        "كان في قرية صغيرة بحّار عجوز\nيجمع الزجاج الذي يرميه البحر.\nيصقله البحر سنوات طويلة\nحتى يصير ناعمًا كالحجر.\n",
        "In a small village lived\nan old sailor who collected\nthe glass the sea threw out.\nFor years it had been rubbed,\nuntil it was smooth as a stone.\n",
    );
    let files = [
        ("story.txt", story),
        (
            "shopping.txt",
            language.of("خبز\nزيت\nليمون\n", "bread\noil\nlemons\n"),
        ),
        (
            "letters/mother.txt",
            language.of(
                "وصلتُ بخير. الطقس جميل.\n",
                "I arrived safely. The weather is lovely.\n",
            ),
        ),
        (
            "letters/friend.txt",
            language.of("متى تزورنا؟\n", "When will you visit us?\n"),
        ),
    ];
    for (name, text) in files {
        // The PowerShell of Windows reads Arabic only when a file says what it is.
        let sign = if cfg!(windows) { "\u{feff}" } else { "" };
        std::fs::write(room.join(name), format!("{sign}{text}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::process::Command;

    use super::*;

    #[test]
    fn powershell_has_the_same_lessons_in_its_own_words() {
        let told = |number| words(number, true, Tongue::PowerShell, Language::English);
        assert!(told(8).contains("clear") && !told(4).contains("No message"));
        assert_eq!(told(5), words(5, true, Tongue::Bash, Language::English));
        let last = Last {
            line: r"cat .\story.txt",
            folder: Path::new("x"),
            tongue: Tongue::PowerShell,
        };
        assert!(is_done(1, &last, Path::new("x")));
        assert!(!is_done(8, &last, Path::new("x")));
    }

    #[cfg(unix)]
    #[test]
    fn whoever_does_what_it_says_gets_through() {
        for language in [Language::Arabic, Language::English] {
            let folder = tempfile::tempdir().expect("a folder");
            let room = folder.path().canonicalize().expect("a path").join(FOLDER);
            prepare(&room, language).expect("written");
            let mut here = room.clone();
            let mut before = String::new();
            for (lesson, line) in [
                "ls",
                "cat story.txt",
                "cd letters",
                "cd ..",
                "mkdir trip",
                "cp story.txt trip",
                "mv shopping.txt trip",
                "ls",
                "less story.txt",
                "rm -r trip",
            ]
            .into_iter()
            .enumerate()
            {
                assert!(
                    words(lesson, true, Tongue::Bash, language).contains(line),
                    "{line}"
                );
                let last = Last {
                    line: &before,
                    folder: &here,
                    tongue: Tongue::Bash,
                };
                assert!(!is_done(lesson, &last, &room), "{line} is not done yet");
                match line.strip_prefix("cd ") {
                    Some("..") => here = here.parent().expect("a folder above").to_owned(),
                    Some(name) => here = here.join(name),
                    None => {
                        let done = Command::new("sh")
                            .args(["-c", line])
                            .current_dir(&here)
                            .output();
                        assert!(done.expect("it runs").status.success(), "{line}");
                    }
                }
                let last = Last {
                    line,
                    folder: &here,
                    tongue: Tongue::Bash,
                };
                assert!(is_done(lesson, &last, &room), "{line} is done");
                before = line.to_owned();
            }
            assert!(!words(count(), true, Tongue::Bash, language).contains("10"));
            // It is said what happens, with the question and without.
            let last = |asks| words(count() - 1, asks, Tongue::Bash, language);
            assert!(last(true) != last(false) && !last(true).contains('{'));
        }
    }

    #[test]
    fn beginning_again_brings_the_files_back() {
        let folder = tempfile::tempdir().expect("a folder");
        let room = folder.path().join(FOLDER);
        prepare(&room, Language::English).expect("written");
        std::fs::remove_file(room.join("shopping.txt")).expect("removed");
        std::fs::write(room.join("mine.txt"), "mine").expect("written");
        prepare(&room, Language::English).expect("written");
        assert!(room.join("shopping.txt").exists() && room.join("mine.txt").exists());
    }
}
