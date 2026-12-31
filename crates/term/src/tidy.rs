//! A text of an AI as it was meant, without what only its place on the screen
//! asks for: the margin, the ends of lines and the frames of tables.

/// Marks that Claude Code sets before what it says, does and was told. The text
/// goes on below, beside them.
const MARKS: [&str; 5] = ["● ", "⏺ ", "❯ ", "  ⎿  ", "⎿  "];

/// Where a line ends that had no more room, it may be so many cells short. Not every
/// program goes up to the edge.
const SPARE: usize = 2;

/// Tidies what is selected of an AI, which wrote for so many columns. The first line
/// begins at `begin`.
#[must_use]
pub fn tidy(text: &str, columns: usize, begin: usize) -> String {
    let mut lines: Vec<String> = text.split('\n').map(without_mark).collect();
    if begin > 0 {
        // What stands before it was not selected.
        let first = text.split('\n').next().unwrap_or_default();
        lines[0] = format!("{}{first}", " ".repeat(begin));
    }
    let margin = lines.iter().enumerate();
    let margin = margin
        .filter(|(at, line)| !line.trim().is_empty() && (*at > 0 || begin == 0))
        .map(|(_, line)| indent(line))
        .min();
    let margin = margin.unwrap_or(begin);
    // The width without the margin.
    let room = columns.saturating_sub(margin);
    let lines: Vec<&str> = lines
        .iter()
        .map(|line| line[margin.min(indent(line))..].trim_end())
        .collect();
    let text = tables(&joined(&lines, room));
    let text = text.trim_end();
    if begin > margin {
        text.trim_start().to_owned()
    } else {
        text.trim_start_matches('\n').to_owned()
    }
}

/// Tables that are drawn with lines become rows with a tab between their cells, as
/// spreadsheets take them. All else stays as it is.
#[must_use]
pub fn tables(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut all = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let long = lines[at..].iter().take_while(|line| is_of_table(line));
        let long = long.count();
        if let Some(rows) = rows_of(&lines[at..at + long]) {
            all.extend(rows);
        } else {
            let as_it_is = &lines[at..at + long.max(1)];
            all.extend(as_it_is.iter().map(|&line| line.to_owned()));
        }
        at += long.max(1);
    }
    all.join("\n")
}

fn without_mark(line: &str) -> String {
    for mark in MARKS {
        if let Some(rest) = line.strip_prefix(mark) {
            return format!("{}{rest}", " ".repeat(mark.chars().count()));
        }
    }
    line.to_owned()
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Joins the lines that ended only because there was no more room.
fn joined(lines: &[&str], room: usize) -> String {
    let mut all = String::new();
    // Where the text of the paragraph begins. It goes on there, too.
    let mut hang = 0;
    let mut before: Option<&str> = None;
    for line in lines {
        let glue = before.and_then(|before| {
            let goes_on = !line.is_empty() && indent(line) == hang && !begins_anew(line);
            goes_on.then(|| glue(before, line.trim_start(), room, hang))?
        });
        match glue {
            Some(glue) => {
                all.push_str(glue);
                all.push_str(line.trim_start());
            }
            None => {
                if before.is_some() {
                    all.push('\n');
                }
                all.push_str(line);
                hang = indent(line) + item(line.trim_start());
            }
        }
        before = Some(line);
    }
    all
}

/// What was between two lines, if they were one.
fn glue(line: &str, next: &str, room: usize, hang: usize) -> Option<&'static str> {
    let long = width(line);
    if long > room {
        return None;
    }
    let first = next.split(' ').next().unwrap_or_default();
    let last = line.rsplit(' ').next().unwrap_or_default();
    // A word that is longer than a line is cut, wherever that is.
    if long == room && width(last) + width(first) > room.saturating_sub(hang) {
        return Some("");
    }
    let had_no_room = long + 1 + width(first) + SPARE > room;
    (had_no_room && is_prose(line)).then_some(" ")
}

/// How far the text of a list's item is from its sign. Nothing for other lines.
fn item(line: &str) -> usize {
    let sign = line.split(' ').next().unwrap_or_default();
    let number = sign.strip_suffix(['.', ')']);
    let is_number = number.is_some_and(|number| {
        (1..=3).contains(&number.len()) && number.bytes().all(|sign| sign.is_ascii_digit())
    });
    if !is_number
        && !matches!(
            sign,
            "-" | "*" | "•" | "◦" | "▪" | "☐" | "☒" | "✔" | "◻" | "◼"
        )
    {
        return 0;
    }
    let rest = &line[sign.len()..];
    sign.chars().count() + indent(rest)
}

