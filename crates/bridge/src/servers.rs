//! The servers a person has names for, from the settings of `ssh`.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Files include others, but not for ever.
const DEEPEST: usize = 4;
const MOST: usize = 300;
const MOST_FILES: usize = 200;
const LARGEST: u64 = 256 * 1024;

/// A server that `ssh NAME` leads to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Server {
    pub(crate) name: String,
    /// The real address and who one is there, as far as the file says it.
    pub(crate) address: String,
    pub(crate) user: String,
}

/// All servers with a name, in the order of the files.
pub(crate) fn servers(home: &Path) -> Vec<Server> {
    let room = home.join(".ssh");
    let mut all = Vec::new();
    let mut left = MOST_FILES;
    read(&room.join("config"), home, 0, &mut left, &mut all);
    // `git` asks these, nobody works there.
    all.retain(|server| server.user != "git");
    all
}

fn read(file: &Path, home: &Path, depth: usize, left: &mut usize, all: &mut Vec<Server>) {
    // Whatever is no file could wait for ever.
    if depth > DEEPEST || *left == 0 || !file.is_file() {
        return;
    }
    *left -= 1;
    let mut text = String::new();
    let Ok(open) = fs::File::open(file) else {
        return;
    };
    if open.take(LARGEST).read_to_string(&mut text).is_err() {
        return;
    }
    // Those of the block that is read.
    let mut block = all.len()..all.len();
    for line in text.lines() {
        let Some((word, rest)) = setting(line) else {
            continue;
        };
        match word.to_ascii_lowercase().as_str() {
            "host" => {
                let first = all.len();
                for name in rest.iter().filter(|name| is_name(name)) {
                    let is_new = all.iter().all(|known| known.name != *name);
                    if is_new && all.len() < MOST {
                        all.push(Server {
                            name: name.clone(),
                            ..Server::default()
                        });
                    }
                }
                block = first..all.len();
            }
            "match" => block = all.len()..all.len(),
            "hostname" => set(&mut all[block.clone()], &rest, |server| &mut server.address),
            "user" => set(&mut all[block.clone()], &rest, |server| &mut server.user),
            "include" => {
                for pattern in &rest {
                    for file in files(pattern, home) {
                        read(&file, home, depth + 1, left, all);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The first one counts, as for `ssh` itself.
fn set(servers: &mut [Server], words: &[String], part: impl Fn(&mut Server) -> &mut String) {
    let Some(word) = words.first() else {
        return;
    };
    for server in servers {
        let name = server.name.clone();
        let part = part(server);
        if part.is_empty() {
            *part = word.replace("%h", &name);
        }
    }
}

/// The name of a setting and its words. `Name value` and `Name=value` are the same.
fn setting(line: &str) -> Option<(&str, Vec<String>)> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let end = line.find(|sign: char| sign.is_whitespace() || sign == '=')?;
    let (name, rest) = line.split_at(end);
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('=').unwrap_or(rest);
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for sign in rest.chars() {
        match sign {
            '"' => quoted = !quoted,
            '#' if !quoted && word.is_empty() => break,
            _ if sign.is_whitespace() && !quoted => words.push(std::mem::take(&mut word)),
            _ => word.push(sign),
        }
    }
    words.push(word);
    words.retain(|word| !word.is_empty());
    Some((name, words))
}

/// Whether it is one server, and a name that a shell takes as it is. Others hold for
/// several, or could be an option.
fn is_name(name: &str) -> bool {
    !name.starts_with('-')
        && name.chars().count() <= 100
        && (name.chars()).all(|sign| sign.is_alphanumeric() || "._-@:".contains(sign))
}

/// The files a pattern stands for. Signs that fit anything count in the name only,
/// which is where people have them.
fn files(pattern: &str, home: &Path) -> Vec<PathBuf> {
    let path = match pattern.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => home.join(".ssh").join(pattern),
    };
    let name = path.file_name().map(|name| name.to_string_lossy());
    let (Some(folder), Some(name)) = (path.parent(), name) else {
        return Vec::new();
    };
    if !name.contains(['*', '?']) {
        return vec![path];
    }
    let inside = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = inside
        .filter(|entry| {
            let known = entry.file_name();
            let known = known.to_string_lossy();
            !known.starts_with('.') && fits(&name, &known)
        })
        .map(|entry| entry.path())
        .take(MOST)
        .collect();
    found.sort();
    found
}

fn fits(pattern: &str, name: &str) -> bool {
    let mut letters = pattern.chars();
    match letters.next() {
        None => name.is_empty(),
        Some('*') => {
            let rest = letters.as_str();
            let ends = name.char_indices().map(|(at, _)| at);
            { ends }.any(|at| fits(rest, &name[at..])) || fits(rest, "")
        }
        Some(letter) => {
            let mut others = name.chars();
            let other = others.next();
            other.is_some_and(|other| letter == '?' || letter == other)
                && fits(letters.as_str(), others.as_str())
        }
    }
}

/// The server a command leads to. `None` for one that only opens a way through, and
/// an empty name where the line doesn't tell.
pub(crate) fn server_of(program: &str, line: &str) -> Option<String> {
    if !matches!(program, "ssh" | "ssh.exe" | "mosh" | "mosh-client") {
        return None;
    }
    let mut words = line.split_whitespace();
    let is_it = |word: &str| matches!(word.rsplit('/').next(), Some("ssh" | "mosh"));
    if !words.any(is_it) {
        return Some(String::new());
    }
    while let Some(word) = words.next() {
        let word = word.trim_matches(['"', '\'']);
        let Some(options) = word.strip_prefix('-').filter(|rest| !rest.is_empty()) else {
            let place = word.strip_prefix("ssh://").unwrap_or(word);
            let place = place.rsplit('@').next().unwrap_or_default();
            return Some(place.to_owned());
        };
        // Those of `mosh` have their word behind `=`.
        if options.starts_with('-') {
            continue;
        }
        if options.contains('N') && !options.starts_with(WITH_A_WORD) {
            return None;
        }
        // The last letter takes the next word, unless its own stands beside it.
        let takes = options.find(WITH_A_WORD);
        if takes.is_some_and(|at| at + 1 == options.len()) {
            words.next();
        }
    }
    Some(String::new())
}

/// The options of `ssh` that a word belongs to.
const WITH_A_WORD: &[char] = &[
    'B', 'b', 'c', 'D', 'E', 'e', 'F', 'I', 'i', 'J', 'L', 'l', 'm', 'O', 'o', 'P', 'p', 'Q', 'R',
    'S', 'W', 'w',
];

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, address: &str, user: &str) -> Server {
        Server {
            name: name.into(),
            address: address.into(),
            user: user.into(),
        }
    }

    #[test]
    fn servers_with_a_name_are_found() {
        let home = tempfile::tempdir().expect("a folder");
        let room = home.path().join(".ssh");
        fs::create_dir_all(room.join("more")).expect("folders");
        let write = |name: &str, text: &str| fs::write(room.join(name), text).expect("written");
        write(
            "config",
            "# mine\nInclude more/*.conf\nHost web db # two\n  HostName %h.example.org\n  User me\n\
             Host *\n  User other\n  HostName no\nhost=\"خادم\"\n\tUSER = \"root\"\n\
             Host github.com\n  User git\nHost -oProxyCommand=x a;b !c d*\nMatch host web\n  User wrong\nHost web\n  User late\n",
        );
        write(
            "more/a.conf",
            "Host first\n  HostName 10.0.0.1\n  HostName 10.0.0.2\nInclude config\nInclude ~/.ssh/more/a.conf\n",
        );
        write("more/b.txt", "Host unread\n");
        let found = servers(home.path());
        assert_eq!(found[0], server("first", "10.0.0.1", ""));
        for wanted in [
            server("web", "web.example.org", "me"),
            server("db", "db.example.org", "me"),
            server("خادم", "", "root"),
        ] {
            assert!(found.contains(&wanted), "{found:?}");
        }
        assert_eq!(found.len(), 4);
        assert_eq!(servers(&home.path().join("nobody")), []);
    }

    #[test]
    fn the_server_of_a_session_is_known_by_its_command() {
        let of = |line| server_of("ssh", line);
        for line in [
            "ssh web",
            "ssh me@web",
            "ssh -p 22 -i ~/.ssh/key web",
            "ssh -p22 -tt web htop",
            "sudo ssh -o A=b ssh://me@web",
            "/usr/bin/ssh 'web'",
        ] {
            assert_eq!(of(line).as_deref(), Some("web"), "{line}");
        }
        assert_eq!(
            server_of("mosh-client", "mosh --ssh=x web").as_deref(),
            Some("web")
        );
        assert_eq!(of("work").as_deref(), Some(""));
        assert_eq!(of("ssh -N -L 80:a:80 web"), None);
        assert_eq!(server_of("git", "git push"), None);
    }
}
