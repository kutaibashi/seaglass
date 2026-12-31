//! What common errors mean, and what helps.

use crate::Language;
use crate::line::Tongue;

/// Whether a line of what was printed holds one of these, whatever the letters.
struct Rule {
    signs: &'static [&'static str],
    arabic: &'static str,
    english: &'static str,
}

/// The first one that fits counts, so what says more comes first.
const RULES: [Rule; 30] = [
    Rule {
        signs: &["externally-managed-environment"],
        arabic: "يحمي النظام مكتبات Python الخاصة به. أنشئ مكانًا لمشروعك أولًا: python3 -m venv .venv",
        english: "The system keeps its own Python libraries safe. Make a place for your project first: python3 -m venv .venv",
    },
    Rule {
        signs: &["not a git repository"],
        arabic: "هذا المجلد ليس مشروع Git. انتقل إلى مجلد المشروع بالأمر cd، أو ابدأ واحدًا هنا بالأمر git init.",
        english: "This folder is no Git project. Go to the project's folder with cd, or begin one here with git init.",
    },
    Rule {
        signs: &["nothing to commit"],
        arabic: "لم يتغيّر شيء منذ آخر حفظ، أو لم تختر ما تحفظه بالأمر git add.",
        english: "Nothing has changed since the last stage, or you haven't chosen what to keep with git add.",
    },
    Rule {
        signs: &["please tell me who you are"],
        arabic: "يريد Git أن يعرف اسمك وبريدك أولًا. اكتب الأمرين اللذين يعرضهما فوق.",
        english: "Git wants to know your name and address first. Type the two commands it shows above.",
    },
    Rule {
        signs: &[
            "could not read package.json",
            "no such file or directory, open",
            "enoent: no such file or directory",
        ],
        arabic: "ملف المشروع غير موجود هنا. انتقل أولًا إلى مجلد المشروع بالأمر cd.",
        english: "The file of the project isn't here. Go to the project's folder with cd first.",
    },
    Rule {
        signs: &["missing script"],
        arabic: "لا توجد مهمة بهذا الاسم. اكتب npm run لترى المهام الموجودة.",
        english: "There is no task of this name. Type npm run to see those there are.",
    },
    Rule {
        signs: &[
            "could not get lock",
            "dpkg frontend lock",
            "unable to lock database",
        ],
        arabic: "يثبّت برنامج آخر شيئًا الآن. انتظر قليلًا ثم حاول مرة أخرى.",
        english: "Another program is installing something. Wait a little and try again.",
    },
    Rule {
        signs: &["unable to locate package", "has no installation candidate"],
        arabic: "لا يوجد برنامج بهذا الاسم في القائمة. تحقق من الاسم، أو حدّث القائمة بالأمر sudo apt update.",
        english: "No program of this name is in the list. Check the name, or renew the list with sudo apt update.",
    },
    Rule {
        signs: &["no match for argument"],
        arabic: "لا يوجد برنامج بهذا الاسم. ابحث عنه بالأمر dnf search.",
        english: "No program has this name. Look for it with dnf search.",
    },
    Rule {
        signs: &["target not found:"],
        arabic: "لا يوجد برنامج بهذا الاسم. ابحث عنه بالأمر pacman -Ss.",
        english: "No program has this name. Look for it with pacman -Ss.",
    },
    Rule {
        signs: &["failed retrieving file"],
        arabic: "تعذّر تنزيل البرنامج، وغالبًا لأن قائمة البرامج قديمة. حدّث النظام أولًا بالأمر sudo pacman -Syu.",
        english: "The program couldn't be downloaded, mostly because the list of programs is old. Update the system first with sudo pacman -Syu.",
    },
    Rule {
        signs: &["is not in the sudoers file"],
        arabic: "لا يحق لحسابك استعمال صلاحيات المدير. اسأل من يدير هذا الجهاز.",
        english: "Your account may not act as the administrator. Ask whoever looks after this computer.",
    },
    Rule {
        signs: &[
            "incorrect password",
            "sorry, try again",
            "authentication failure",
        ],
        arabic: "كلمة المرور غير صحيحة. لا تظهر أثناء كتابتها، فتحقق من لغة لوحة المفاتيح.",
        english: "The password was wrong. It isn't shown while you type, so check the language of the keyboard.",
    },
    Rule {
        signs: &["permission denied (publickey"],
        arabic: "لم يتعرّف الجهاز الآخر على مفتاحك.",
        english: "The other computer doesn't know your key.",
    },
    Rule {
        signs: &["permission denied", "eacces", "are you root"],
        arabic: "لا تملك صلاحية لذلك، لأن الملف لغيرك أو للنظام. لا تضف sudo إلا إذا كنت تعرف لماذا.",
        english: "You may not do this: it belongs to somebody else or to the system. Add sudo only if you know why.",
    },
    Rule {
        signs: &["operation not permitted"],
        arabic: "لا يسمح النظام بذلك.",
        english: "The system doesn't allow this.",
    },
    Rule {
        signs: &["is a directory"],
        arabic: "هذا مجلد، والأمر يحتاج ملفًا. لترى ما فيه اكتب ls ثم اسمه.",
        english: "This is a folder, and the command wants a file. To see what is in it, type ls and its name.",
    },
    Rule {
        signs: &["not a directory"],
        arabic: "هذا ملف، والأمر يحتاج مجلدًا.",
        english: "This is a file, and the command wants a folder.",
    },
    Rule {
        signs: &["directory not empty"],
        arabic: "المجلد ليس فارغًا، ولذلك بقي كما هو.",
        english: "The folder isn't empty, so it was left as it is.",
    },
    Rule {
        signs: &["file exists"],
        arabic: "يوجد شيء بهذا الاسم من قبل. اختر اسمًا آخر.",
        english: "Something of this name is there already. Choose another name.",
    },
    Rule {
        signs: &[
            "no such file or directory",
            "cannot access",
            "does not exist",
        ],
        arabic: "لا يوجد ملف أو مجلد بهذا الاسم هنا. اكتب ls لترى الموجود، وانتبه إلى الحروف الكبيرة والصغيرة.",
        english: "Nothing here has this name. Type ls to see what there is, and mind big and small letters.",
    },
    Rule {
        signs: &["no space left on device"],
        arabic: "امتلأ القرص. احذف ما لا تحتاجه، أو اكتب df -h لترى المساحة الباقية.",
        english: "The disk is full. Delete what you don't need, or type df -h to see how much is left.",
    },
    Rule {
        signs: &[
            "could not resolve host",
            "temporary failure in name resolution",
            "name or service not known",
            "network is unreachable",
        ],
        arabic: "لم يجد الجهاز هذا العنوان. تحقق من اتصالك بالإنترنت ومن كتابة العنوان.",
        english: "The computer can't find this address. Check your internet connection, and how the address is written.",
    },
    Rule {
        signs: &["connection refused"],
        arabic: "وصل الطلب، لكن لا يوجد برنامج يجيب هناك. ربما لم يبدأ بعد.",
        english: "The way is open, but no program answers there. Perhaps it has not started yet.",
    },
    Rule {
        signs: &["connection timed out", "operation timed out"],
        arabic: "لم يجب الجهاز الآخر في الوقت المحدد.",
        english: "The other computer didn't answer in time.",
    },
    Rule {
        signs: &["address already in use", "eaddrinuse"],
        arabic: "يستعمل برنامج آخر هذا المنفذ. ربما ما زالت نسخة سابقة تعمل.",
        english: "Another program uses this port. Perhaps an earlier copy still runs.",
    },
    Rule {
        signs: &[
            "missing operand",
            "missing file operand",
            "missing destination",
        ],
        arabic: "ينقص الأمر شيء بعده، مثل اسم ملف.",
        english: "The command needs something after it, such as the name of a file.",
    },
    Rule {
        signs: &[
            "invalid option",
            "unrecognized option",
            "unknown option",
            "unexpected argument",
        ],
        arabic: "لا يعرف الأمر أحد الخيارات التي تبدأ بشرطة. تحقق من كتابته.",
        english: "The command doesn't know one of the options that begin with a dash. Check how it is written.",
    },
    Rule {
        signs: &[
            "syntax error near unexpected token",
            "unexpected end of file",
        ],
        arabic: "في السطر علامة في غير مكانها، مثل قوس أو علامة اقتباس.",
        english: "A sign in the line is in the wrong place, such as a bracket or a quote.",
    },
    Rule {
        signs: &["command not found", ": not found"],
        arabic: "لا يوجد أمر بهذا الاسم. تحقق من كتابته، أو ثبّت البرنامج أولًا.",
        english: "There is no command of this name. Check how it is written, or install the program first.",
    },
];

