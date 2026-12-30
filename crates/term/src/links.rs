//! Finds what a place on the screen points to.

use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::copied::{has_hidden_controls, is_hidden_control};
use crate::session::host_name;
use crate::shell::{folder_in, leads_away};

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// An address for the browser.
    Web(String),
    /// Somebody's mail address.
    Mail(String),
    /// A file or folder on this computer that exists.
    File {
        /// Where it is.
        path: PathBuf,
        /// The line in it.
        line: Option<u32>,
    },
}

/// A link on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Where it leads.
    pub target: Target,
    /// The text on the screen names another address, or hidden signs turn this one around.
    pub text_differs: bool,
}

/// The link in a text, at a byte of it. Files are looked for in `folder`.
pub(crate) fn link_in(text: &str, at: usize, folder: &Path) -> Option<Target> {
    let piece = piece_at(text, at)?;
    if let Some(address) = address_in(piece) {
        return Some(Target::Web(address.to_owned()));
    }
    let word = trimmed(piece.trim_start_matches(OPENING));
    if is_mail(word) {
        return Some(Target::Mail(word.to_owned()));
    }
    file_in(word, folder)
}

/// The link behind a text, which the program gave an address of its own.
pub(crate) fn link_behind(address: &str, text: &str, at: usize, host: &str) -> Option<Link> {
    let known = |target, text_differs| {
        Some(Link {
            target,
            text_differs,
        })
    };
    let shown = piece_at(text, at).unwrap_or_default();
    if let Some(path) = folder_in(address, host) {
        let word = trimmed(shown.trim_start_matches(OPENING));
        let differs = word.is_empty() || !path.to_string_lossy().contains(word);
        let target = path.exists().then_some(Target::File { path, line: None })?;
        return known(target, differs);
    }
    if let Some(mail) = address.strip_prefix("mailto:") {
        // The rest could add text and files.
        let mail = mail.split('?').next().filter(|mail| is_mail(mail))?;
        let word = trimmed(shown.trim_start_matches(OPENING));
        return known(Target::Mail(mail.to_owned()), is_mail(word) && word != mail);
    }
    let leads_to = host_of(address_in(address).filter(|found| *found == address)?)?;
    // What stands before an `@` looks like the place an address leads to.
    let has_person = address
        .split(['/', '?', '#'])
        .nth(2)
        .is_some_and(|place| place.contains('@'));
    let named = address_in(shown).and_then(host_of).or_else(|| {
        let word = trimmed(shown.trim_start_matches(OPENING));
        let host = word.split(['/', ':', '?']).next()?;
        is_host(host).then(|| host.to_lowercase())
    });
    let differs =
        has_person || has_hidden_controls(address) || named.is_some_and(|named| named != leads_to);
    known(Target::Web(address.to_owned()), differs)
}

/// The link behind a text on a page. Its files are looked for in `folder`.
#[must_use]
pub fn follow(address: &str, text: &str, folder: &Path) -> Option<Link> {
    if address.contains("://") || address.starts_with("mailto:") {
        let shown: String = (text.chars())
            .filter(|letter| !is_hidden_control(*letter))
            .collect();
        let host = host_name();
        let mut link = link_behind(address, "", 0, &host)?;
        // Any of its words may name another address.
        let words = shown.split_whitespace();
        link.text_differs |= words
            .filter_map(|word| link_behind(address, word, 0, &host))
            .any(|link| link.text_differs);
        return Some(link);
    }
    let decoded = percent_encoding::percent_decode_str(address).decode_utf8_lossy();
    let (name, line) = match decoded.split_once("#L") {
        Some((name, line)) => (name, line.split('-').next()?.parse().ok()),
        None => (&*decoded, None),
    };
    // A place inside a file is one more way to name the file.
    let whole = || file_in(name.split_once('#')?.0, folder);
    let mut target = file_in(name, folder).or_else(whole)?;
    if let Target::File { line: known, .. } = &mut target {
        *known = known.or(line);
    }
    Some(Link {
        target,
        text_differs: false,
    })
}

