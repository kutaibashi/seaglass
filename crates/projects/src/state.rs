//! How a session stands, and when that is worth an alert.

use std::time::{Duration, Instant};

use claude::Activity;
use grid::Report;

/// Commands that ran for less than this end without an alert.
const LONG: Duration = Duration::from_secs(15);

/// How a session stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// An AI waits for a permission or an answer.
    NeedsYou,
    /// The last command ended with an error.
    Failed,
    /// Something is running.
    Working,
    /// Something ended that nobody has seen yet.
    Finished,
    /// Nothing is running.
    #[default]
    Idle,
}

/// Something the person should hear about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    /// An AI waits for a permission or an answer.
    NeedsYou,
    /// An AI has finished its reply.
    ReplyFinished,
    /// A long command ended.
    CommandFinished,
    /// A long command failed, with this code.
    CommandFailed(i32),
}

/// What is known about a session at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    /// What the program in front says about its work.
    pub report: Option<&'a Report>,
    /// An AI is in front, and what it says otherwise, if anything.
    pub assistant: Option<Option<Activity>>,
    /// The shell runs a command.
    pub running: bool,
    /// How many commands have ended.
    pub ended: u64,
    /// How the last of them ended.
    pub last_code: Option<i32>,
    /// How long it ran.
    pub took: Duration,
    /// The person can see the session now.
    pub seen: bool,
    /// The moment.
    pub now: Instant,
}

/// What a program says it does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Quiet,
    Working,
    Waiting,
    Done,
    Broken,
}

/// Follows one session.
#[derive(Clone, Debug)]
pub struct Tracker {
    state: State,
    since: Instant,
    phase: Phase,
    ended: u64,
    assistant: bool,
    known: bool,
    failed: bool,
    finished: bool,
    reply: bool,
    done: bool,
}

impl Tracker {
    /// Begins with a session where nothing has happened.
    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            state: State::Idle,
            since: now,
            phase: Phase::Quiet,
            ended: 0,
            assistant: false,
            known: false,
            failed: false,
            finished: false,
            reply: false,
            done: false,
        }
    }

    /// Takes in what is known now. Returns what the person should hear about.
    pub fn update(&mut self, facts: &Facts<'_>) -> Option<Alert> {
        let mut alert = None;
        let was_assistant = std::mem::replace(&mut self.assistant, facts.assistant.is_some());
        if std::mem::replace(&mut self.ended, facts.ended) != facts.ended {
            alert = self.command_ended(facts, was_assistant);
        }
        if facts.running {
            self.failed = false;
        }
        let phase = phase(facts);
        let before = std::mem::replace(&mut self.phase, phase);
        let was_busy = matches!(before, Phase::Working | Phase::Waiting);
        match phase {
            Phase::Working | Phase::Waiting => {
                self.finished = false;
                self.done = false;
            }
            Phase::Done | Phase::Broken if was_busy && self.assistant => {
                self.finished = true;
                self.reply = true;
                self.done = true;
                alert = Some(Alert::ReplyFinished);
            }
            _ => {}
        }
        // It says so itself, also to a window that was not there then.
        self.done |= phase == Phase::Done && facts.report.is_some();
        self.done &= self.assistant;
        if phase == Phase::Waiting && before != Phase::Waiting {
            alert = Some(Alert::NeedsYou);
        }
        self.known = matches!(facts.assistant, Some(activity)
            if activity.is_some() || facts.report.is_some());
        if facts.seen {
            self.finished = false;
        }
        let state = if phase == Phase::Waiting {
            State::NeedsYou
        } else if phase == Phase::Working || (facts.running && !self.assistant) {
            State::Working
        } else if self.failed || phase == Phase::Broken {
            State::Failed
        } else if self.finished {
            State::Finished
        } else {
            State::Idle
        };
        if state != self.state {
            self.state = state;
            self.since = facts.now;
        }
        alert.filter(|_| !facts.seen)
    }

    fn command_ended(&mut self, facts: &Facts<'_>, was_assistant: bool) -> Option<Alert> {
        // Stopped with Ctrl+C, by a pipe that closed, or put aside with Ctrl+Z.
        let code = facts
            .last_code
            .filter(|code| !matches!(code, 0 | 130 | 141 | 148));
        self.failed = code.is_some();
        // Whoever leaves an AI knows that it ended.
        self.finished = !was_assistant;
        self.reply = false;
        (facts.took >= LONG && !was_assistant)
            .then(|| code.map_or(Alert::CommandFinished, Alert::CommandFailed))
    }

    /// How the session stands.
    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }

    /// Since when it stands like this.
    #[must_use]
    pub fn since(&self) -> Instant {
        self.since
    }

    /// Whether something ended here that the person has not seen yet. It may have
    /// failed.
    #[must_use]
    pub fn unread(&self) -> bool {
        self.finished
    }

    /// Whether an AI has finished its reply and was asked nothing since, also if
    /// the person has seen it.
    #[must_use]
    pub fn done(&self) -> bool {
        self.done
    }

    /// Whether an AI is in front and says what it does.
    #[must_use]
    pub fn assistant_known(&self) -> bool {
        self.known
    }

    /// Whether it was a reply that finished, not a command.
    #[must_use]
    pub fn reply(&self) -> bool {
        self.reply
    }
}

