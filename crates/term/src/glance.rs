//! What a session is about, in two short texts: the branch it works on and the
//! last thing that was printed.

use std::fs;
use std::path::{Path, PathBuf};

use ghostty_vt::Terminal;
use ghostty_vt::selection::{FormatOptions, Selection};
use ghostty_vt::terminal::{Point, PointCoordinate};

use crate::links::addresses;

/// How far up the last text is looked for.
const ROWS: u32 = 60;
/// So many lines are shown of a session that is looked at from outside.
const TAIL: usize = 5;
/// How far above the end the box of Claude Code can begin.
const BOX: usize = 24;

/// See [`crate::Session::glance`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Glance {
    /// What Git has checked out in the folder: a branch, or the beginning of a
    /// commit. Empty outside of a repository.
    pub branch: String,
    /// The last line with something to read.
    pub line: String,
    /// The last few of them, that one among them.
    pub tail: Vec<String>,
    /// Where the running command serves pages on this computer, by its own word.
    /// Empty once that has left the last lines.
    pub address: String,
}

/// The branch of the repository around a folder.
pub(crate) fn branch_of(folder: &Path) -> Option<String> {
    let mark = folder
        .ancestors()
        .map(|folder| folder.join(".git"))
        .find(|mark| mark.exists())?;
    let inside = if mark.is_dir() {
        mark
    } else {
        // A second working folder of the same repository.
        let elsewhere = PathBuf::from(read(&mark)?.strip_prefix("gitdir:")?.trim());
        mark.parent()?.join(elsewhere)
    };
    let head = read(&inside.join("HEAD"))?;
    let head = head.trim();
    match head.strip_prefix("ref:") {
        Some(name) => {
            let name = name.trim();
            Some(name.strip_prefix("refs/heads/").unwrap_or(name).to_owned())
        }
        None => head.get(..7).map(str::to_owned),
    }
}

/// A small file, if it is one. Anything else could keep us waiting forever.
fn read(file: &Path) -> Option<String> {
    let facts = fs::metadata(file).ok()?;
    if !facts.is_file() || facts.len() > 4096 {
        return None;
    }
    fs::read_to_string(file).ok()
}

/// The addresses in a text that lead to a server on this computer, the last first.
pub(crate) fn served_in(text: &str) -> impl Iterator<Item = String> {
    let addresses = addresses(text).into_iter().rev();
    addresses.filter_map(|at| {
        let address = &text[at];
        let (scheme, rest) = address.split_once("://")?;
        let (place, page) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let (host, port) = place.rsplit_once(':')?;
        port.parse::<u16>().ok()?;
        // Some servers name every place they listen at, which no browser opens.
        let host = match host {
            "0.0.0.0" | "[::]" => "localhost",
            "localhost" | "127.0.0.1" | "[::1]" => host,
            _ if host.ends_with(".localhost") && !host.contains('@') => host,
            _ => return None,
        };
        Some(format!("{scheme}://{host}:{port}{page}"))
    })
}

/// The last lines above `end`, a row of all of the output, or above its end. None
/// of them stands above `begin`.
pub(crate) fn last_lines(
    terminal: &Terminal,
    begin: u32,
    end: Option<u32>,
) -> Result<String, ghostty_vt::Error> {
    let rows = u32::try_from(terminal.total_rows()?).unwrap_or(u32::MAX);
    let end = end.unwrap_or(rows).min(rows);
    if end <= begin {
        return Ok(String::new());
    }
    let place = |x, y| terminal.grid_ref(Point::Screen(PointCoordinate { x, y }));
    let last_cell = terminal.cols()?.saturating_sub(1);
    let from = end.saturating_sub(ROWS).max(begin);
    let some = Selection::new(place(0, from)?, place(last_cell, end - 1)?, false);
    let options = FormatOptions::new()
        .with_unwrap(true)
        .with_trim(true)
        .with_selection(&some);
    let bytes = terminal.format_selection_alloc(options)?;
    Ok(bytes.map_or_else(String::new, |bytes| {
        String::from_utf8_lossy(&bytes).into_owned()
    }))
}

