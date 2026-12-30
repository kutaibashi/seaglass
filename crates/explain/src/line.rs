//! Reads a line for a shell: its words, and how its commands are joined.

use std::ops::Range;

/// Whose signs a line is written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tongue {
    /// Bash, and shells like it.
    #[default]
    Bash,
    /// PowerShell.
    PowerShell,
}

impl Tongue {
    /// That of a shell, by the name of its program.
    #[must_use]
    pub fn of(program: &str) -> Self {
        let name = program.rsplit(['/', '\\']).next().unwrap_or_default();
        let name = name.to_ascii_lowercase();
        match name.strip_suffix(".exe").unwrap_or(&name) {
            "powershell" | "pwsh" => Self::PowerShell,
            _ => Self::Bash,
        }
    }

    /// Protects the sign after it.
    fn escape(self) -> char {
        match self {
            Self::Bash => '\\',
            Self::PowerShell => '`',
        }
    }
}

/// What stands between two commands, or before the name of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Join {
    /// `|`
    Pipe,
    /// `&&`
    And,
    /// `||`
    Or,
    /// `;`, a new line, or a bracket.
    Then,
    /// `&`
    Behind,
    /// `>`
    Into,
    /// `>>`
    Onto,
    /// `<`
    From,
    /// `2>` and the like.
    Errors,
}

impl Join {
    fn takes_a_file(self) -> bool {
        matches!(self, Self::Into | Self::Onto | Self::From | Self::Errors)
    }
}

/// One word of a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// Its bytes in the line, with its quotes.
    pub range: Range<usize>,
    /// What the shell makes of it, without quotes.
    pub text: String,
    /// The shell puts something else in its place, which can't be known here.
    pub computed: bool,
    /// It stands for several files, such as `*.txt`.
    pub pattern: bool,
}

/// One command of a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// Its words, the name of the command first.
    pub words: Vec<Word>,
    /// Where it writes and reads: the sign, its bytes, and the file.
    pub files: Vec<(Join, Range<usize>, Option<Word>)>,
    /// How it is joined to the next one.
    pub joined: Option<(Join, Range<usize>)>,
    /// How many round brackets open before it, and close after it.
    pub brackets: (usize, usize),
    /// How the next one follows, when brackets stand between the two as well.
    pub leads: Option<Join>,
}

/// A line, read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// Its commands.
    pub steps: Vec<Step>,
    /// The quote that is still open at its end.
    pub open: Option<char>,
}

/// Reads a line for Bash.
#[must_use]
pub fn read(line: &str) -> Line {
    read_in(line, Tongue::Bash)
}

/// Reads a line. In PowerShell, what stands in `{` and `}` counts as commands of
/// their own, and the names in `a, b` as two words.
#[must_use]
pub fn read_in(line: &str, tongue: Tongue) -> Line {
    let mut read = Line::default();
    let mut step = Step::default();
    let mut waiting: Option<(Join, Range<usize>)> = None;
    let mut opened = 0;
    let mut at = 0;
    while let Some(letter) = line[at..].chars().next() {
        let parts = tongue == Tongue::PowerShell && matches!(letter, ',' | '\r');
        if letter == ' ' || letter == '\t' || parts {
            at += 1;
            continue;
        }
        if letter == '#' {
            at = line[at..].find('\n').map_or(line.len(), |end| at + end);
            continue;
        }
        let calls = tongue == Tongue::PowerShell && letter == '&' && step.words.is_empty();
        if calls && !line[at..].starts_with("&&") {
            // It only says that a program's name follows.
            at += 1;
            continue;
        }
        if let Some((join, length)) = join_at(&line[at..], tongue) {
            let range = at..at + length;
            at += length;
            if let Some((join, range)) = waiting.take() {
                step.files.push((join, range, None));
            }
            let sign = line[range.clone()].to_owned();
            if join.takes_a_file() {
                waiting = Some((join, range));
            } else if step != Step::default() {
                step.leads = Some(join);
                step.joined = Some((join, range));
                step.brackets.0 = std::mem::take(&mut opened);
                read.steps.push(std::mem::take(&mut step));
            }
            if sign == "(" || sign == "{" {
                opened += 1;
            } else if sign == ")" || sign == "}" {
                // Nothing stands between the two of a function.
                if opened > 0 {
                    opened -= 1;
                } else if let Some(last) = read.steps.last_mut() {
                    last.brackets.1 += 1;
                }
            } else if let Some(last) = read.steps.last_mut()
                && step == Step::default()
                && last.brackets.1 > 0
                && opened == 0
                && !join.takes_a_file()
            {
                last.leads = Some(join);
            }
            continue;
        }
        let (word, open) = word_at(line, at, tongue);
        at = word.range.end;
        read.open = open;
        match waiting.take() {
            Some((join, range)) => step.files.push((join, range, Some(word))),
            None => step.words.push(word),
        }
    }
    if let Some((join, range)) = waiting {
        step.files.push((join, range, None));
    }
    if step != Step::default() {
        step.brackets.0 = opened;
        read.steps.push(step);
    }
    read
}

