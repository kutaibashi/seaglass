//! Reads what `git diff` says.

use crate::{Change, Kind, Line, MOST_FILES, Mark};

/// So many columns to the next stop.
const TAB: usize = 4;

/// Whether bytes are no text, by the rule of Git.
pub(crate) fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8000).any(|byte| *byte == 0)
}

/// A line, so that nothing in it hides or turns around what stands there.
pub(crate) fn line(mark: Mark, number: u32, bytes: &[u8]) -> Line {
    let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    let mut text = String::with_capacity(bytes.len());
    let mut column = 0;
    for letter in String::from_utf8_lossy(bytes).chars() {
        match letter {
            '\t' => {
                let blanks = TAB - column % TAB;
                text.extend(std::iter::repeat_n(' ', blanks));
                column += blanks;
                continue;
            }
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => text.push('\u{fffd}'),
            letter if letter.is_control() => text.push('\u{fffd}'),
            letter => text.push(letter),
        }
        column += 1;
    }
    Line { mark, number, text }
}

/// Reads the answer to `--raw --numstat -z`: first what happened to each file,
/// then its numbers.
pub(crate) fn files(list: &[u8]) -> Option<Vec<Change>> {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let mut words = list.split(|byte| *byte == 0).peekable();
    let mut files: Vec<Change> = Vec::new();
    while let Some(facts) = words.next_if(|word| word.starts_with(b":")) {
        let what = *facts.rsplit(|byte| *byte == b' ').next()?.first()?;
        let first = text(words.next()?);
        let (before, path) = match what {
            b'R' | b'C' => (Some(first), text(words.next()?)),
            _ => (None, first),
        };
        if path.is_empty() {
            return None;
        }
        // One in a conflict is named twice. Of too many, one more is enough.
        if files.last().is_some_and(|file| file.path == path) || files.len() > MOST_FILES {
            continue;
        }
        files.push(Change {
            path,
            before,
            kind: match what {
                b'A' | b'C' => Kind::New,
                b'D' => Kind::Gone,
                b'R' => Kind::Renamed,
                _ => Kind::Changed,
            },
            added: 0,
            removed: 0,
            binary: false,
            parts: Vec::new(),
            cut: false,
        });
    }
    while let Some(numbers) = words.next().filter(|word| !word.is_empty()) {
        let mut parts = numbers.splitn(3, |byte| *byte == b'\t');
        let (added, removed) = (parts.next()?, parts.next()?);
        let path = match parts.next()? {
            // Both names of a renamed one stand behind it.
            b"" => {
                words.next()?;
                text(words.next()?)
            }
            path => text(path),
        };
        if let Some(file) = files.iter_mut().find(|file| file.path == path) {
            let number = |bytes| std::str::from_utf8(bytes).ok()?.parse().ok();
            file.binary = added == b"-";
            file.added = number(added).unwrap_or(0);
            file.removed = number(removed).unwrap_or(0);
        }
    }
    Some(files)
}

/// Puts the lines of a patch into their files.
pub(crate) fn fill(files: &mut [Change], patch: &[u8], whole: bool) {
    let mut lines = patch.split(|byte| *byte == b'\n').peekable();
    while let Some(line) = lines.next() {
        if !line.starts_with(b"diff --git ") {
            continue;
        }
        let mut names = Names::default();
        let mut parts = Vec::new();
        while let Some(line) = lines.next_if(|line| !line.starts_with(b"diff --git ")) {
            if let Some(head) = line.strip_prefix(b"@@ ") {
                if let Some((before, now)) = numbers(head) {
                    parts.push(part(&mut lines, before, now));
                }
            } else {
                names.learn(line);
            }
        }
        // One without a name has no lines.
        let name = names.now.or(names.before);
        let file = files
            .iter_mut()
            .find(|file| Some(&file.path) == name.as_ref());
        if let Some(file) = file {
            file.parts.append(&mut parts);
        }
    }
    if whole {
        return;
    }
    for file in files {
        let shown = file.parts.iter().flatten();
        let shown = shown.filter(|line| line.mark != Mark::Same).count();
        file.cut = shown < (file.added as usize).saturating_add(file.removed as usize);
    }
}

#[derive(Default)]
struct Names {
    before: Option<String>,
    now: Option<String>,
}