/// Where web addresses stand in a text.
#[must_use]
pub fn addresses(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("http").map(|at| from + at) {
        let address = piece_at(text, at)
            .and_then(|piece| address_in(&piece[piece.find("http")?..]))
            .filter(|address| text[at..].starts_with(address));
        from = at + address.map_or("http".len(), str::len);
        if address.is_some() {
            found.push(at..from);
        }
    }
    found
}

const OPENING: [char; 3] = ['(', '[', '{'];

/// Whether a link can't go across this.
fn parts(letter: char) -> bool {
    letter.is_whitespace() || "\"'`<>«»“”‘’|│".contains(letter) || letter.is_control()
}

/// Whether something begins at a byte of a text that could be a link.
pub(crate) fn begins_at(text: &str, at: usize) -> bool {
    let Some((before, rest)) = text.split_at_checked(at) else {
        return false;
    };
    let word = rest.split(parts).next().unwrap_or_default();
    before.chars().next_back().is_none_or(parts) && word.chars().any(char::is_alphanumeric)
}

/// What surrounds a byte, up to blanks, quotes and lines.
fn piece_at(text: &str, at: usize) -> Option<&str> {
    if text.get(at..)?.starts_with(parts) {
        return None;
    }
    let start = text[..at]
        .char_indices()
        .rfind(|(_, letter)| parts(*letter))
        .map_or(0, |(found, letter)| found + letter.len_utf8());
    let end = text[at..]
        .find(parts)
        .map_or(text.len(), |length| at + length);
    text.get(start..end)
}

/// The web address in a piece of text, without the sentence around it.
fn address_in(piece: &str) -> Option<&str> {
    let start = ["https://", "http://"]
        .iter()
        .filter_map(|scheme| piece.find(scheme))
        .min()?;
    let address = &piece[start..];
    // Programs disagree on what a `\` means, so an address ends there.
    let ends = |letter: char| letter == '\\' || letter.is_whitespace() || letter.is_control();
    let address = trimmed(address.split(ends).next()?);
    host_of(address).is_some().then_some(address)
}

/// Without the punctuation after it. A bracket stays if it was opened inside.
fn trimmed(word: &str) -> &str {
    let mut word = word;
    while let Some(last) = word.chars().next_back() {
        let opened = |open: char| word.matches(open).count() >= word.matches(last).count();
        let belongs = match last {
            ')' => opened('('),
            ']' => opened('['),
            '}' => opened('{'),
            _ => !".,;:!?…،؛؟".contains(last),
        };
        if belongs {
            break;
        }
        word = &word[..word.len() - last.len_utf8()];
    }
    word
}

/// The computer an address leads to. What stands before an `@` is no part of it.
fn host_of(address: &str) -> Option<String> {
    let (_, rest) = address.split_once("://")?;
    let place = rest.split(['/', '?', '#']).next()?;
    let place = place.rsplit('@').next()?;
    let host = place.split(':').next()?;
    (!host.is_empty()).then(|| host.to_lowercase())
}

/// Whether this reads as the name of a computer, such as `example.com`.
fn is_host(name: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|letter| letter.is_alphanumeric() || letter == '-')
    };
    name.contains('.') && name.split('.').all(part) && !name.ends_with(|c: char| c.is_ascii_digit())
}

fn is_mail(word: &str) -> bool {
    word.split_once('@').is_some_and(|(person, host)| {
        let allowed = |letter: char| letter.is_alphanumeric() || "._%+-".contains(letter);
        !person.is_empty() && person.chars().all(allowed) && is_host(host)
    })
}