fn join_at(rest: &str, tongue: Tongue) -> Option<(Join, usize)> {
    const SIGNS: [(&str, Join); 16] = [
        ("&>>", Join::Onto),
        ("2>&1", Join::Then),
        ("&&", Join::And),
        ("||", Join::Or),
        ("&>", Join::Into),
        ("2>>", Join::Errors),
        ("2>", Join::Errors),
        (">>", Join::Onto),
        (">|", Join::Into),
        (">", Join::Into),
        ("<", Join::From),
        ("|", Join::Pipe),
        (";", Join::Then),
        ("&", Join::Behind),
        ("\n", Join::Then),
        ("(", Join::Then),
    ];
    if rest.starts_with(')') {
        return Some((Join::Then, 1));
    }
    if tongue == Tongue::PowerShell {
        if rest.starts_with(['{', '}']) {
            return Some((Join::Then, 1));
        }
        if rest.starts_with("*>&1") {
            return Some((Join::Then, 4));
        }
        for (sign, join) in [("*>>", Join::Onto), ("*>", Join::Into)] {
            if rest.starts_with(sign) {
                return Some((join, sign.len()));
            }
        }
    }
    let (sign, join) = SIGNS.iter().find(|(sign, _)| rest.starts_with(sign))?;
    Some((*join, sign.len()))
}

