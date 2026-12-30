//! What could be typed after a common mistake. Fixed rules only: nothing is
//! guessed, sent or run.
//!
//! What a program printed can come from anywhere, so of that only plain words
//! are taken over.

/// What the fix is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FixKind {
    /// A word was mistyped.
    Meant,
    /// The branch has no place on the server yet.
    Upstream,
    /// Another program has the port.
    Port,
    /// The program is in a package that isn't installed.
    Package,
}

/// A line to put at the prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fix {
    pub(crate) kind: FixKind,
    pub(crate) line: String,
}

/// What helps after `line` failed and printed that. `is_there` tells whether a
/// program is installed.
pub(crate) fn fix_for(
    line: &str,
    code: Option<i32>,
    printed: &str,
    is_there: &dyn Fn(&str) -> bool,
) -> Option<Fix> {
    if line.contains(char::is_control) || term::has_hidden_controls(line) {
        return None;
    }
    let missing = || {
        (code == Some(127)).then_some(())?;
        other_program(line, printed, is_there).or_else(|| package(printed))
    };
    git_word(line, printed)
        .or_else(|| upstream(line, printed))
        .or_else(missing)
        .or_else(|| port(line, printed).filter(|_| is_there("ss")))
}

fn meant(line: Option<String>) -> Option<Fix> {
    let kind = FixKind::Meant;
    line.map(|line| Fix { kind, line })
}

/// `git: 'stats' is not a git command.` and below it, set in, what is like it.
fn git_word(line: &str, printed: &str) -> Option<Fix> {
    let mut lines = printed.lines();
    let wrong = lines.find_map(|line| line.strip_prefix("git: '")?.split_once('\''))?;
    let like = lines
        .filter(|line| line.starts_with(char::is_whitespace))
        .map(str::trim)
        .find(|word| is_plain(word))?;
    meant(with_other_word(line, wrong.0, like))
}

/// Git writes out what to type.
fn upstream(line: &str, printed: &str) -> Option<Fix> {
    line.split_whitespace().find(|word| *word == "push")?;
    let line = printed
        .lines()
        .find_map(|line| plain_line(line, &["git", "push", "--set-upstream"], 2))?;
    let kind = FixKind::Upstream;
    Some(Fix { kind, line })
}

/// `Command 'gti' not found, did you mean:` and below it some that are.
fn other_program(line: &str, printed: &str, is_there: &dyn Fn(&str) -> bool) -> Option<Fix> {
    let quoted = |line: &str| Some(line.split_once('\'')?.1.split_once('\'')?.0.to_owned());
    let mut lines = printed.lines().filter_map(quoted);
    let wrong = lines.next()?;
    let like = lines.find(|word| is_plain(word) && is_there(word))?;
    meant(with_other_word(line, &wrong, &like))
}

/// The desktop's helper writes out how to install it.
fn package(printed: &str) -> Option<Fix> {
    let line = printed.lines().find_map(|line| {
        // Behind it can be a version.
        let line = line.split('#').next().unwrap_or_default();
        plain_line(line, &["sudo", "apt", "install"], 1)
            .or_else(|| plain_line(line, &["sudo", "dnf", "install"], 1))
            .or_else(|| plain_line(line, &["sudo", "snap", "install"], 1))
    })?;
    let kind = FixKind::Package;
    Some(Fix { kind, line })
}

/// Shows who has the port.
fn port(line: &str, printed: &str) -> Option<Fix> {
    const SIGNS: [&str; 4] = [
        "address already in use",
        "eaddrinuse",
        "port is already allocated",
        "is already in use",
    ];
    let tells = |line: &&str| {
        let line = line.to_lowercase();
        SIGNS.iter().any(|sign| line.contains(sign))
    };
    let mut told = printed.lines().filter(tells).peekable();
    told.peek()?;
    let port = told.find_map(port_in_words).or_else(|| {
        line.split(|sign: char| !sign.is_alphanumeric())
            .find_map(port_of)
    })?;
    let kind = FixKind::Port;
    let line = format!("ss -ltnp 'sport = :{port}'");
    Some(Fix { kind, line })
}

/// The number behind the last colon, or behind the word for it.
fn port_in_words(line: &str) -> Option<u16> {
    let line = line.to_lowercase();
    let number = |text: &str| {
        let end = text.find(|sign: char| !sign.is_ascii_digit());
        port_of(&text[..end.unwrap_or(text.len())])
    };
    let after = |sign: &str| {
        line.rmatch_indices(sign)
            .find_map(|(at, _)| number(&line[at + sign.len()..]))
    };
    after("port ").or_else(|| after(":"))
}

/// Smaller numbers are rather counts or times.
fn port_of(text: &str) -> Option<u16> {
    text.parse().ok().filter(|port| *port >= 80)
}