/// What PowerShell says, and programs of Windows. Where it speaks the language of the
/// person, only the names it has for its faults stay as they are. These come first.
const OF_WINDOWS: [Rule; 8] = [
    Rule {
        signs: &[
            "running scripts is disabled",
            "is not digitally signed",
            "pssecurityexception",
        ],
        arabic: "لا يسمح Windows هنا بتشغيل ملفات ps1. إن كان الملف لك فاكتب: Set-ExecutionPolicy RemoteSigned -Scope CurrentUser",
        english: "Windows allows no ps1 script files here. If the file is yours, type: Set-ExecutionPolicy RemoteSigned -Scope CurrentUser",
    },
    Rule {
        signs: &["is not recognized as", "commandnotfoundexception"],
        arabic: "لا يوجد أمر بهذا الاسم. تحقق من كتابته، أو ثبّت البرنامج أولًا.",
        english: "There is no command of this name. Check how it is written, or install the program first.",
    },
    Rule {
        signs: &[
            "because it is being used by another process",
            "being used by another process",
            "ebusy",
        ],
        arabic: "يستعمل برنامج آخر هذا الملف الآن. أغلقه ثم حاول مرة أخرى.",
        english: "Another program has this file open. Close it and try again.",
    },
    Rule {
        signs: &[
            "access is denied",
            "unauthorizedaccess",
            "requires elevation",
            "permission denied",
            "eacces",
            "eperm",
        ],
        arabic: "لا تملك صلاحية لذلك، لأن الملف لغيرك أو للنظام. لا تشغّل البرنامج كمدير إلا إذا كنت تعرف لماذا.",
        english: "You may not do this: it belongs to somebody else or to the system. Run it as administrator only if you know why.",
    },
    Rule {
        signs: &[
            "because it does not exist",
            "pathnotfound",
            "the system cannot find the",
        ],
        arabic: "لا يوجد ملف أو مجلد بهذا الاسم هنا. اكتب ls لترى الموجود.",
        english: "Nothing here has this name. Type ls to see what there is.",
    },
    Rule {
        signs: &["already exists", "itemexist"],
        arabic: "يوجد شيء بهذا الاسم من قبل. اختر اسمًا آخر.",
        english: "Something of this name is there already. Choose another name.",
    },
    Rule {
        signs: &[
            "a parameter cannot be found",
            "namedparameternotfound",
            "a positional parameter cannot be found",
        ],
        arabic: "لا يعرف الأمر أحد الخيارات التي تبدأ بشرطة. تحقق من كتابته.",
        english: "The command doesn't know one of the options that begin with a dash. Check how it is written.",
    },
    Rule {
        signs: &["not enough space on the disk"],
        arabic: "امتلأ القرص. احذف ما لا تحتاجه، أو اكتب Get-Volume لترى المساحة الباقية.",
        english: "The disk is full. Delete what you don't need, or type Get-Volume to see how much is left.",
    },
];