fn word_at(line: &str, start: usize, tongue: Tongue) -> (Word, Option<char>) {
    let mut word = Word {
        range: start..start,
        text: String::new(),
        computed: false,
        pattern: false,
    };
    let mut quote: Option<char> = None;
    let mut letters = line[start..].char_indices().peekable();
    let mut end = line.len();
    let power = tongue == Tongue::PowerShell;
    while let Some((at, letter)) = letters.next() {
        match (quote, letter) {
            // Two of them stand for one.
            (Some(open), _)
                if power
                    && letter == open
                    && letters.peek().is_some_and(|(_, next)| *next == open) =>
            {
                letters.next();
                word.text.push(letter);
            }
            (Some(open), _) if letter == open => quote = None,
            (Some('\''), _) => word.text.push(letter),
            _ if letter == tongue.escape() => {
                word.text.extend(letters.next().map(|(_, letter)| letter));
            }
            (None, '\'' | '"') => quote = Some(letter),
            (_, '$' | '`') => {
                word.computed = true;
                word.text.push(letter);
                // What stands in the brackets belongs to it, blanks and all.
                if letter == '$' && letters.peek().is_some_and(|(_, next)| *next == '(') {
                    let mut depth = 0;
                    for (_, letter) in letters.by_ref() {
                        word.text.push(letter);
                        depth += i32::from(letter == '(') - i32::from(letter == ')');
                        if depth == 0 {
                            break;
                        }
                    }
                }
            }
            (None, ' ' | '\t' | '\n' | '|' | '&' | ';' | '<' | '>' | '(' | ')') => {
                end = start + at;
                break;
            }
            (None, ',' | '{' | '}') if power => {
                end = start + at;
                break;
            }
            (None, '*' | '?' | '[') => {
                word.pattern = true;
                word.text.push(letter);
            }
            _ => word.text.push(letter),
        }
    }
    word.range.end = end;
    (word, quote)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<Vec<String>> {
        (read(line).steps.into_iter())
            .map(|step| step.words.into_iter().map(|word| word.text).collect())
            .collect()
    }

    #[test]
    fn words_are_what_the_shell_makes_of_them() {
        assert_eq!(
            words("rm -rf 'my files' a\\ b"),
            [["rm", "-rf", "my files", "a b"]]
        );
        assert_eq!(words("  ls   # what is here"), [["ls"]]);
        assert_eq!(words("echo \"a 'b'\"c"), [["echo", "a 'b'c"]]);
        assert_eq!(words(""), Vec::<Vec<String>>::new());
    }

    #[test]
    fn powershell_has_signs_of_its_own() {
        let words = |line: &str| -> Vec<Vec<String>> {
            (read_in(line, Tongue::PowerShell).steps.into_iter())
                .map(|step| step.words.into_iter().map(|word| word.text).collect())
                .collect()
        };
        assert_eq!(
            words(r"del 'C:\My files\it''s', D:\b` c -Force"),
            [["del", r"C:\My files\it's", r"D:\b c", "-Force"]]
        );
        assert_eq!(
            words("ls | % { ri $_ } ; & 'C:\\a b.exe' x"),
            [
                vec!["ls"],
                vec!["%"],
                vec!["ri", "$_"],
                vec!["C:\\a b.exe", "x"]
            ]
        );
        assert_eq!(words("a && b"), [["a"], ["b"]]);
        let read = read_in("dir *> a.txt", Tongue::PowerShell);
        assert_eq!(read.steps[0].files[0].0, Join::Into);
        assert_eq!(read_in("echo 'a", Tongue::PowerShell).open, Some('\''));
        assert_eq!(read_in("echo C:\\", Tongue::PowerShell).open, None);
        for (program, tongue) in [
            (
                r"C:\Program Files\PowerShell\7\pwsh.exe",
                Tongue::PowerShell,
            ),
            ("PowerShell.exe", Tongue::PowerShell),
            (r"C:\Git\bin\bash.exe", Tongue::Bash),
            ("/usr/bin/pwsh", Tongue::PowerShell),
            ("zsh", Tongue::Bash),
        ] {
            assert_eq!(Tongue::of(program), tongue, "{program}");
        }
    }

    #[test]
    fn commands_are_parted_where_they_are_joined() {
        assert_eq!(
            words("cd /tmp && ls | wc -l; date"),
            [
                vec!["cd", "/tmp"],
                vec!["ls"],
                vec!["wc", "-l"],
                vec!["date"]
            ]
        );
        let joins: Vec<_> = (read("a && b | c ; d").steps.iter())
            .filter_map(|step| step.joined.as_ref().map(|(join, _)| *join))
            .collect();
        assert_eq!(joins, [Join::And, Join::Pipe, Join::Then]);
        assert_eq!(words("(cd a && ls)"), [vec!["cd", "a"], vec!["ls"]]);
    }

    #[test]
    fn brackets_are_counted() {
        let brackets = |line: &str| -> Vec<_> {
            (read(line).steps.iter())
                .map(|step| step.brackets)
                .collect()
        };
        assert_eq!(brackets("(cd a && ls); b"), [(1, 0), (0, 1), (0, 0)]);
        assert_eq!(brackets("a && ((b) | c)"), [(0, 0), (2, 1), (0, 1)]);
        assert_eq!(brackets("f() { a; }")[1], (0, 0));
        assert_eq!(read("(a) | b").steps[0].leads, Some(Join::Pipe));
        assert_eq!(read("(a) && (b); c").steps[1].leads, Some(Join::Then));
    }

    #[test]
    fn files_that_are_written_are_known() {
        let line = read("echo hi > notes.txt 2>> errors.log");
        let files: Vec<_> = (line.steps[0].files.iter())
            .map(|(join, _, file)| (*join, file.as_ref().map(|word| word.text.as_str())))
            .collect();
        assert_eq!(
            files,
            [
                (Join::Into, Some("notes.txt")),
                (Join::Errors, Some("errors.log"))
            ]
        );
        assert_eq!(read("echo hi >").steps[0].files[0].2, None);
    }

    #[test]
    fn what_cannot_be_known_is_said_so() {
        let line = read("rm $(ls -a) \"$HOME/x\" *.txt '*'");
        let told: Vec<_> = (line.steps[0].words.iter().skip(1))
            .map(|word| (word.computed, word.pattern))
            .collect();
        assert_eq!(
            told,
            [(true, false), (true, false), (false, true), (false, false)]
        );
        assert_eq!(line.steps.len(), 1);
    }

    #[test]
    fn an_open_quote_is_noticed() {
        assert_eq!(read("echo 'it").open, Some('\''));
        assert_eq!(read("echo \"it's").open, Some('"'));
        assert_eq!(read("echo 'it' b").open, None);
    }

    #[test]
    fn the_places_of_words_are_in_the_line() {
        let line = "grep 'مرحبا بك' ملف.txt";
        let told: Vec<_> = (read(line).steps[0].words.iter())
            .map(|word| line[word.range.clone()].to_owned())
            .collect();
        assert_eq!(told, ["grep", "'مرحبا بك'", "ملف.txt"]);
    }
}
