//! Decides on which side a paragraph starts.

use crate::letters::Script;
use crate::words::{Word, WordKind, words};

/// Where a paragraph starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    /// Like English.
    #[default]
    Left,
    /// Like Arabic.
    Right,
}

/// What the terminal knows about a text besides its letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hint {
    /// Typed at the shell's prompt.
    pub input: bool,
    /// Printed by a command that lists things.
    pub listing: bool,
    /// Sentences, and nothing a program printed. A date begins no log there.
    pub prose: bool,
}

/// The side of a paragraph, from all of its text.
#[must_use]
pub fn side(text: &str, hint: Hint) -> Side {
    let words = words(text);
    let is_arabic = |word: &&Word| word.kind == WordKind::Counted(Script::Rtl);
    let counted = || {
        words
            .iter()
            .filter(|word| matches!(word.kind, WordKind::Counted(_)))
    };
    let arabic = counted().filter(is_arabic).count();
    let all = counted().count();
    if arabic == 0 || hint.listing || (!hint.prose && is_technical(text, &words)) {
        return Side::Left;
    }
    let starts = |mut words: std::slice::Iter<'_, Word>| {
        words
            .find(|word| word.kind != WordKind::Marker)
            .is_some_and(|word| is_arabic(&word))
    };
    if hint.input && !starts(words.iter()) {
        return Side::Left;
    }
    let opens = counted().next().is_some_and(|word| is_arabic(&word));
    if (opens && arabic * 4 >= all) || (arabic >= 2 && arabic * 10 >= all * 4) {
        Side::Right
    } else {
        Side::Left
    }
}

/// Whether this is a command, code, a listing or a log, whatever its words.
fn is_technical(text: &str, words: &[Word]) -> bool {
    let mut pieces = text.split_whitespace();
    let first = pieces.next().unwrap_or_default();
    let prompt = matches!(first, "$" | "%");
    let code = matches!(first, "//" | "/*" | "<!--") || text.trim_end().ends_with([';', '{', '}']);
    let listing = is_permissions(first) || is_size(first);
    let log = is_date(first) || std::iter::once(first).chain(pieces.take(2)).any(is_clock);
    prompt || code || listing || log || only_quoted(text, before_comment(text, words))
}

/// The words in front of a comment at the end of a line of code. All of them
/// when there is no such comment.
fn before_comment<'a>(text: &str, words: &'a [Word]) -> &'a [Word] {
    let comment = [" //", " /*", " <!--", " # "]
        .iter()
        .filter_map(|sign| text.find(sign))
        .min()
        .unwrap_or(text.len());
    let count = words
        .iter()
        .take_while(|word| word.range.start < comment)
        .count();
    &words[..count]
}

/// Whether all Arabic stands in quotes with other words around them.
fn only_quoted(text: &str, words: &[Word]) -> bool {
    let arabic_is_quoted = words
        .iter()
        .filter(|word| word.kind == WordKind::Counted(Script::Rtl))
        .all(|word| word.quoted);
    let is_other = |word: &Word| match word.kind {
        WordKind::Counted(Script::Other) | WordKind::Code => true,
        WordKind::Other => text[word.range.clone()].is_ascii(),
        _ => false,
    };
    arabic_is_quoted && words.iter().any(|word| !word.quoted && is_other(word))
}

/// `drwxr-xr-x`, as `ls -l` prints it.
fn is_permissions(word: &str) -> bool {
    let bytes = word.as_bytes();
    matches!(bytes.len(), 10 | 11)
        && b"-dlcbps".contains(&bytes[0])
        && bytes[1..10].iter().all(|byte| b"rwxsStT-".contains(byte))
}

/// `16K`, as `ls -s` and `du` print it.
fn is_size(word: &str) -> bool {
    word.trim_end_matches("iB")
        .strip_suffix(['K', 'M', 'G', 'T'])
        .is_some_and(|number| {
            number.starts_with(|c: char| c.is_ascii_digit())
                && number
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || b".,".contains(&byte))
        })
}

