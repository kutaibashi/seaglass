//! Tells the parts of a line of code from each other, well enough to colour
//! them. It knows no grammar, so whatever it isn't sure about stays plain.

use std::ops::Range;

use crate::{Line, Mark};

/// What a part of a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    /// A word of the language itself, or the name of a tag.
    Word,
    /// Something between quotes.
    Text,
    Number,
    Comment,
}

struct Language {
    /// How its files end, or their whole names.
    files: &'static [&'static str],
    /// What begins a comment to the end of the line.
    comments: &'static [&'static str],
    /// What begins and ends a longer one.
    long_comment: Option<(&'static str, &'static str)>,
    quotes: &'static [char],
    /// Quotes with more than one line between them.
    long_quotes: &'static [&'static str],
    words: &'static [&'static str],
    /// It is made of tags.
    tags: bool,
}

const C_COMMENT: Option<(&str, &str)> = Some(("/*", "*/"));

const LANGUAGES: &[Language] = &[
    Language {
        files: &["rs"],
        comments: &["//"],
        long_comment: C_COMMENT,
        quotes: &['"'],
        long_quotes: &[],
        words: &[
            "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
            "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
            "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super",
            "trait", "true", "type", "unsafe", "use", "where", "while",
        ],
        tags: false,
    },
    Language {
        files: &["js", "mjs", "cjs", "jsx", "ts", "mts", "tsx", "qml"],
        comments: &["//"],
        long_comment: C_COMMENT,
        quotes: &['"', '\''],
        long_quotes: &["`"],
        words: &[
            "as",
            "async",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "default",
            "delete",
            "do",
            "else",
            "enum",
            "export",
            "extends",
            "false",
            "finally",
            "for",
            "from",
            "function",
            "if",
            "implements",
            "import",
            "in",
            "instanceof",
            "interface",
            "let",
            "new",
            "null",
            "of",
            "property",
            "readonly",
            "required",
            "return",
            "signal",
            "static",
            "super",
            "switch",
            "this",
            "throw",
            "true",
            "try",
            "type",
            "typeof",
            "undefined",
            "var",
            "void",
            "while",
            "yield",
        ],
        tags: false,
    },
    Language {
        files: &["py", "pyi"],
        comments: &["#"],
        long_comment: None,
        quotes: &['"', '\''],
        long_quotes: &["\"\"\"", "'''"],
        words: &[
            "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
            "elif", "else", "except", "False", "finally", "for", "from", "global", "if", "import",
            "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return",
            "self", "True", "try", "while", "with", "yield",
        ],
        tags: false,
    },
    Language {
        files: &["sh", "bash", "zsh", "bashrc", "profile"],
        comments: &["#"],
        long_comment: None,
        quotes: &['"', '\''],
        long_quotes: &[],
        words: &[
            "case", "do", "done", "elif", "else", "esac", "export", "fi", "for", "function", "if",
            "in", "local", "return", "then", "until", "while",
        ],
        tags: false,
    },
    Language {
        files: &["php"],
        comments: &["//", "#"],
        long_comment: C_COMMENT,
        quotes: &['"', '\''],
        long_quotes: &[],
        words: &[
            "abstract",
            "array",
            "as",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "declare",
            "default",
            "do",
            "echo",
            "else",
            "elseif",
            "endforeach",
            "endif",
            "extends",
            "false",
            "final",
            "finally",
            "fn",
            "for",
            "foreach",
            "function",
            "if",
            "implements",
            "interface",
            "match",
            "namespace",
            "new",
            "null",
            "private",
            "protected",
            "public",
            "readonly",
            "require",
            "require_once",
            "return",
            "static",
            "switch",
            "throw",
            "trait",
            "true",
            "try",
            "use",
            "while",
        ],
        tags: false,
    },
    Language {
        files: &[
            "c", "h", "cc", "cpp", "cxx", "hpp", "hh", "java", "cs", "kt", "go", "swift", "dart",
        ],
        comments: &["//"],
        long_comment: C_COMMENT,
        quotes: &['"', '\''],
        long_quotes: &[],
        words: &[
            "auto",
            "bool",
            "break",
            "case",
            "catch",
            "char",
            "class",
            "const",
            "constexpr",
            "continue",
            "default",
            "defer",
            "delete",
            "do",
            "double",
            "else",
            "enum",
            "explicit",
            "extends",
            "false",
            "final",
            "float",
            "for",
            "fun",
            "func",
            "if",
            "import",
            "inline",
            "int",
            "interface",
            "let",
            "long",
            "namespace",
            "new",
            "nil",
            "noexcept",
            "null",
            "nullptr",
            "override",
            "package",
            "private",
            "protected",
            "public",
            "return",
            "short",
            "static",
            "struct",
            "switch",
            "template",
            "this",
            "throw",
            "true",
            "try",
            "typename",
            "unsigned",
            "using",
            "val",
            "var",
            "virtual",
            "void",
            "while",
        ],
        tags: false,
    },
    Language {
        files: &["css", "scss", "less"],
        comments: &[],
        long_comment: C_COMMENT,
        quotes: &['"', '\''],
        long_quotes: &[],
        words: &[],
        tags: false,
    },
    Language {
        files: &["json", "jsonc", "webmanifest"],
        comments: &["//"],
        long_comment: C_COMMENT,
        quotes: &['"'],
        long_quotes: &[],
        words: &["false", "null", "true"],
        tags: false,
    },
    Language {
        files: &[
            "toml",
            "yml",
            "yaml",
            "ini",
            "conf",
            "env",
            "cmake",
            "CMakeLists.txt",
            "Makefile",
            "Dockerfile",
            "gitignore",
            "rb",
            "pl",
            "r",
        ],
        comments: &["#"],
        long_comment: None,
        quotes: &['"', '\''],
        long_quotes: &[],
        words: &["false", "null", "true"],
        tags: false,
    },
    Language {
        files: &["sql", "lua"],
        comments: &["--"],
        long_comment: None,
        quotes: &['"', '\''],
        long_quotes: &[],
        words: &[],
        tags: false,
    },
    Language {
        files: &["html", "htm", "xml", "svg", "astro", "vue", "svelte", "qrc"],
        comments: &[],
        long_comment: Some(("<!--", "-->")),
        quotes: &['"', '\''],
        long_quotes: &[],
        words: &[],
        tags: true,
    },
];