/// A line of these words and so many plain ones behind them, or nothing.
fn plain_line(line: &str, begin: &[&str], more: usize) -> Option<String> {
    let words: Vec<_> = line.split_whitespace().collect();
    let fits = words.len() == begin.len() + more
        && words.starts_with(begin)
        && words[begin.len()..].iter().all(|word| is_plain(word));
    fits.then(|| words.join(" "))
}

/// It means nothing to a shell and is no option.
fn is_plain(word: &str) -> bool {
    let plain = |sign: char| sign.is_ascii_alphanumeric() || "-_./+@".contains(sign);
    !word.is_empty() && !word.starts_with('-') && word.chars().all(plain)
}

/// The line with another word in place of the first that is `wrong`.
fn with_other_word(line: &str, wrong: &str, other: &str) -> Option<String> {
    let mut from = 0;
    for word in line.split_whitespace() {
        let at = from + line[from..].find(word)?;
        from = at + word.len();
        if word == wrong {
            return Some(format!("{}{other}{}", &line[..at], &line[from..]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(line: &str, code: i32, printed: &str) -> Option<(FixKind, String)> {
        let is_there = |name: &str| ["git", "ss"].contains(&name);
        fix_for(line, Some(code), printed, &is_there).map(|fix| (fix.kind, fix.line))
    }

    #[test]
    fn a_mistyped_word_is_put_right() {
        let told = "git: 'psuh' is not a git command. See 'git --help'.\n\n\
                    The most similar command is\n        push";
        let right = |line: &str| Some((FixKind::Meant, line.to_owned()));
        assert_eq!(
            fix("cd موقعي && git  psuh origin", 1, told),
            right("cd موقعي && git  push origin")
        );
        // The word isn't in what was typed.
        assert_eq!(fix("make", 1, told), None);
        assert_eq!(fix("git psuh\nls", 1, told), None);
        let told = "Command 'gti' not found, did you mean:\n  \
                    command 'gtx' from deb gtx (1.0)\n  command 'git' from deb git (2.5)\n\
                    Try: sudo apt install <deb name>";
        assert_eq!(fix("gti status", 127, told), right("git status"));
        assert_eq!(fix("gti status", 1, told), None);
    }

    #[test]
    fn a_branch_without_a_place_gets_one() {
        let told = "fatal: The current branch new has no upstream branch.\n\
                    To push the current branch and set the remote as upstream, use\n\n    \
                    git push --set-upstream origin new\n";
        let line = "git push --set-upstream origin new".to_owned();
        assert_eq!(fix("git push", 128, told), Some((FixKind::Upstream, line)));
        assert_eq!(fix("cat notes", 1, told), None);
        // Only plain words are taken over.
        for bad in ["origin $(reboot)", "origin a;b", "-f a", "origin a b"] {
            let told = format!("    git push --set-upstream {bad}");
            assert_eq!(fix("git push", 128, &told), None, "{bad}");
        }
    }

    #[test]
    fn whoever_has_the_port_is_shown() {
        for (line, told) in [
            (
                "node app.js",
                "Error: listen EADDRINUSE: address already in use :::3000",
            ),
            (
                "python3 -m http.server 3000",
                "OSError: [Errno 98] Address already in use",
            ),
            (
                "PORT=3000 ./server",
                "12:30:45 Address already in use (os error 98)",
            ),
            ("npm run dev", "Error: Port 3000 is already in use"),
            (
                "docker run -p 3000:80 web",
                "Bind for 0.0.0.0:3000 failed: port is already allocated",
            ),
        ] {
            let shown = "ss -ltnp 'sport = :3000'".to_owned();
            assert_eq!(fix(line, 1, told), Some((FixKind::Port, shown)), "{line}");
        }
        assert_eq!(fix("./server", 1, "Address already in use"), None);
        assert_eq!(fix("curl localhost:3000", 7, "Connection refused"), None);
    }

    #[test]
    fn a_program_is_offered_from_its_package() {
        let install = |line: &str| Some((FixKind::Package, line.to_owned()));
        let told = "Command 'sl' not found, but can be installed with:\nsudo apt install sl";
        assert_eq!(fix("sl -a", 127, told), install("sudo apt install sl"));
        let told = "Command 'x' not found, but can be installed with:\n\
                    sudo snap install x-app  # version 2, or\nsudo apt  install x";
        assert_eq!(fix("x", 127, told), install("sudo snap install x-app"));
        assert_eq!(fix("cat notes", 1, told), None);
        assert_eq!(fix("x", 127, "bash: x: command not found"), None);
        assert_eq!(fix("x", 127, "sudo apt install x;reboot"), None);
    }
}