/// Whether a line is never the rest of the one above it.
fn begins_anew(line: &str) -> bool {
    let line = line.trim_start();
    item(line) > 0 || line.starts_with(['#', '>', '▎', '$', '}', ']']) || is_of_table(line)
}

/// Whether it reads like a sentence. Code can be as long as a line, too, and must
/// keep its lines.
fn is_prose(line: &str) -> bool {
    if line.trim_start().starts_with(['#', '$', '/']) || line.ends_with(['{', '(', '[', '\\', '='])
    {
        return false;
    }
    let mut words = 0;
    let mut plain = 0;
    let mut has_options = false;
    for word in line.split_whitespace() {
        let option = word.trim_start_matches('-');
        has_options |= option.len() < word.len() && option.starts_with(char::is_alphabetic);
        let word = word.trim_matches(|sign: char| {
            sign.is_ascii_punctuation() && !"=(){}[]<>;$|&\\".contains(sign)
                || "،؛؟«»“”‘’…–—()".contains(sign)
        });
        words += 1;
        let is_word = |letter: char| letter.is_alphanumeric() || "'’-".contains(letter);
        plain += usize::from(
            word.chars()
                .all(|letter| is_word(letter) || width_of(letter) == 0),
        );
    }
    // A sentence can name an option, but a command has little else.
    plain * 10 >= words * 7 && (!has_options || plain >= 8)
}

/// Lines and corners of frames.
fn is_line(sign: char) -> bool {
    ('\u{2500}'..='\u{257F}').contains(&sign)
}

fn is_rule(line: &str) -> bool {
    let line = line.trim();
    line.chars().count() > 2 && line.chars().all(is_line) && !line.starts_with('│')
}

fn is_of_table(line: &str) -> bool {
    let line = line.trim();
    is_rule(line) || line.matches('│').count() > 1 && (line.starts_with('│') || line.ends_with('│'))
}

/// The rows of a table. `None` for a frame around something else.
fn rows_of(lines: &[&str]) -> Option<Vec<String>> {
    let rules = lines.iter().filter(|line| is_rule(line)).count();
    let whole = lines
        .iter()
        .map(|line| line.trim())
        .filter(|line| !is_rule(line) && line.starts_with('│') && line.ends_with('│'));
    let columns = whole.map(|line| line.matches('│').count() - 1).max()?;
    if columns < 2 || rules == 0 {
        return None;
    }
    let mut rows = Vec::new();
    for group in lines.split(|line| is_rule(line)) {
        let cells: Vec<Vec<&str>> = group.iter().map(|line| cells(line, columns)).collect();
        // Without lines between its rows, each line is one. Otherwise a long cell has
        // several, and the others are empty beside it.
        let each = rules <= 3 && cells.iter().all(|cells| !cells[0].is_empty());
        if each {
            rows.extend(cells.iter().map(|cells| cells.join("\t")));
        } else if !cells.is_empty() {
            let cell = |at: usize| {
                let parts = cells.iter().map(|cells| cells[at]);
                let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
                parts.join(" ")
            };
            rows.push((0..columns).map(cell).collect::<Vec<_>>().join("\t"));
        }
    }
    Some(rows)
}

/// The cells of one line. One that was selected from its middle on has fewer.
fn cells(line: &str, columns: usize) -> Vec<&str> {
    let line = line.trim();
    let from_the_middle = !line.starts_with('│');
    let line = line.strip_prefix('│').unwrap_or(line);
    let line = line.strip_suffix('│').unwrap_or(line);
    let mut cells: Vec<&str> = line.split('│').map(str::trim).collect();
    while cells.len() < columns {
        cells.insert(if from_the_middle { 0 } else { cells.len() }, "");
    }
    cells.truncate(columns);
    cells
}

fn width(text: &str) -> usize {
    text.chars().map(width_of).sum()
}

