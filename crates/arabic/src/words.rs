//! Splits text into words and says what each one is.

use std::ops::Range;

use crate::letters::{Script, is_digit, script};

/// What a word is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WordKind {
    /// A word of a language, which counts when the side is decided.
    Counted(Script),
    /// A path, file name, address, option, or code between backticks.
    Code,
    /// The sign in front of a message or a list item.
    Marker,
    /// Digits, with their signs and unit.
    Number,
    /// Punctuation or pictures.
    Other,
}

/// One word, without the punctuation around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// Its bytes in the text.
    pub range: Range<usize>,
    /// What it is.
    pub kind: WordKind,
    /// It stands inside quotes.
    pub quoted: bool,
}

/// The words of a text, in order.
#[must_use]
pub fn words(text: &str) -> Vec<Word> {
    let quotes = quotes(text);
    let mut words = Vec::new();
    let mut at = 0;
    while let Some(blank) = text[at..].find(|c: char| !c.is_whitespace()) {
        let start = at + blank;
        let end = text[start..]
            .find(char::is_whitespace)
            .map_or(text.len(), |length| start + length);
        let (range, kind) = if words.is_empty() && is_marker(&text[start..end]) {
            (start..end, WordKind::Marker)
        } else {
            read_word(text, start..end)
        };
        at = end.max(range.end);
        words.push(Word {
            quoted: quotes.iter().any(|quote| quote.contains(&range.start)),
            range,
            kind,
        });
    }
    words
}

/// The word in a piece of text without blanks.
fn read_word(text: &str, piece: Range<usize>) -> (Range<usize>, WordKind) {
    let inner = text[piece.clone()].trim_start_matches(OPENING);
    let start = piece.end - inner.len();
    let name = without_attached(inner);
    let begins = piece.end - name.len();
    if name.starts_with('`')
        && let Some(length) = text[begins + 1..].find('`')
    {
        // Code between backticks may hold blanks.
        return (begins..begins + length + 2, WordKind::Code);
    }
    let code = name.trim_end_matches(CLOSING);
    if is_code(code) {
        return (begins..begins + code.len(), WordKind::Code);
    }
    let word = inner.trim_end_matches(CLOSING);
    if word.is_empty() {
        return (piece, WordKind::Other);
    }
    let kind = if is_number(word) {
        WordKind::Number
    } else {
        word.chars()
            .map(script)
            .find(|script| *script != Script::None)
            .map_or(WordKind::Other, WordKind::Counted)
    };
    (start..start + word.len(), kind)
}

/// A word without what Arabic writes together with it: "and", "then", "with",
/// "for", "like" and "the" are letters in front of a name, and not of it.
fn without_attached(word: &str) -> &str {
    let mut rest = word.strip_prefix(['و', 'ف']).unwrap_or(word);
    rest = rest.strip_prefix(['ب', 'ل', 'ك']).unwrap_or(rest);
    rest = rest
        .strip_prefix("ال")
        .or_else(|| rest.strip_prefix('ل'))
        .unwrap_or(rest);
    rest = rest.strip_prefix('ـ').unwrap_or(rest);
    let latin = |name: &str| name.starts_with(|c: char| c.is_ascii_alphabetic());
    let begins_a_name = latin(rest)
        || rest.strip_prefix(['/', '-']).is_some_and(latin)
        || ["`", "--", "~/", "./", "../"]
            .iter()
            .any(|start| rest.starts_with(start));
    if begins_a_name { rest } else { word }
}

const OPENING: [char; 10] = ['(', '[', '{', '<', '"', '\'', '«', '“', '‘', '…'];
const CLOSING: [char; 19] = [
    '.', ',', ':', ';', '!', '?', ')', ']', '}', '>', '"', '\'', '»', '”', '’', '،', '؛', '؟', '…',
];

/// Whether the first word of a text is only a sign in front of it.
fn is_marker(word: &str) -> bool {
    let sign = matches!(
        word,
        "●" | "○"
            | "⏺"
            | "•"
            | "◦"
            | "▪"
            | "■"
            | "·"
            | "❯"
            | "›"
            | ">"
            | "-"
            | "–"
            | "—"
            | "*"
            | "+"
            | "✻"
            | "✽"
            | "✶"
            | "✳"
            | "✢"
            | "✔"
            | "✓"
            | "✗"
            | "☐"
            | "☒"
    );
    let heading = word.bytes().all(|byte| byte == b'#');
    let number = word
        .strip_suffix(['.', ')'])
        .is_some_and(|digits| !digits.is_empty() && digits.chars().all(is_digit));
    sign || heading || number
}

fn is_code(word: &str) -> bool {
    let latin = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphabetic());
    let path = ["/", "./", "../", "~/"]
        .iter()
        .any(|start| word.len() > start.len() && word.starts_with(start));
    let joined = word.match_indices(['/', '\\']).any(|(at, slash)| {
        latin(word[..at].chars().next_back()) || latin(word[at + slash.len()..].chars().next())
    });
    let option = word
        .strip_prefix("--")
        .or_else(|| word.strip_prefix(['-', '~', '.']))
        .is_some_and(|name| latin(name.chars().next()));
    let named = word.rsplit_once('.').is_some_and(|(stem, ending)| {
        !stem.ends_with('.')
            && ending.len() <= 8
            && latin(ending.chars().next())
            && ending.bytes().all(|byte| byte.is_ascii_alphanumeric())
    });
    // C++, C# and A+: the signs would jump to the other end.
    let signed = word
        .trim_end_matches(['+', '#'])
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric())
        && word.ends_with(['+', '#'])
        && latin(word.chars().next());
    word.contains("://") || path || joined || option || named || signed
}

