//! Changes one line of the settings file and leaves the rest as it is.

use std::ops::Range;

use crate::{Act, Settings};

/// The text of a settings file with one setting changed to a value, which is
/// written as it is given. Everything else in the file stays, to the letter.
/// `None` when there is no such setting or value.
#[must_use]
pub fn change(text: &str, name: &str, value: &str) -> Option<String> {
    let one = !value.contains(['\n', '\r']) && comment_of(value) == value.len();
    let line = one.then(|| format!("value = {value}").parse::<toml::Table>());
    if !Settings::default().set(name, line?.ok()?.get("value")?) {
        return None;
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let end = lines.iter().position(|line| begins_a_part(line));
    let end = end.unwrap_or(lines.len());
    Some(with_line(text, &lines, 0..end, name, value))
}

/// The same with the keys of an act, which stand in a part of their own.
#[must_use]
pub fn change_keys(text: &str, act: Act, keys: &str) -> Option<String> {
    let name = act.name();
    if !keys.is_empty() && !act.takes(keys) {
        return None;
    }
    let value = format!("\"{keys}\"");
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let is_keys = |line: &&str| {
        begins_a_part(line) && line.trim_start()[1..].trim_start().starts_with("keys")
    };
    let Some(head) = lines.iter().position(is_keys) else {
        let gap = if text.is_empty() || text.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        return Some(format!("{text}{gap}\n[keys]\n{name} = {value}\n"));
    };
    let first = head + 1;
    let end = lines[first..].iter().position(|line| begins_a_part(line));
    let end = end.map_or(lines.len(), |end| first + end);
    Some(with_line(text, &lines, first..end, name, &value))
}

/// The text with one setting changed or added among these of its lines.
fn with_line(text: &str, lines: &[&str], part: Range<usize>, name: &str, value: &str) -> String {
    let end = part.end;
    // Said twice, the last one counts.
    let found = lines
        .iter()
        .take(end)
        .skip(part.start)
        .rposition(|line| is_about(line, name));
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let new = if let Some(at) = found {
        let at = part.start + at;
        let new = with_value(lines[at], name, value);
        let (above, below) = (lines[..at].concat(), lines[at + 1..].concat());
        return format!("{above}{new}{below}");
    } else {
        format!("{name} = {value}{ending}")
    };
    if end == lines.len() {
        let gap = if text.is_empty() || text.ends_with('\n') {
            ""
        } else {
            ending
        };
        return format!("{text}{gap}{new}");
    }
    // What stands right above the part explains it.
    let before = &lines[..end];
    let notes = before.iter().rev();
    let notes = notes.take_while(|line| line.trim_start().starts_with('#'));
    let place = end - notes.count();
    let (above, below) = (lines[..place].concat(), lines[place..].concat());
    format!("{above}{new}{ending}{below}")
}

fn begins_a_part(line: &str) -> bool {
    line.trim_start().starts_with('[') && line.parse::<toml::Table>().is_ok()
}

/// Whether a line is meant to be this setting, even with a mistake in it.
fn is_about(line: &str, name: &str) -> bool {
    let line = line.trim_start_matches('\u{feff}').trim_start();
    let line = line.trim_start_matches(['"', '\'']);
    let rest = line.strip_prefix(name);
    rest.is_some_and(|rest| {
        !rest.starts_with(|next: char| next.is_alphanumeric() || next == '_' || next == '-')
    })
}

/// The line with another value. A comment behind it stays.
fn with_value(line: &str, name: &str, value: &str) -> String {
    let whole = line.trim_end_matches(['\n', '\r']);
    let ending = &line[whole.len()..];
    let comment = comment_of(whole);
    let said = whole[..comment].trim_end();
    let behind = &whole[said.len()..];
    let before = match said.split_once('=') {
        Some((before, after)) => {
            let blanks = after.len() - after.trim_start().len();
            &said[..=before.len() + blanks]
        }
        None => "",
    };
    if before.is_empty() {
        let mark = if whole.starts_with('\u{feff}') {
            "\u{feff}"
        } else {
            ""
        };
        return format!("{mark}{name} = {value}{behind}{ending}");
    }
    format!("{before}{value}{behind}{ending}")
}

/// Where the comment of a line begins, or its end.
fn comment_of(line: &str) -> usize {
    let mut quote = None;
    let mut escaped = false;
    for (at, letter) in line.char_indices() {
        match (quote, letter) {
            (None, '#') => return at,
            (None, '"' | '\'') => quote = Some(letter),
            (Some('"'), '\\') if !escaped => {
                escaped = true;
                continue;
            }
            (Some(open), _) if open == letter && !escaped => quote = None,
            _ => {}
        }
        escaped = false;
    }
    // A quote that is never closed is a mistake, and may hold the comment.
    match (quote, line.rfind(" #")) {
        (Some(_), Some(at)) => at + 1,
        _ => line.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_changed_in_their_own_part() {
        let split = |text: &str, keys: &str| change_keys(text, Act::Split, keys);
        let new = split(
            "split = 1\n[keys] # mine\nsplit = \"Ctrl+D\" # x\n",
            "Alt+S",
        );
        assert_eq!(
            new.as_deref(),
            Some("split = 1\n[keys] # mine\nsplit = \"Alt+S\" # x\n")
        );
        assert_eq!(
            split("a = 1", "F5").as_deref(),
            Some("a = 1\n\n[keys]\nsplit = \"F5\"\n")
        );
        assert_eq!(
            split("[keys]\nfind = \"\"\n", "").as_deref(),
            Some("[keys]\nfind = \"\"\nsplit = \"\"\n")
        );
        assert_eq!(split("", "S"), None);
        assert_eq!(split("", "Ctrl+\"\nx"), None);
        let changed = split(Settings::example(), "Ctrl+Alt+D").expect("it can be");
        let (settings, wrong) = Settings::read(&changed);
        assert!(wrong.is_empty());
        assert_eq!(settings.keys.name(Act::Split), "Ctrl+Alt+D");
        let same = split(&changed, "Ctrl+Shift+D");
        assert_eq!(same.as_deref(), Some(Settings::example()));
    }

    #[test]
    fn only_the_one_line_changes() {
        for (text, name, value, new) in [
            (
                "# mine\ntheme  =   \"day\"   # by day\nalerts = true\n",
                "theme",
                "\"night\"",
                "# mine\ntheme  =   \"night\"   # by day\nalerts = true\n",
            ),
            // One that is only a comment is not it.
            (
                "# alerts = true\nalerts = true",
                "alerts",
                "false",
                "# alerts = true\nalerts = false",
            ),
            // Nor one with a longer name.
            (
                "text_size_old = 3\ntext_size = 3\n",
                "text_size",
                "12.5",
                "text_size_old = 3\ntext_size = 12.5\n",
            ),
            // The last one counts.
            (
                "alerts = true\nalerts = true\n",
                "alerts",
                "false",
                "alerts = true\nalerts = false\n",
            ),
            // With mistakes.
            (
                "theme = night # dark\n",
                "theme",
                "\"night\"",
                "theme = \"night\" # dark\n",
            ),
            (
                "theme = \"night # dark\n",
                "theme",
                "\"day\"",
                "theme = \"day\" # dark\n",
            ),
            (
                "  theme night\n",
                "theme",
                "\"night\"",
                "theme = \"night\"\n",
            ),
            // A number sign inside of a text begins no comment.
            (
                "editor = \"a # \\\" b\" # c\n",
                "editor",
                "\"d\"",
                "editor = \"d\" # c\n",
            ),
            (
                "\u{feff}\"theme\" = 'day'\r\n[keys]\r\n",
                "theme",
                "\"night\"",
                "\u{feff}\"theme\" = \"night\"\r\n[keys]\r\n",
            ),
        ] {
            assert_eq!(change(text, name, value).as_deref(), Some(new), "{text}");
        }
    }

    #[test]
    fn a_new_one_stands_above_the_keys() {
        for (text, new) in [
            ("", "alerts = false\n"),
            ("theme = \"day\"", "theme = \"day\"\nalerts = false\n"),
            (
                "theme = \"day\"\r\n",
                "theme = \"day\"\r\nalerts = false\r\n",
            ),
            (
                "theme = \"day\"\n\n# About keys.\n[keys]\nalerts = \"Alt+A\"\n",
                "theme = \"day\"\n\nalerts = false\n\n# About keys.\n[keys]\nalerts = \"Alt+A\"\n",
            ),
        ] {
            assert_eq!(
                change(text, "alerts", "false").as_deref(),
                Some(new),
                "{text}"
            );
        }
    }

    #[test]
    fn what_can_not_be_read_is_not_written() {
        for (name, value) in [
            ("colour", "\"red\""),
            ("keys", "true"),
            ("theme", "\"blue\""),
            ("theme", "true"),
            ("text_size", "500"),
            ("alerts", "\"yes\""),
            ("theme", "\"day\"\nalerts = false"),
            ("theme", "\"day\" # really"),
        ] {
            assert_eq!(change(Settings::example(), name, value), None, "{name}");
        }
    }

    #[test]
    fn every_setting_can_be_change() {
        for (name, value, look) in [
            (
                "language",
                "\"ar\"",
                (|s| format!("{:?}", s.language)) as fn(&Settings) -> String,
            ),
            ("theme", "\"night\"", |s| format!("{:?}", s.theme)),
            ("text_size", "18", |s| format!("{:?}", s.text_size)),
            ("arabic_font", "\"naskh\"", |s| {
                format!("{:?}", s.arabic_font)
            }),
            ("solid_panels", "true", |s| format!("{:?}", s.solid_panels)),
            ("alerts", "false", |s| format!("{:?}", s.alerts)),
            ("arrows_follow_text", "false", |s| {
                format!("{:?}", s.arrows_follow_text)
            }),
            ("keep_output", "false", |s| format!("{:?}", s.keep_output)),
            ("ai_model", "\"qwen3\"", |s| s.ai_model.clone()),
            ("editor", "\"kate {file} # '\\\"\"", |s| s.editor.clone()),
        ] {
            for text in [Settings::example(), "", "[keys]\nsplit = \"Alt+D\"\n"] {
                let (before, _) = Settings::read(text);
                let new = change(text, name, value).expect("changed");
                let (after, wrong) = Settings::read(&new);
                assert_eq!(wrong, [0; 0], "{name}");
                assert_ne!(look(&before), look(&after), "{name}");
                // The way back is the way there.
                let old = Settings::example().split_once(&format!("\n{name} = "));
                let old = old.and_then(|(_, rest)| rest.lines().next());
                let back = change(&new, name, old.expect("there")).expect("changed");
                assert_eq!(Settings::read(&back).0, before, "{name}");
                if text == Settings::example() {
                    assert_eq!(back, text, "{name}");
                }
            }
        }
    }
}