/// The last lines that say something, above the box of Claude Code if it is
/// there: what stands in it and below is the same all the time.
pub(crate) fn said_last(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    let is_edge = |line: &&str| line.trim_start().starts_with("──────────");
    let near = lines.len().saturating_sub(BOX);
    let mut edges = (near..lines.len()).rev().filter(|at| is_edge(&lines[*at]));
    let end = match (edges.next(), edges.next()) {
        (Some(_), Some(upper)) => upper,
        _ => lines.len(),
    };
    let says = |line: &&&str| line.chars().any(char::is_alphanumeric);
    let last = lines[..end].iter().rev().filter(says).take(TAIL);
    let mut last: Vec<String> = last.map(|line| line.trim().to_owned()).collect();
    last.reverse();
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last_of(text: &str) -> String {
        said_last(text).pop().unwrap_or_default()
    }

    #[test]
    fn the_branch_is_read_from_the_repository_around() {
        let folder = tempfile::tempdir().expect("a folder");
        let site = folder.path().join("site");
        let deep = site.join("src/صفحات");
        fs::create_dir_all(&deep).expect("made");
        fs::create_dir_all(site.join(".git/worktrees/two")).expect("made");
        let head = |place: &str, text: &str| fs::write(site.join(place), text).expect("written");
        assert_eq!(branch_of(&deep), None);
        head(".git/HEAD", "ref: refs/heads/fix/القائمة\n");
        assert_eq!(branch_of(&deep).as_deref(), Some("fix/القائمة"));
        // One commit, without a branch.
        head(".git/HEAD", "0123456789abcdef0123456789abcdef01234567\n");
        assert_eq!(branch_of(&site).as_deref(), Some("0123456"));
        // A second working folder.
        let two = folder.path().join("two");
        fs::create_dir(&two).expect("made");
        let mark = format!("gitdir: {}\n", site.join(".git/worktrees/two").display());
        fs::write(two.join(".git"), mark).expect("written");
        head(".git/worktrees/two/HEAD", "ref: refs/heads/two\n");
        assert_eq!(branch_of(&two).as_deref(), Some("two"));
    }

    #[test]
    fn a_server_on_this_computer_is_known_by_its_address() {
        let of = |text: &str| served_in(text).next().unwrap_or_default();
        let vite = "  ➜  Local:   http://localhost:5173/\n  ➜  Network: http://192.168.1.7:5173/\n";
        assert_eq!(of(vite), "http://localhost:5173/");
        assert_eq!(
            of("Serving HTTP on 0.0.0.0 port 8000 (http://0.0.0.0:8000/) ..."),
            "http://localhost:8000/"
        );
        assert_eq!(of("on https://[::1]:8443/a?b."), "https://[::1]:8443/a?b");
        // The last one counts.
        assert_eq!(
            of("http://localhost:1 is taken, http://127.0.0.1:2"),
            "http://127.0.0.1:2"
        );
        for other in [
            "http://localhost/",
            "https://example.com:8443/",
            "http://localhost:99999/",
            "http://localhost:80@evil.org:1/",
            "localhost:3000",
        ] {
            assert_eq!(of(other), "", "{other}");
        }
    }

    #[test]
    fn the_box_of_claude_says_nothing() {
        let edge = "─".repeat(40);
        let claude = format!("● Done.\n\n✻ Baked for 3s\n\n{edge}\n❯ \n{edge}\n  ? for help\n");
        assert_eq!(last_of(&claude), "✻ Baked for 3s");
        assert_eq!(last_of("one\n  two \n\n ---\n"), "two");
        assert_eq!(last_of(&format!("a title\n{edge}\nthe text")), "the text");
        assert_eq!(last_of(""), "");
    }
}