/// How many cells a letter takes.
fn width_of(letter: char) -> usize {
    match u32::from(letter) {
        // Signs over and under other letters, and those that only say how to read.
        0x0300..=0x036F
        | 0x0610..=0x061C
        | 0x064B..=0x065F
        | 0x0670
        | 0x06D6..=0x06DC
        | 0x06DF..=0x06E8
        | 0x06EA..=0x06ED
        | 0x200B..=0x200F
        | 0x202A..=0x202E
        | 0x2060..=0x2069
        | 0xFE00..=0xFE0F => 0,
        // Letters of East Asia, and pictures.
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFF00..=0xFF60
        | 0x1F300..=0x1F64F
        | 0x1F680..=0x1F6FF
        | 0x1F900..=0x1FAFF
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Claude Code 2.1.358 wrote in 90 columns.
    const REPLY: &str = include_str!("../tests/claude-reply.txt");

    #[test]
    fn a_reply_of_claude_is_copied_as_it_was_meant() {
        let wanted = include_str!("../tests/claude-reply-tidy.txt");
        assert_eq!(tidy(REPLY, 90, 0), wanted.trim_end());
        // It doesn't change twice.
        assert_eq!(tidy(wanted.trim_end(), 90, 0), wanted.trim_end());
    }

    #[test]
    fn a_part_of_a_reply_has_no_margin_either() {
        let part =
            "Tides rise and fall because of the\n  Moon, which is near.\n\n  They come twice.";
        assert_eq!(
            tidy(part, 37, 2),
            "Tides rise and fall because of the Moon, which is near.\n\nThey come twice."
        );
        assert_eq!(tidy("near the Moon  ", 40, 17), "near the Moon");
        assert_eq!(tidy("● Done.", 40, 0), "Done.");
        assert_eq!(tidy("  ⎿  one\n     two", 40, 0), "one\ntwo");
        assert_eq!(tidy("❯ fix it\n  please", 40, 0), "fix it\nplease");
        assert_eq!(tidy("", 40, 0), "");
        assert_eq!(tidy("\n\n", 40, 0), "");
    }

    #[test]
    fn code_keeps_its_lines_and_its_steps() {
        for code in [
            "if ready:\n    go()\nelse:\n    wait()",
            "const all = await load(address, {\nmethod: 'POST'\n});",
            "npm install --save-dev one-package\nnpm run build",
            "├── src\n│   ├── main.rs\n│   └── lib.rs\n└── tests",
            "# A long remark about this thing here\nrun it",
        ] {
            let shown = format!("  {}", code.replace('\n', "\n  "));
            for columns in [30, 36, 40, 80] {
                assert_eq!(tidy(&shown, columns, 0), code, "{columns}");
            }
        }
    }

    #[test]
    fn a_long_address_is_whole_again() {
        let shown = "  See https://example.org/a/very/long\n  /address/of/a/page for more.";
        assert_eq!(
            tidy(shown, 37, 0),
            "See https://example.org/a/very/long/address/of/a/page for more."
        );
    }

    #[test]
    fn arabic_is_measured_without_its_signs() {
        let shown = "  المدُّ والجزرُ ظاهرةٌ\n  طبيعيّةٌ.";
        assert_eq!(tidy(shown, 22, 0), "المدُّ والجزرُ ظاهرةٌ طبيعيّةٌ.");
        assert_eq!(tidy(shown, 60, 0), "المدُّ والجزرُ ظاهرةٌ\nطبيعيّةٌ.");
    }

    #[test]
    fn tables_go_into_a_spreadsheet() {
        let table = "before\n┌───┬─────┐\n│ a │ b   │\n├───┼─────┤\n│ 1 │ two │\n│   │ 2   │\n└───┴─────┘\nafter";
        assert_eq!(tables(table), "before\na\tb\n1\ttwo 2\nafter");
        // Without lines between its rows.
        let table = "┌───┬───┐\n│ a │ b │\n├───┼───┤\n│ 1 │ 2 │\n│ 3 │   │\n└───┴───┘";
        assert_eq!(tables(table), "a\tb\n1\t2\n3\t");
        // Selected from the middle of a row on.
        assert_eq!(tables("b │\n├───┼───┤\n│ 1 │ 2 │"), "b │\n1\t2");
        for other in [
            "╭──────╮\n│ note │\n╰──────╯",
            "├── src\n│   │   └── a\n└── b",
            "────────",
            "a | b",
        ] {
            assert_eq!(tables(other), other);
        }
    }
}
