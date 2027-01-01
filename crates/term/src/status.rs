//! What the programs in one terminal last said about their work.

use grid::{Report, State};

use crate::signals::Signal;

/// More pieces of work than this are not remembered.
const MOST: usize = 256;

/// The last report about each piece of work.
#[derive(Debug, Default)]
pub struct Records {
    /// The most recently updated one is last.
    reports: Vec<Report>,
}

impl Records {
    /// Takes in one signal.
    pub fn apply(&mut self, signal: &Signal) {
        match signal {
            Signal::Status(report) => {
                self.reports.retain(|known| known.id != report.id);
                if self.reports.len() == MOST {
                    self.reports.remove(0);
                }
                self.reports.push(report.clone());
            }
            Signal::StatusClear { id } => {
                self.reports.retain(|known| !is_at_or_below(&known.id, id));
            }
            Signal::PromptStarted => self.work_is_over(),
            // Whatever is left is from a program that is gone.
            Signal::Reset | Signal::CommandStarted(_) => self.reports.clear(),
            Signal::StatusQuery
            | Signal::ProgramOrdersText(_)
            | Signal::CommandEnded(_)
            | Signal::Message(_)
            | Signal::Progress(_) => {}
        }
    }

    /// The program ended, or the shell asks for the next command: what was
    /// going on no longer is. Results stay until somebody has seen them.
    pub fn work_is_over(&mut self) {
        self.reports
            .retain(|report| matches!(report.state, State::Done | State::Error));
    }

    /// What the program said about itself as a whole.
    #[must_use]
    pub fn root(&self) -> Option<Report> {
        self.reports
            .iter()
            .find(|report| report.id.is_empty())
            .cloned()
    }

    /// Whether the program says that it works now.
    pub(crate) fn works(&self) -> bool {
        self.stands(State::Working)
    }

    /// Whether it is in the middle of something: it works, or asks about that.
    pub(crate) fn is_at_it(&self) -> bool {
        self.works() || self.stands(State::Blocked)
    }

    fn stands(&self, state: State) -> bool {
        let mut root = self.reports.iter().filter(|report| report.id.is_empty());
        root.any(|report| report.state == state)
    }

    /// Every report as it came, for another one of these.
    pub(crate) fn own(self) -> impl Iterator<Item = Report> {
        self.reports.into_iter()
    }

    /// Every report, the most recently updated last.
    pub fn all(&self) -> impl Iterator<Item = Report> {
        self.reports.iter().map(|report| Report {
            app: self.app_of(report).to_owned(),
            ..report.clone()
        })
    }

    /// The program's name, from the nearest report above that has one.
    fn app_of<'a>(&'a self, report: &'a Report) -> &'a str {
        self.reports
            .iter()
            .filter(|above| !above.app.is_empty() && is_at_or_below(&report.id, &above.id))
            .max_by_key(|above| above.id.len())
            .map_or("", |above| &above.app)
    }
}

/// Whether `id` is `top` or a part of it. The empty name is above everything.
fn is_at_or_below(id: &str, top: &str) -> bool {
    match id.strip_prefix(top) {
        Some(rest) => top.is_empty() || rest.is_empty() || rest.starts_with('/'),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(id: &str, state: State) -> Report {
        Report {
            id: id.to_owned(),
            state,
            kind: None,
            app: String::new(),
            title: String::new(),
            message: String::new(),
        }
    }

    fn records(reports: impl IntoIterator<Item = Report>) -> Records {
        let mut records = Records::default();
        for report in reports {
            records.apply(&Signal::Status(report));
        }
        records
    }

    fn ids(records: &Records) -> Vec<String> {
        records.all().map(|report| report.id).collect()
    }

    #[test]
    fn a_report_replaces_its_record_whole() {
        let first = Report {
            message: "first".to_owned(),
            ..report("", State::Working)
        };
        let second = report("", State::Idle);
        assert_eq!(records([first, second.clone()]).root(), Some(second));
    }

    #[test]
    fn clear_removes_the_record_and_those_below() {
        let mut records =
            records(["build", "build/test", "builder", "deploy"].map(|id| report(id, State::Done)));
        let id = "build".to_owned();
        records.apply(&Signal::StatusClear { id });
        assert_eq!(ids(&records), ["builder", "deploy"]);
        let id = String::new();
        records.apply(&Signal::StatusClear { id });
        assert_eq!(ids(&records), [""; 0]);
    }

    #[test]
    fn a_new_prompt_keeps_only_results() {
        let mut records = records([
            report("a", State::Working),
            report("b", State::Blocked),
            report("c", State::Idle),
            report("d", State::Done),
            report("e", State::Error),
        ]);
        records.apply(&Signal::PromptStarted);
        assert_eq!(ids(&records), ["d", "e"]);
    }

    #[test]
    fn a_child_without_a_name_takes_its_nearest_parents() {
        let named = |id: &str, app: &str| Report {
            app: app.to_owned(),
            ..report(id, State::Working)
        };
        let records = records([
            named("", "claude-code"),
            named("a", "cargo"),
            named("a/b/c", ""),
            named("x/y", ""),
            named("z", "git"),
        ]);
        let apps: Vec<String> = records.all().map(|report| report.app).collect();
        assert_eq!(
            apps,
            ["claude-code", "cargo", "cargo", "claude-code", "git"]
        );
    }

    #[test]
    fn forgets_the_oldest_of_more_than_256() {
        let many = (0..256).map(|i| report(&format!("r{i}"), State::Done));
        let again = report("r0", State::Error);
        let records = records(many.chain([again, report("new", State::Done)]));
        let ids = ids(&records);
        assert_eq!(ids.len(), 256);
        assert!(!ids.contains(&"r1".to_owned()));
        assert_eq!(ids[254..], ["r0", "new"]);
    }

    #[test]
    fn a_full_reset_forgets_everything() {
        let mut records = records([report("", State::Done)]);
        records.apply(&Signal::Reset);
        assert_eq!(records.root(), None);
    }
}