fn phase(facts: &Facts<'_>) -> Phase {
    let activity = facts.assistant.flatten();
    let said = facts.report.map(|report| report.state);
    if activity == Some(Activity::Waiting) || said == Some(grid::State::Blocked) {
        return Phase::Waiting;
    }
    match said {
        Some(grid::State::Working) => Phase::Working,
        // Results of a program that is gone stay in the terminal.
        Some(_) if facts.assistant.is_none() => Phase::Quiet,
        Some(grid::State::Done) => Phase::Done,
        Some(grid::State::Error) => Phase::Broken,
        Some(_) => Phase::Quiet,
        // Its file doesn't tell a reply from one that was stopped.
        None => match activity {
            Some(Activity::Busy) => Phase::Working,
            Some(Activity::Idle | Activity::Shell) => Phase::Done,
            _ => Phase::Quiet,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One session, told what happens to it.
    struct Told {
        tracker: Tracker,
        report: Option<Report>,
        claude: Option<Option<Activity>>,
        running: bool,
        ended: u64,
        last_code: Option<i32>,
        took: Duration,
        seen: bool,
        now: Instant,
    }

    impl Told {
        fn new() -> Self {
            let now = Instant::now();
            Self {
                tracker: Tracker::new(now),
                report: None,
                claude: None,
                running: false,
                ended: 0,
                last_code: None,
                took: Duration::ZERO,
                seen: false,
                now,
            }
        }

        fn claude() -> Self {
            Self {
                claude: Some(None),
                running: true,
                ..Self::new()
            }
        }

        fn look(&mut self) -> (State, Option<Alert>) {
            self.now += Duration::from_secs(1);
            let alert = self.tracker.update(&Facts {
                report: self.report.as_ref(),
                assistant: self.claude,
                running: self.running,
                ended: self.ended,
                last_code: self.last_code,
                took: self.took,
                seen: self.seen,
                now: self.now,
            });
            (self.tracker.state(), alert)
        }

        fn says(&mut self, state: grid::State) -> (State, Option<Alert>) {
            self.report = Some(Report {
                id: String::new(),
                state,
                kind: None,
                app: "claude-code".into(),
                title: String::new(),
                message: String::new(),
            });
            self.look()
        }

        fn writes(&mut self, activity: Activity) -> (State, Option<Alert>) {
            self.claude = Some(Some(activity));
            self.look()
        }

        fn command(&mut self, code: i32, seconds: u64) -> (State, Option<Alert>) {
            self.claude = None;
            self.running = false;
            self.ended += 1;
            self.last_code = Some(code);
            self.took = Duration::from_secs(seconds);
            self.look()
        }
    }

    #[test]
    fn a_question_is_known_from_either_source() {
        let mut told = Told::claude();
        told.says(grid::State::Working);
        assert_eq!(
            told.says(grid::State::Blocked),
            (State::NeedsYou, Some(Alert::NeedsYou))
        );
        let mut told = Told::claude();
        told.says(grid::State::Working);
        assert_eq!(
            told.writes(Activity::Waiting),
            (State::NeedsYou, Some(Alert::NeedsYou))
        );
    }

    #[test]
    fn a_question_keeps_the_moment_it_began() {
        let mut told = Told::claude();
        told.says(grid::State::Blocked);
        let since = told.tracker.since();
        assert_eq!(told.writes(Activity::Waiting), (State::NeedsYou, None));
        assert_eq!(told.look(), (State::NeedsYou, None));
        assert_eq!(told.tracker.since(), since);
    }

    #[test]
    fn a_reply_that_ended_unseen_is_finished_until_seen() {
        let mut told = Told::claude();
        assert_eq!(told.says(grid::State::Working), (State::Working, None));
        assert_eq!(
            told.says(grid::State::Done),
            (State::Finished, Some(Alert::ReplyFinished))
        );
        assert!(told.tracker.reply());
        assert_eq!(told.look(), (State::Finished, None));
        told.seen = true;
        assert_eq!(told.look(), (State::Idle, None));
        told.seen = false;
        assert_eq!(told.look(), (State::Idle, None));
    }

    #[test]
    fn a_reply_that_ended_in_sight_needs_no_word() {
        let mut told = Told::claude();
        told.seen = true;
        told.says(grid::State::Working);
        assert_eq!(told.says(grid::State::Done), (State::Idle, None));
        assert_eq!(told.says(grid::State::Blocked), (State::NeedsYou, None));
    }

    #[test]
    fn a_reply_that_was_stopped_finishes_nothing() {
        let mut told = Told::claude();
        told.says(grid::State::Working);
        assert_eq!(told.says(grid::State::Idle), (State::Idle, None));
        assert!(!told.tracker.done());
    }

    #[test]
    fn a_finished_reply_stays_so_until_the_next_work() {
        for seen in [true, false] {
            let mut told = Told::claude();
            told.seen = seen;
            assert_eq!(told.writes(Activity::Idle), (State::Idle, None));
            assert!(!told.tracker.done(), "nothing was asked yet");
            told.writes(Activity::Busy);
            assert!(!told.tracker.done());
            told.writes(Activity::Idle);
            assert!(told.tracker.done());
            told.seen = true;
            assert_eq!(told.look(), (State::Idle, None));
            assert!(told.tracker.done() && !told.tracker.unread());
            told.writes(Activity::Busy);
            assert!(!told.tracker.done());
        }
        // A window that comes later knows it from the report.
        let mut told = Told::claude();
        told.seen = true;
        assert_eq!(told.says(grid::State::Done), (State::Idle, None));
        assert!(told.tracker.done());
        told.claude = None;
        told.look();
        assert!(!told.tracker.done(), "the AI has gone");
    }

    #[test]
    fn the_file_alone_is_enough() {
        let mut told = Told::claude();
        assert_eq!(told.writes(Activity::Idle), (State::Idle, None));
        assert_eq!(told.writes(Activity::Busy), (State::Working, None));
        assert_eq!(told.writes(Activity::Waiting).0, State::NeedsYou);
        assert_eq!(told.writes(Activity::Busy), (State::Working, None));
        assert_eq!(
            told.writes(Activity::Shell),
            (State::Finished, Some(Alert::ReplyFinished))
        );
        assert!(told.tracker.assistant_known());
    }

    #[test]
    fn a_file_that_lags_behind_changes_nothing() {
        let mut told = Told::claude();
        told.writes(Activity::Busy);
        told.says(grid::State::Working);
        assert_eq!(told.says(grid::State::Done).0, State::Finished);
        assert_eq!(told.writes(Activity::Busy), (State::Finished, None));
        assert_eq!(told.writes(Activity::Idle), (State::Finished, None));
    }

    #[test]
    fn a_failure_stays_until_the_next_command() {
        let mut told = Told::new();
        assert_eq!(told.command(1, 1), (State::Failed, None));
        told.seen = true;
        assert_eq!(told.look(), (State::Failed, None));
        told.running = true;
        assert_eq!(told.look(), (State::Working, None));
        assert_eq!(told.command(0, 1), (State::Idle, None));
    }

    #[test]
    fn a_stopped_command_is_no_failure() {
        for code in [130, 141, 148] {
            assert_eq!(told_after(code), State::Finished, "{code}");
        }
        assert_eq!(told_after(143), State::Failed);
    }

    fn told_after(code: i32) -> State {
        Told::new().command(code, 1).0
    }

    #[test]
    fn only_long_commands_give_an_alert() {
        let mut told = Told::new();
        assert_eq!(told.command(0, 14), (State::Finished, None));
        assert!(!told.tracker.reply());
        assert_eq!(told.command(0, 15).1, Some(Alert::CommandFinished));
        assert_eq!(told.command(2, 60).1, Some(Alert::CommandFailed(2)));
        told.seen = true;
        assert_eq!(told.command(2, 60), (State::Failed, None));
    }

    #[test]
    fn short_commands_between_two_looks_are_not_lost() {
        let mut told = Told::new();
        told.ended += 1;
        assert_eq!(told.command(1, 0).0, State::Failed);
        told.ended += 1;
        assert_eq!(told.command(0, 0).0, State::Finished);
    }

    #[test]
    fn leaving_claude_gives_no_alert() {
        let mut told = Told::claude();
        told.says(grid::State::Working);
        told.says(grid::State::Done);
        assert_eq!(told.command(0, 4000), (State::Idle, None));
        // What it said last is still there, and a command runs now.
        told.running = true;
        assert_eq!(told.look(), (State::Working, None));
        told.running = false;
        told.claude = Some(None);
        assert_eq!(told.look(), (State::Idle, None));
    }

    #[test]
    fn a_claude_that_says_nothing_is_idle_and_unknown() {
        let mut told = Told::claude();
        assert_eq!(told.look(), (State::Idle, None));
        assert!(!told.tracker.assistant_known());
        told.says(grid::State::Idle);
        assert!(told.tracker.assistant_known());
    }
}