/// Whether a word has this form, where `0` stands for any digit.
fn has_form(word: &str, form: &str) -> bool {
    word.len() >= form.len()
        && word
            .bytes()
            .zip(form.bytes())
            .all(|(byte, wanted)| match wanted {
                b'0' => byte.is_ascii_digit(),
                _ => byte == wanted,
            })
}

fn is_date(word: &str) -> bool {
    let word = word.trim_start_matches('[');
    has_form(word, "0000-00-00") || has_form(word, "0000/00/00")
}

/// A time with seconds, which people rarely write in a sentence.
fn is_clock(word: &str) -> bool {
    has_form(word.trim_start_matches('['), "00:00:00")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Hint = Hint {
        input: false,
        listing: false,
        prose: false,
    };
    const INPUT: Hint = Hint {
        input: true,
        listing: false,
        prose: false,
    };
    const LISTING: Hint = Hint {
        input: false,
        listing: true,
        prose: false,
    };

    #[test]
    fn in_prose_a_date_begins_no_log() {
        let text = "2026-12-29 أصلحنا الخادم وعاد إلى العمل";
        assert_eq!(side(text, PLAIN), Side::Left);
        let prose = Hint {
            prose: true,
            ..PLAIN
        };
        assert_eq!(side(text, prose), Side::Right);
        assert_eq!(side("2026-12-29 the server works", prose), Side::Left);
    }

    #[test]
    fn arabic_sentences_start_at_the_right() {
        for text in [
            "Docker لا يعمل اليوم",
            "افتح الملف src/components/ArticleBody.astro ثم شغّل npm test",
            "النتيجة: npm test",
            "نص English نص",
            "مرحبا",
            "● القهوة باعتدال",
            "1. الخطوة الأولى",
            "2026 أُنشئ المشروع",
            "📦 تم التثبيت",
            "خصم 30% لمدة ٣ أيام (حتى 2026/12/31)",
            "src/main.ts هو الملف الأول",
            "שלום קובץ 42",
            "قال «نعم» ثم ذهب",
            "«مرحبا بكم»",
            "10:30 موعد الاجتماع",
            "افتح الملف // ثم أغلقه",
            "# مشروع الطرفية",
        ] {
            assert_eq!(side(text, PLAIN), Side::Right, "{text}");
        }
    }

    #[test]
    fn everything_else_starts_at_the_left() {
        for text in [
            "Hello مرحبا world",
            "- حفيف (Hafeef): the rustle of leaves",
            "title = \"الملف قديم\"",
            "echo 'المشروع مبني على Qt بلا مشكلة' | wc",
            "$ git commit -m إصلاح اتجاه النص",
            "% ls مجلد الصور القديمة",
            "16K كيف-يعمل-الإنترنت.md",
            "16K ملف قديم",
            "2026-12-28 10:22 فشل الاتصال بالخادم",
            "[2026-12-28 10:22:01] فشل الاتصال بالخادم",
            "Dec 28 10:22:01 فشل الاتصال بالخادم الرئيسي",
            "drwxr-xr-x 2 ali ali 4096 مقالات",
            "-rw-r--r-- 1 ali ali 4096 الملف الأول",
            "// هذا تعليق عربي",
            "الاسم = القيمة;",
            "let title = \"مرحبا\"; // تعليق عربي",
            "count += 1  /* عدد الملفات الجديدة",
            "npm install # تثبيت كل الحزم المطلوبة",
            " \"مرحبا\" ✓ -> x",
            "https://example.com/مقالات/الخادم?page=2",
            "... 2026-12-28",
            "",
        ] {
            assert_eq!(side(text, PLAIN), Side::Left, "{text}");
        }
    }

    #[test]
    fn commands_and_listings_stay_at_the_left() {
        assert_eq!(side("المقالات", LISTING), Side::Left);
        assert_eq!(side("git commit إصلاح اتجاه النص", INPUT), Side::Left);
        assert_eq!(side("أين يوجد README.md", INPUT), Side::Right);
    }
}