/// Such as `src/a.ts:42:7`, and `src/a.ts:42:the line` as `grep` prints it.
fn file_in(word: &str, folder: &Path) -> Option<Target> {
    let find = |name: &str| {
        let at_home = |sign| name.strip_prefix('~')?.strip_prefix(sign);
        let path = match at_home('/').or_else(|| at_home('\\').filter(|_| cfg!(windows))) {
            Some(rest) => std::env::home_dir()?.join(rest),
            None => folder.join(name),
        };
        (!name.is_empty() && !leads_away(&path) && path.exists()).then_some(path)
    };
    if let Some(path) = find(word) {
        return Some(Target::File { path, line: None });
    }
    // The first two letters of `C:\a.ts:42` are no name.
    let disk = if cfg!(windows) && word.get(1..2) == Some(":") {
        2
    } else {
        0
    };
    let end = disk + word.get(disk..)?.find(':')?;
    let (name, rest) = (&word[..end], &word[end + 1..]);
    let line = rest.split(':').next().and_then(|line| line.parse().ok());
    find(name).map(|path| Target::File { path, line })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The link under the mark `^` of the text.
    fn found(text: &str, folder: &Path) -> Option<Target> {
        let at = text.find('^').expect("a place");
        link_in(&text.replace('^', ""), at, folder)
    }

    fn web(address: &str) -> Option<Target> {
        Some(Target::Web(address.to_owned()))
    }

    #[test]
    fn addresses_are_found_whole() {
        let nowhere = Path::new("/nowhere");
        for (text, address) in [
            (
                "افتح https://exam^ple.com/مقالات/الخادم?page=2 الآن",
                "https://example.com/مقالات/الخادم?page=2",
            ),
            ("(see h^ttp://a.b/c_(d)).", "http://a.b/c_(d)"),
            ("url=https://a.b/^x, then", "https://a.b/x"),
            ("«https://a.^b»", "https://a.b"),
            (r#""https://a.^b\n""#, "https://a.b"),
        ] {
            assert_eq!(found(text, nowhere), web(address), "{text}");
        }
        for text in [
            "https://a.b ^ x",
            "see^ https://a.b",
            "javascript^:alert(1)",
            "vscode://a^/b",
            "https://^",
            "https://^\\a.b",
        ] {
            assert_eq!(found(text, nowhere), None, "{text}");
        }
        assert_eq!(
            found("to me@example^.com.", nowhere),
            Some(Target::Mail("me@example.com".to_owned()))
        );
        assert_eq!(found("git@github.com^:a/b.git", nowhere), None);
    }

    #[test]
    fn all_addresses_of_a_text_are_found() {
        let text = "انظر https://a.b/c، ثم (http://d.e/f_g). http https:// «https://h.i» x=https://j.k,https://l.m";
        let found: Vec<_> = addresses(text).into_iter().map(|at| &text[at]).collect();
        assert_eq!(
            found,
            [
                "https://a.b/c",
                "http://d.e/f_g",
                "https://h.i",
                "https://j.k,https://l.m"
            ]
        );
    }

    #[test]
    fn a_link_on_a_page_is_followed_after_a_look() {
        let folder = tempfile::TempDir::new().expect("a folder");
        let here = folder.path();
        std::fs::create_dir(here.join("src")).expect("made");
        std::fs::write(here.join("src/a b.ts"), "").expect("made");
        let differs = |address, text| {
            let link = follow(address, text, here)?;
            Some(link.text_differs)
        };
        assert_eq!(differs("https://a.b/c", "the docs"), Some(false));
        assert_eq!(differs("https://a.b/c", "see bank.com now"), Some(true));
        assert_eq!(
            differs("https://a.b/c", "\u{2066}https://bank.com\u{2069}"),
            Some(true)
        );
        assert_eq!(
            differs("https://a.b/c", "\u{2066}https://a.b/c\u{2069}"),
            Some(false)
        );
        assert_eq!(differs("mailto:me@a.b", "you@a.b"), Some(true));
        for bad in ["javascript:alert(1)", "vscode://a/b", "", "src/none.ts"] {
            assert_eq!(differs(bad, "x"), None, "{bad}");
        }
        let place = |address| follow(address, "x", here).map(|link| link.target);
        let file = |line| {
            let path = here.join("src/a b.ts");
            Some(Target::File { path, line })
        };
        assert_eq!(place("src/a b.ts"), file(None));
        assert_eq!(place("src/a%20b.ts:7"), file(Some(7)));
        assert_eq!(place("src/a%20b.ts#L12-L20"), file(Some(12)));
        assert_eq!(place("src/a%20b.ts#a-heading"), file(None));
        let root = here.display().to_string().replace('\\', "/");
        let whole = format!("file:///{}/src/a%20b.ts", root.trim_start_matches('/'));
        assert_eq!(place(&whole), file(None));
    }

    #[test]
    fn only_files_that_exist_are_links() {
        let folder = tempfile::TempDir::new().expect("a folder");
        let here = folder.path();
        std::fs::create_dir(here.join("src")).expect("made");
        std::fs::write(here.join("src/a.ts"), "").expect("made");
        std::fs::write(here.join("تقرير.md"), "").expect("made");
        let file = |name: &str, line| {
            let path = here.join(name);
            Some(Target::File { path, line })
        };
        assert_eq!(found("at src/^a.ts:42", here), file("src/a.ts", Some(42)));
        assert_eq!(found("(src/^a.ts:42:7)", here), file("src/a.ts", Some(42)));
        assert_eq!(
            found("src/^a.ts:42:let x", here),
            file("src/a.ts", Some(42))
        );
        assert_eq!(found("عدّل `src/a^.ts`،", here), file("src/a.ts", None));
        assert_eq!(found("افتح تقر^ير.md.", here), file("تقرير.md", None));
        assert_eq!(found("src/^b.ts:42", here), None);
        let whole = format!("{}/s^rc", here.display());
        assert_eq!(found(&whole, Path::new("/")), file("src", None));
    }

    #[cfg(windows)]
    #[test]
    fn places_of_windows_are_links() {
        let folder = tempfile::TempDir::new().expect("a folder");
        let here = folder.path();
        std::fs::write(here.join("a.ts"), "").expect("made");
        let whole = format!("{}\\^a.ts:42:7", here.display());
        let path = here.join("a.ts");
        let target = |line| {
            Some(Target::File {
                path: path.clone(),
                line,
            })
        };
        assert_eq!(found(&whole, Path::new("C:\\")), target(Some(42)));
        assert!(found("at .\\^a.ts", here).is_some());
        for name in [
            r"~/\\localhost\C$\Windows",
            r"~\\\localhost\C$\Windows",
            "~///localhost/C$/Windows",
        ] {
            assert_eq!(found(&format!("^{name}"), here), None, "{name}");
        }
        // The same file by way of a server: nobody is asked for it.
        let away = whole.replacen(':', "$", 1);
        assert_eq!(found(&format!("\\\\localhost\\{away}"), here), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_names_another_address_is_noticed() {
        let behind = |address, text| link_behind(address, text, 0, "desk");
        let differs = |address, text| behind(address, text).map(|link| link.text_differs);
        assert_eq!(
            differs("https://evil.example/x", "https://bank.com"),
            Some(true)
        );
        assert_eq!(
            differs("https://evil.example/", "bank.com/login"),
            Some(true)
        );
        assert_eq!(
            differs("https://bank.com@evil.example/", "bank.com"),
            Some(true)
        );
        assert_eq!(differs("https://Bank.com/long", "bank.com"), Some(false));
        assert_eq!(differs("https://bank.com/", "البنك"), Some(false));
        // Hidden signs would show the address in another order than it has.
        let turned = "https://a.example/\u{202E}moc.knab";
        assert_eq!(differs(turned, "البنك"), Some(true));
        // Programs disagree on where such an address leads.
        assert_eq!(differs("https://a.example@b.example/", "البنك"), Some(true));
        assert_eq!(behind(r"https://bank.com\@evil.example/", "bank.com"), None);
        assert_eq!(behind("https://bank.com/ x", "bank.com"), None);
        assert_eq!(behind("javascript:alert(1)", "text"), None);
        assert_eq!(behind("ssh://server", "text"), None);
        assert_eq!(behind("file:///nowhere/a", "text"), None);
        assert_eq!(behind("file://server/tmp", "text"), None);
        let file = |text| behind("file://desk/tmp", text);
        assert_eq!(
            file("tmp").map(|link| (link.target, link.text_differs)),
            Some((
                Target::File {
                    path: "/tmp".into(),
                    line: None
                },
                false
            ))
        );
        assert_eq!(file("report.pdf").map(|link| link.text_differs), Some(true));
        // Only the address itself: the rest could attach files.
        let mail = |text| behind("mailto:me@a.example?attach=/etc/passwd", text);
        assert_eq!(
            mail("اكتب لي"),
            Some(Link {
                target: Target::Mail("me@a.example".to_owned()),
                text_differs: false
            })
        );
        assert_eq!(
            mail("you@b.example").map(|link| link.text_differs),
            Some(true)
        );
        assert_eq!(behind("mailto:nobody", "text"), None);
    }
}