impl Names {
    fn learn(&mut self, line: &[u8]) {
        let (place, name, prefix) = if let Some(name) = line.strip_prefix(b"--- ") {
            (&mut self.before, name, "a/")
        } else if let Some(name) = line.strip_prefix(b"+++ ") {
            (&mut self.now, name, "b/")
        } else {
            return;
        };
        let name = unquoted(name.strip_suffix(b"\t").unwrap_or(name));
        let name = String::from_utf8_lossy(&name).into_owned();
        *place = name.strip_prefix(prefix).map(str::to_owned);
    }
}

/// A name that Git put between quotes because of a letter in it.
fn unquoted(name: &[u8]) -> Vec<u8> {
    let inside = name
        .strip_prefix(b"\"")
        .and_then(|name| name.strip_suffix(b"\""));
    let Some(inside) = inside else {
        return name.to_vec();
    };
    let mut plain = Vec::with_capacity(inside.len());
    let mut bytes = inside.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            plain.push(byte);
            continue;
        }
        plain.push(match bytes.next() {
            Some(b'a') => 7,
            Some(b'b') => 8,
            Some(b't') => b'\t',
            Some(b'n') => b'\n',
            Some(b'v') => 11,
            Some(b'f') => 12,
            Some(b'r') => b'\r',
            Some(digit @ b'0'..=b'7') => {
                let mut value = digit - b'0';
                while let Some(digit) = bytes.next_if(|byte| matches!(byte, b'0'..=b'7')) {
                    value = value.wrapping_mul(8).wrapping_add(digit - b'0');
                }
                value
            }
            Some(other) => other,
            None => b'\\',
        });
    }
    plain
}

/// Where a part begins, before and now, from `-1,5 +1,6 @@ …`.
fn numbers(head: &[u8]) -> Option<(u32, u32)> {
    let head = String::from_utf8_lossy(head);
    let mut words = head.split(' ');
    let mut number = |sign| {
        let word = words.next()?.strip_prefix(sign)?;
        word.split(',').next()?.parse().ok()
    };
    Some((number('-')?, number('+')?))
}

/// The lines of one part.
fn part<'a>(
    lines: &mut std::iter::Peekable<impl Iterator<Item = &'a [u8]>>,
    mut before: u32,
    mut now: u32,
) -> Vec<Line> {
    let mut part = Vec::new();
    while let Some(next) =
        lines.next_if(|line| matches!(line.first(), Some(b' ' | b'+' | b'-' | b'\\')))
    {
        let (mark, number) = match next[0] {
            b'+' => (Mark::Added, now),
            b'-' => (Mark::Removed, before),
            b' ' => (Mark::Same, now),
            // "No newline at end of file"
            _ => continue,
        };
        before = before.saturating_add(u32::from(mark != Mark::Added));
        now = now.saturating_add(u32::from(mark != Mark::Removed));
        part.push(line(mark, number, &next[1..]));
    }
    part
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_in_quotes_are_read() {
        for (told, name) in [
            ("a/plain name", "a/plain name"),
            (
                r#""a/two\nlines \"x\" \\ \303\251""#,
                "a/two\nlines \"x\" \\ é",
            ),
            ("\"", "\""),
        ] {
            assert_eq!(unquoted(told.as_bytes()), name.as_bytes());
        }
    }

    #[test]
    fn a_line_that_looks_like_a_head_is_still_a_line() {
        let mut files = files(b":100644 100644 a b M\0x.sql\0\x001\t2\tx.sql\0").expect("a list");
        let patch = b"diff --git a/x.sql b/x.sql\nindex 1..2 100644\n--- a/x.sql\n+++ b/x.sql\n\
            @@ -1,2 +1 @@ head\n--- a comment\n-diff --git a b\n+++ more\n\\ No newline at end of file\n";
        fill(&mut files, patch, true);
        let part: Vec<_> = files[0].parts[0]
            .iter()
            .map(|line| (line.mark, line.number, &*line.text))
            .collect();
        assert_eq!(
            part,
            [
                (Mark::Removed, 1, "-- a comment"),
                (Mark::Removed, 2, "diff --git a b"),
                (Mark::Added, 1, "++ more"),
            ]
        );
    }

    #[test]
    fn strange_answers_do_no_harm() {
        for list in [&b":"[..], b":x\0", b":1 2 3 4 R100\0one\0", b"1\t2\0"] {
            assert!(files(list).is_none_or(|files| files.is_empty()), "{list:?}");
        }
        assert_eq!(files(b""), Some(Vec::new()));
        fill(&mut [], b"diff --git a b\n@@ -x +y @@\n@@ -1\n+++ ", true);
    }
}