/// What an error means, by the code a command ended with and what it printed.
#[must_use]
pub fn meaning(
    code: Option<i32>,
    printed: &str,
    tongue: Tongue,
    language: Language,
) -> Option<&'static str> {
    if code == Some(0) {
        return None;
    }
    // Somebody pressed Ctrl+C or Ctrl+\.
    if matches!(code, Some(130 | 131)) {
        return Some(language.of("أوقفته أنت.", "You stopped it."));
    }
    let printed = printed.to_lowercase();
    let first: &[Rule] = match tongue {
        Tongue::Bash => &[],
        Tongue::PowerShell => &OF_WINDOWS,
    };
    let mut rules = first.iter().chain(&RULES);
    let rule = rules.find(|rule| rule.signs.iter().any(|sign| printed.contains(sign)));
    let known = rule.map(|rule| language.of(rule.arabic, rule.english));
    known.or(match code {
        Some(127) => Some(language.of(
            "لا يوجد أمر بهذا الاسم. تحقق من كتابته، أو ثبّت البرنامج أولًا.",
            "There is no command of this name. Check how it is written, or install the program first.",
        )),
        // That is a mark of Linux, and so are its words.
        Some(126 | 137) if tongue == Tongue::PowerShell => None,
        Some(126) => Some(language.of(
            "الملف موجود، لكن لا يُسمح بتشغيله. إن كنت تثق به فاكتب chmod +x ثم اسمه.",
            "The file is there but may not be run. If you trust it, type chmod +x and its name.",
        )),
        Some(137) => Some(language.of(
            "أوقفه النظام، وغالبًا لأن الذاكرة امتلأت.",
            "The system stopped it, mostly because the memory was full.",
        )),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(code: i32, printed: &str) -> &'static str {
        meaning(Some(code), printed, Tongue::Bash, Language::English).unwrap_or_default()
    }

    #[test]
    fn powershell_is_understood_in_every_language() {
        let told = |printed: &str| meaning(Some(1), printed, Tongue::PowerShell, Language::English);
        for (printed, begins) in [
            (
                "gti: The term 'gti' is not recognized as a name of a cmdlet",
                "There is no command",
            ),
            (
                "    + FullyQualifiedErrorId : CommandNotFoundException",
                "There is no command",
            ),
            (
                "Get-Item: Cannot find path 'C:\\a' because it does not exist.",
                "Nothing here has this name",
            ),
            (
                "File a.ps1 cannot be loaded because running scripts is disabled on this system.",
                "Windows allows no ps1",
            ),
            ("npm ERR! code EACCES", "You may not do this"),
            ("fatal: not a git repository", "This folder is no Git"),
        ] {
            let words = told(printed).unwrap_or_default();
            assert!(words.starts_with(begins), "{printed}: {words}");
            assert!(!words.contains("sudo"), "{words}");
        }
        for rule in &OF_WINDOWS {
            for sign in rule.signs {
                assert_eq!(*sign, sign.to_lowercase());
                assert_eq!(told(sign), Some(rule.english), "{sign}");
            }
        }
        assert_eq!(told("something odd"), None);
    }

    #[test]
    fn errors_are_told_in_plain_words() {
        for (code, printed, begins) in [
            (
                1,
                "cat: a.txt: No such file or directory",
                "Nothing here has this name",
            ),
            (
                1,
                "mkdir: cannot create directory 'a': File exists",
                "Something of this name",
            ),
            (1, "bash: ./a.sh: Permission denied", "You may not do this"),
            (
                255,
                "git@a.example: Permission denied (publickey).",
                "The other computer doesn't know",
            ),
            (
                128,
                "fatal: not a git repository (or any of the parent directories): .git",
                "This folder is no Git",
            ),
            (127, "gti: command not found", "There is no command"),
            (127, "", "There is no command"),
            (126, "", "The file is there"),
            (130, "anything", "You stopped it"),
        ] {
            assert!(
                told(code, printed).starts_with(begins),
                "{printed}: {}",
                told(code, printed)
            );
        }
    }

    #[test]
    fn what_is_not_known_is_not_guessed() {
        let told = |code, printed| meaning(Some(code), printed, Tongue::Bash, Language::Arabic);
        assert_eq!(told(1, "something odd"), None);
        assert_eq!(told(0, "No such file or directory"), None);
    }

    #[test]
    fn every_rule_can_be_reached() {
        for rule in &RULES {
            for sign in rule.signs {
                assert_eq!(*sign, sign.to_lowercase());
                assert_eq!(told(1, sign), rule.english, "{sign}");
            }
            assert!(
                rule.arabic
                    .chars()
                    .any(|c| ('\u{600}'..='\u{6FF}').contains(&c))
            );
        }
    }
}
