//! What the person chooses in the search, so that it comes sooner the next time.
//! It stays on this computer.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::ffi::ChosenData;

/// After so many seconds, a choice counts half as much.
const HALF: f64 = 14.0 * 24.0 * 60.0 * 60.0;
/// The least chosen of more are forgotten.
const MOST: usize = 500;

/// How much each thing counts, and when that was worked out.
#[derive(Clone, Copy, Debug)]
struct Weight {
    much: f64,
    at: i64,
}

impl Weight {
    fn now(self, now: i64) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "a few years in seconds")]
        let since = now.saturating_sub(self.at).max(0) as f64;
        self.much * (-since / HALF).exp2()
    }
}

/// Kept in a file of its own. Losing it only changes the order of a list.
#[derive(Debug)]
pub(crate) struct Chosen {
    file: PathBuf,
    known: BTreeMap<String, Weight>,
}

impl Chosen {
    pub(crate) fn open(file: PathBuf) -> Self {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let known = text.lines().filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let much = parts.next()?.parse().ok().filter(|much| *much > 0.0)?;
            let at = parts.next()?.parse().ok()?;
            Some((parts.next()?.to_owned(), Weight { much, at }))
        });
        Self {
            known: known.collect(),
            file,
        }
    }

    pub(crate) fn chose(&mut self, name: &str, now: i64) {
        if name.is_empty() || name.contains(char::is_control) {
            return;
        }
        let much = self.known.get(name).map_or(0.0, |known| known.now(now)) + 1.0;
        let new = Weight { much, at: now };
        self.known.insert(name.to_owned(), new);
        if self.known.len() > MOST {
            let least = (self.known.iter())
                .filter(|(known, _)| *known != name)
                .min_by(|one, other| one.1.now(now).total_cmp(&other.1.now(now)))
                .map(|(known, _)| known.clone());
            if let Some(least) = least {
                self.known.remove(&least);
            }
        }
        self.save();
    }

    pub(crate) fn list(&self, now: i64) -> Vec<ChosenData> {
        let one = |(name, weight): (&String, &Weight)| ChosenData {
            name: name.clone(),
            weight: weight.now(now),
        };
        self.known.iter().map(one).collect()
    }

    pub(crate) fn forget(&mut self) {
        self.known.clear();
        self.save();
    }

    fn save(&self) {
        let mut text = String::new();
        for (name, weight) in &self.known {
            text += &format!("{:.4}\t{}\t{name}\n", weight.much, weight.at);
        }
        let _lost = crate::desk::replace(&self.file, text.as_bytes()).is_err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEEK: i64 = 7 * 24 * 60 * 60;

    #[test]
    fn what_was_chosen_counts_less_with_time() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("chosen");
        let mut chosen = Chosen::open(file.clone());
        let of = |chosen: &Chosen, name: &str, now| {
            let mut list = chosen.list(now).into_iter();
            list.find(|one| one.name == name)
                .map_or(0.0, |one| one.weight)
        };
        for _ in 0..3 {
            chosen.chose("إعداد glass", 0);
        }
        chosen.chose("act", 4 * WEEK);
        chosen.chose("bad\nname", 0);
        let mut chosen = Chosen::open(file.clone());
        assert_eq!(chosen.list(0).len(), 2);
        assert!((of(&chosen, "إعداد glass", 0) - 3.0).abs() < 0.001);
        assert!((of(&chosen, "إعداد glass", 2 * WEEK) - 1.5).abs() < 0.001);
        assert!(of(&chosen, "act", 4 * WEEK) > of(&chosen, "إعداد glass", 4 * WEEK));
        for number in 0..600 {
            chosen.chose(&format!("n{number}"), 4 * WEEK);
        }
        assert_eq!(chosen.list(0).len(), MOST);
        chosen.forget();
        assert!(Chosen::open(file).list(0).is_empty());
    }

    #[test]
    fn a_damaged_file_harms_nothing() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("chosen");
        std::fs::write(&file, "x\nNaN\t1\ta\n-1\t1\tb\n1\t1\tc\n2\t3\n").expect("written");
        let names: Vec<_> = (Chosen::open(file).list(1).into_iter())
            .map(|one| one.name)
            .collect();
        assert_eq!(names, ["c"]);
    }
}
