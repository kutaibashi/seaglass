//! What the person knows by now, so that it isn't explained for ever.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// After so many times, it is known.
const ENOUGH: u32 = 5;

/// How often commands went well and hints were seen, by their names. It is kept
/// in a file of its own, and losing it only means some explanations again.
#[derive(Debug, Default)]
pub(crate) struct Learned {
    file: Option<PathBuf>,
    times: BTreeMap<String, u32>,
    changed: bool,
}

impl Learned {
    pub(crate) fn open(file: PathBuf) -> Self {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let times = text.lines().filter_map(|line| {
            let (times, name) = line.split_once(' ')?;
            Some((name.to_owned(), times.parse().ok()?))
        });
        Self {
            times: times.collect(),
            file: Some(file),
            changed: false,
        }
    }

    pub(crate) fn knows(&self, name: &str) -> bool {
        self.times.get(name).is_some_and(|times| *times >= ENOUGH)
    }

    pub(crate) fn seen(&mut self, name: &str) {
        let times = self.times.entry(name.to_owned()).or_default();
        // More would only write the file again and again.
        if *times < ENOUGH {
            *times += 1;
            self.changed = true;
        }
    }

    /// How far somebody got, by a name that nothing else has.
    pub(crate) fn place(&self, name: &str) -> usize {
        self.times.get(name).map_or(0, |times| *times as usize)
    }

    pub(crate) fn put(&mut self, name: &str, place: usize) {
        let place = u32::try_from(place).unwrap_or_default();
        self.changed |= self.times.insert(name.to_owned(), place) != Some(place);
    }

    /// Everything is explained again.
    pub(crate) fn forget(&mut self) {
        self.changed |= !self.times.is_empty();
        self.times.clear();
    }

    /// Writes it down, if there is something new. That it fails harms nobody.
    pub(crate) fn save(&mut self) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        let Some(file) = &self.file else {
            return;
        };
        let lines = (self.times.iter()).map(|(name, times)| format!("{times} {name}\n"));
        let _lost = crate::desk::replace(file, lines.collect::<String>().as_bytes()).is_err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_seen_often_is_known_also_next_time() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("learned");
        let mut learned = Learned::open(file.clone());
        for _ in 0..4 {
            learned.seen("git commit");
        }
        assert!(!learned.knows("git commit"));
        learned.save();
        let mut learned = Learned::open(file.clone());
        learned.seen("git commit");
        assert!(learned.knows("git commit") && !learned.knows("git"));
        learned.save();
        let mut learned = Learned::open(file);
        assert!(learned.knows("git commit"));
        learned.forget();
        assert!(!learned.knows("git commit"));
    }

    #[test]
    fn a_damaged_file_harms_nothing() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("learned");
        std::fs::write(&file, "x\n9 ls\nmany cd\n\n").expect("written");
        let learned = Learned::open(file);
        assert!(learned.knows("ls") && !learned.knows("cd"));
    }
}
