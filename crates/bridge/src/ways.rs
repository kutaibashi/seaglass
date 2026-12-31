//! Notices when something is done the long way again and again, and says once that
//! there is a shorter one.

use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};
use std::time::{Duration, Instant};

use crate::ffi::LongWay;
use crate::learned::Learned;

/// Hints don't come one after the other.
const APART: Duration = Duration::from_secs(10 * 60);
/// A place that no count reaches: it was said, or is known.
const SAID: usize = 1000;
/// A command that is worth saving has so many letters.
const LONG: usize = 24;
/// Commands it remembers.
const LAST: usize = 200;

#[derive(Default)]
pub(crate) struct Ways {
    said_at: Option<Instant>,
    /// What ran lately, only as numbers.
    lines: VecDeque<u64>,
    hasher: RandomState,
}

impl Ways {
    /// Something was done the long way. Returns whether to say that there is a
    /// shorter one.
    pub(crate) fn long(&mut self, kind: LongWay, learned: &mut Learned) -> bool {
        let Some((name, enough)) = about(kind) else {
            return false;
        };
        let times = learned.place(name);
        if times >= SAID {
            return false;
        }
        let times = (times + 1).min(enough);
        let rests = self.said_at.is_some_and(|at| at.elapsed() < APART);
        let says = times >= enough && !rests;
        learned.put(name, if says { SAID } else { times });
        if says {
            self.said_at = Some(Instant::now());
        }
        says
    }

    /// Whoever takes the short way knows it.
    pub(crate) fn short(kind: LongWay, learned: &mut Learned) {
        if let Some((name, _)) = about(kind) {
            learned.put(name, SAID);
        }
    }

    /// A command ran. Returns what to say.
    pub(crate) fn ran(&mut self, line: &str, learned: &mut Learned) -> Option<LongWay> {
        let mut words = line.split_whitespace();
        let kind = match (words.next(), words.next()) {
            (Some("claude"), Some("--resume" | "-r")) => LongWay::Resume,
            (Some("git"), Some("diff")) => LongWay::Changes,
            _ if line.chars().count() >= LONG => {
                let line = self.hasher.hash_one(line);
                let again = self.lines.iter().filter(|known| **known == line);
                let often = again.count() >= 2;
                self.lines.push_back(line);
                if self.lines.len() > LAST {
                    self.lines.pop_front();
                }
                if !often {
                    return None;
                }
                LongWay::Saved
            }
            _ => return None,
        };
        self.long(kind, learned).then_some(kind)
    }
}

/// Its name in the file, and after how many times it is said.
fn about(kind: LongWay) -> Option<(&'static str, usize)> {
    Some(match kind {
        LongWay::Copy => ("way: copy", 3),
        LongWay::Paste => ("way: paste", 3),
        LongWay::Sessions => ("way: sessions", 12),
        LongWay::Scroll => ("way: scroll", 4),
        LongWay::Resume => ("way: resume", 2),
        LongWay::Changes => ("way: changes", 4),
        // It counts the times by itself.
        LongWay::Saved => ("way: saved", 1),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shorter_way_is_said_once() {
        let mut learned = Learned::default();
        let mut ways = Ways::default();
        let copy = |ways: &mut Ways, learned: &mut Learned| ways.long(LongWay::Copy, learned);
        assert!(!copy(&mut ways, &mut learned) && !copy(&mut ways, &mut learned));
        assert!(copy(&mut ways, &mut learned));
        for _ in 0..20 {
            assert!(!copy(&mut ways, &mut learned));
        }
        // The next one waits for a while, and then comes with the next occasion.
        for _ in 0..5 {
            assert!(!ways.long(LongWay::Paste, &mut learned));
        }
        ways.said_at = None;
        assert!(ways.long(LongWay::Paste, &mut learned));
    }

    #[test]
    fn who_knows_the_short_way_is_told_nothing() {
        let mut learned = Learned::default();
        let mut ways = Ways::default();
        Ways::short(LongWay::Copy, &mut learned);
        assert!((0..20).all(|_| !ways.long(LongWay::Copy, &mut learned)));
        assert!(!ways.long(LongWay::None, &mut learned));
    }

    #[test]
    fn commands_tell_of_shorter_ways() {
        let mut learned = Learned::default();
        let mut ways = Ways::default();
        let deploy = "rsync -a build/ web:/srv/site/ --delete";
        let mut ran = |ways: &mut Ways, line| ways.ran(line, &mut learned);
        assert_eq!(ran(&mut ways, deploy), None);
        assert_eq!(ran(&mut ways, "ls"), None);
        assert_eq!(ran(&mut ways, deploy), None);
        assert_eq!(ran(&mut ways, deploy), Some(LongWay::Saved));
        assert_eq!(ran(&mut ways, deploy), None);
        ways.said_at = None;
        assert_eq!(ran(&mut ways, "claude --resume"), None);
        assert_eq!(ran(&mut ways, "claude -r"), Some(LongWay::Resume));
        ways.said_at = None;
        for _ in 0..3 {
            assert_eq!(ran(&mut ways, "git diff --stat"), None);
        }
        assert_eq!(ran(&mut ways, "git diff"), Some(LongWay::Changes));
        for _ in 0..9 {
            assert_eq!(ran(&mut ways, "ls -la"), None);
        }
    }
}