fn is_number(word: &str) -> bool {
    let digits = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = word.len() - digits.len();
    let sign = |c: char| ".,:/-+%×٪٫٬$€£#~=<>".contains(c);
    unit <= 4
        && (unit == 0 || digits.ends_with(is_digit))
        && digits.contains(is_digit)
        && digits.chars().all(|c| is_digit(c) || sign(c))
}

/// What stands between quotes, without the quotes. A quote that never closes
/// runs to the end.
#[must_use]
pub fn quotes(text: &str) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    // The closing quote we wait for, and where the content starts.
    let mut open: Option<(char, usize)> = None;
    let mut before = None;
    let mut letters = text.char_indices().peekable();
    while let Some((at, letter)) = letters.next() {
        let after = letters.peek().map(|(_, letter)| *letter);
        match open {
            Some((close, start)) => {
                // `'` is also an apostrophe, and `\"` does not close.
                let apostrophe = letter == '\'' && after.is_some_and(char::is_alphanumeric);
                if letter == close && before != Some('\\') && !apostrophe {
                    parts.push(start..at);
                    open = None;
                }
            }
            None => {
                let close = match letter {
                    '"' => Some('"'),
                    '“' => Some('”'),
                    '«' => Some('»'),
                    '‘' => Some('’'),
                    '\'' if before.is_none_or(|c| c.is_whitespace() || "([{=,:;".contains(c)) => {
                        Some('\'')
                    }
                    _ => None,
                };
                open = close.map(|close| (close, at + letter.len_utf8()));
            }
        }
        before = Some(letter);
    }
    if let Some((_, start)) = open {
        let end = text.trim_end().len();
        if start < end {
            parts.push(start..end);
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(&str, WordKind)> {
        words(text)
            .into_iter()
            .map(|word| (&text[word.range], word.kind))
            .collect()
    }

    const ARABIC: WordKind = WordKind::Counted(Script::Rtl);
    const ENGLISH: WordKind = WordKind::Counted(Script::Other);

    #[test]
    fn knows_code() {
        for text in [
            "src/a.ts",
            "README.md",
            "--force",
            "-m",
            "https://example.com/مقالات/الخادم?page=2",
            "`npm test`",
            "كيف-يعمل.md",
            "./src",
            "~/ملف",
            "/tmp/x",
            "C:\\Users",
            ".gitignore",
        ] {
            assert_eq!(kinds(text), [(text, WordKind::Code)]);
        }
    }

    #[test]
    fn knows_numbers() {
        for text in [
            "16K",
            "30%",
            "2026-12-28",
            "٣٢",
            "10:22",
            "1,250.5",
            "-5",
            "$20",
            "12ms",
        ] {
            assert_eq!(kinds(text), [(text, WordKind::Number)]);
        }
    }

    #[test]
    fn knows_markers_only_at_the_start() {
        for marker in ["●", "❯", "-", "1.", "*", "#", "##", "•", "2)", ">", "٣."] {
            assert_eq!(
                kinds(&format!("  {marker} نص")),
                [(marker, WordKind::Marker), ("نص", ARABIC)]
            );
        }
        assert_eq!(
            kinds("نص - نص"),
            [("نص", ARABIC), ("-", WordKind::Other), ("نص", ARABIC)]
        );
    }

    #[test]
    fn leaves_punctuation_out() {
        assert_eq!(
            kinds("(اقرأ README.md، ثم «التقرير»؟)"),
            [
                ("اقرأ", ARABIC),
                ("README.md", WordKind::Code),
                ("ثم", ARABIC),
                ("التقرير", ARABIC),
            ]
        );
    }

    #[test]
    fn words_of_every_language() {
        assert_eq!(
            kinds("שלום Hello كيف don't 📦"),
            [
                ("שלום", ARABIC),
                ("Hello", ENGLISH),
                ("كيف", ARABIC),
                ("don't", ENGLISH),
                ("📦", WordKind::Other),
            ]
        );
        assert_eq!(kinds("و/أو"), [("و/أو", ARABIC)]);
    }

    #[test]
    fn finds_quotes() {
        let inside = |text: &'static str| -> Vec<&str> {
            quotes(text).into_iter().map(|part| &text[part]).collect()
        };
        assert_eq!(inside("echo 'على Qt بلا' | wc"), ["على Qt بلا"]);
        assert_eq!(inside(r#"a = "الملف قديم", "x""#), ["الملف قديم", "x"]);
        assert_eq!(inside("قال «نعم» و“لا”"), ["نعم", "لا"]);
        assert_eq!(inside(r#"echo "مرحب"#), ["مرحب"]);
        assert_eq!(inside("I don't know, it's fine"), [""; 0]);
        assert_eq!(inside(r#"print("مرحبا")"#), ["مرحبا"]);
        assert_eq!(inside(r#"echo "a \" b" c"#), [r#"a \" b"#]);
    }

    #[test]
    fn says_which_words_are_quoted() {
        let quoted: Vec<bool> = words(r#"title = "الملف قديم""#)
            .iter()
            .map(|word| word.quoted)
            .collect();
        assert_eq!(quoted, [false, false, true, true]);
    }
}