/// What a line left open.
#[derive(Clone, Copy)]
enum Open {
    Comment(&'static str),
    Text(&'static str),
}

/// Reads the lines of a file one after the other.
pub struct Reader {
    language: Option<&'static Language>,
    open: Option<Open>,
    /// Where a long text begins and where it ends can't be told apart here.
    no_long_texts: bool,
}

impl Reader {
    /// For a file with this path.
    #[must_use]
    pub fn of(path: &str) -> Self {
        let name = path.rsplit('/').next().unwrap_or(path);
        let ending = name.rsplit_once('.').map(|(_, ending)| ending);
        let is = |wanted: &str| LANGUAGES.iter().find(|one| one.files.contains(&wanted));
        Self {
            language: is(name).or_else(|| ending.and_then(is)),
            open: None,
            no_long_texts: false,
        }
    }

    /// The parts of the next line that are not plain, in bytes.
    pub fn read(&mut self, line: &str) -> Vec<(Range<usize>, Token)> {
        let Some(language) = self.language else {
            return Vec::new();
        };
        let mut parts = Vec::new();
        let mut at = 0;
        if let Some(open) = self.open.take() {
            at = self.go_on(open, line);
            let token = match open {
                Open::Comment(_) => Token::Comment,
                Open::Text(_) => Token::Text,
            };
            if at > 0 {
                parts.push((0..at, token));
            }
        }
        while let Some((before, rest)) = line
            .split_at_checked(at)
            .filter(|(_, rest)| !rest.is_empty())
        {
            let (length, token) = self.next(language, before, rest);
            // It always goes on.
            let length = length.max(1);
            if let Some(token) = token {
                parts.push((at..at + length, token));
            }
            at += length;
        }
        parts
    }

    /// How much of a text belongs to what is open. It stays open if that is all.
    fn go_on(&mut self, open: Open, text: &str) -> usize {
        let end = match open {
            Open::Comment(end) => text.find(end).map(|at| at + end.len()),
            Open::Text(end) => closed(text, end),
        };
        end.unwrap_or_else(|| {
            self.open = Some(open);
            text.len()
        })
    }

    /// How long the next part is, and what.
    fn next(&mut self, language: &Language, before: &str, rest: &str) -> (usize, Option<Token>) {
        if let Some((begin, end)) = language.long_comment
            && let Some(inside) = rest.strip_prefix(begin)
        {
            let length = begin.len() + self.go_on(Open::Comment(end), inside);
            return (length, Some(Token::Comment));
        }
        let begins = |sign: &&&str| {
            rest.starts_with(**sign)
                && (**sign != "#" || before.is_empty() || before.ends_with(char::is_whitespace))
        };
        if language.comments.iter().find(begins).is_some() {
            return (rest.len(), Some(Token::Comment));
        }
        for quote in language.long_quotes {
            if let Some(inside) = rest.strip_prefix(quote) {
                if self.no_long_texts {
                    return (quote.len(), None);
                }
                let length = quote.len() + self.go_on(Open::Text(quote), inside);
                return (length, Some(Token::Text));
            }
        }
        let mut letters = rest.chars();
        let Some(first) = letters.next() else {
            return (rest.len(), None);
        };
        if first == '\\' {
            return (1 + letters.next().map_or(0, char::len_utf8), None);
        }
        if language.quotes.contains(&first) && (!language.tags || before.ends_with('=')) {
            let inside = rest.get(first.len_utf8()..).unwrap_or_default();
            let mut quote = [0; 4];
            let length = closed(inside, first.encode_utf8(&mut quote));
            return length.map_or((first.len_utf8(), None), |length| {
                (first.len_utf8() + length, Some(Token::Text))
            });
        }
        let begins_tag = language.tags && (before.ends_with('<') || before.ends_with("</"));
        let goes_on = |c: char| c.is_alphanumeric() || c == '_' || (begins_tag && c == '-');
        let word = rest.split(|c| !goes_on(c)).next().unwrap_or_default();
        if word.is_empty() {
            return (first.len_utf8(), None);
        }
        let token = if begins_tag || language.words.contains(&word) {
            Some(Token::Word)
        } else if first.is_ascii_digit() && !language.tags {
            Some(Token::Number)
        } else {
            None
        };
        (word.len(), token)
    }
}

/// Where a text ends that this quote closes, unless a backslash is before it.
fn closed(text: &str, quote: &str) -> Option<usize> {
    let mut escaped = false;
    for (at, letter) in text.char_indices() {
        if !escaped && text.get(at..)?.starts_with(quote) {
            return Some(at + quote.len());
        }
        escaped = letter == '\\' && !escaped;
    }
    None
}

/// The parts that are not plain in each line of a group, in bytes. The file had
/// one path before, and has another or the same one now.
#[must_use]
pub fn tokens(part: &[Line], before: &str, now: &str) -> Vec<Vec<(Range<usize>, Token)>> {
    let mut found = vec![Vec::new(); part.len()];
    for (path, other) in [(before, Mark::Added), (now, Mark::Removed)] {
        let side = || part.iter().filter(|line| line.mark != other);
        let mut reader = Reader::of(path);
        let mut read: Vec<_> = side().map(|line| reader.read(&line.text)).collect();
        // Either it goes on below, or it began above and all of this is wrong.
        if matches!(reader.open, Some(Open::Text(_))) {
            reader = Reader {
                no_long_texts: true,
                ..Reader::of(path)
            };
            read = side().map(|line| reader.read(&line.text)).collect();
        }
        let places = (part.iter().zip(&mut found)).filter(|(line, _)| line.mark != other);
        for ((_, place), tokens) in places.zip(read) {
            *place = tokens;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read<'a>(reader: &mut Reader, line: &'a str) -> Vec<(&'a str, Token)> {
        (reader.read(line).into_iter())
            .map(|(part, token)| (&line[part], token))
            .collect()
    }

    fn of<'a>(path: &str, line: &'a str) -> Vec<(&'a str, Token)> {
        read(&mut Reader::of(path), line)
    }

    #[test]
    fn words_texts_numbers_and_comments_are_told() {
        assert_eq!(
            of(
                "src/main.rs",
                r#"let name = format("a \" b", 0x1F, x2); // مرحبا"#
            ),
            [
                ("let", Token::Word),
                (r#""a \" b""#, Token::Text),
                ("0x1F", Token::Number),
                ("// مرحبا", Token::Comment),
            ]
        );
        assert_eq!(
            of("a.ts", "const url = 'https://a.b'; return letter"),
            [
                ("const", Token::Word),
                ("'https://a.b'", Token::Text),
                ("return", Token::Word),
            ]
        );
    }

    #[test]
    fn what_a_line_leaves_open_goes_on_in_the_next_one() {
        let mut reader = Reader::of("a.js");
        assert_eq!(read(&mut reader, "a /* one"), [("/* one", Token::Comment)]);
        assert_eq!(read(&mut reader, "let two"), [("let two", Token::Comment)]);
        assert_eq!(
            read(&mut reader, "*/ let `x"),
            [
                ("*/", Token::Comment),
                ("let", Token::Word),
                ("`x", Token::Text)
            ]
        );
        assert_eq!(
            read(&mut reader, "y` 7"),
            [("y`", Token::Text), ("7", Token::Number)]
        );
        let mut reader = Reader::of("a.py");
        assert_eq!(
            read(&mut reader, "\"\"\"Says"),
            [("\"\"\"Says", Token::Text)]
        );
        assert_eq!(read(&mut reader, "it.\"\"\""), [("it.\"\"\"", Token::Text)]);
        assert_eq!(read(&mut reader, "pass"), [("pass", Token::Word)]);
    }

    #[test]
    fn a_page_has_names_of_tags_and_values() {
        assert_eq!(
            of(
                "Body.astro",
                r#"<code dir="ltr">it's 5 o'clock, class</code>"#
            ),
            [
                ("code", Token::Word),
                (r#""ltr""#, Token::Text),
                ("code", Token::Word)
            ]
        );
        assert_eq!(
            of("a.html", "<!-- x --> y"),
            [("<!-- x -->", Token::Comment)]
        );
    }

    #[test]
    fn what_is_not_sure_stays_plain() {
        // A lifetime, a lone quote, a sign that begins no comment here.
        assert_eq!(of("a.rs", "&'a str"), []);
        assert_eq!(of("a.py", "don't"), []);
        assert_eq!(of("a.sh", "echo $# a#b"), []);
        assert_eq!(of("a.sh", "echo # it"), [("# it", Token::Comment)]);
        // Files that are no code, or that nobody knows.
        assert_eq!(of("README.md", "let it be 5"), []);
        assert_eq!(of("notes", "return 5"), []);
        assert_eq!(of("app/CMakeLists.txt", "# x"), [("# x", Token::Comment)]);
        // What a backslash takes its meaning from.
        assert_eq!(of("a.sh", r"echo \# x \' y 'z'"), [("'z'", Token::Text)]);
    }

    fn told(part: &[(Mark, &str)], before: &str, now: &str) -> Vec<Vec<(String, Token)>> {
        let lines: Vec<Line> = (part.iter())
            .map(|(mark, text)| Line {
                mark: *mark,
                number: 1,
                text: (*text).into(),
            })
            .collect();
        (lines.iter().zip(tokens(&lines, before, now)))
            .map(|(line, found)| {
                (found.into_iter())
                    .map(|(part, token)| (line.text[part].into(), token))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn what_was_and_what_is_are_read_apart() {
        let part = [
            (Mark::Same, "let a"),
            (Mark::Removed, "/* gone"),
            (Mark::Added, "let b"),
            (Mark::Same, "let c"),
        ];
        let word = || vec![("let".to_owned(), Token::Word)];
        let gone = || vec![("/* gone".to_owned(), Token::Comment)];
        assert_eq!(
            told(&part, "a.rs", "a.rs"),
            [word(), gone(), word(), word()]
        );
        // It had a name before that says nothing.
        assert_eq!(told(&part, "a", "a.rs"), [word(), vec![], word(), word()]);
    }

    #[test]
    fn a_long_text_that_began_above_does_not_turn_the_code_around() {
        let part = [
            (Mark::Same, "    It ends here."),
            (Mark::Same, "    \"\"\""),
            (Mark::Added, "    return 'x'"),
        ];
        assert_eq!(
            told(&part, "a.py", "a.py"),
            [
                vec![],
                vec![],
                vec![
                    ("return".to_owned(), Token::Word),
                    ("'x'".to_owned(), Token::Text)
                ]
            ]
        );
    }
}
