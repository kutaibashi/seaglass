//! Remembers which commands ran, how they ended, and where they stand in the
//! output.

use std::collections::VecDeque;
use std::time::{Duration, SystemTime};

use ghostty_vt::screen::TrackedGridRef;
use ghostty_vt::{Error, Terminal};
use grid::{Failed, OnTop};

use crate::listings::{cursor, row_of, track};
use crate::mouse::is_full_screen;
use crate::outline::Section;

/// Older ones are forgotten.
const MOST: usize = 500;

struct Command {
    /// Where its prompt begins. It moves with its text.
    prompt: TrackedGridRef,
    /// What was typed. Empty when the person keeps it to themselves.
    line: String,
    at: SystemTime,
    /// How it ended, and after how long.
    end: Option<(Option<i32>, Duration)>,
}

impl Command {
    /// The code it failed with. One that the person stopped or put aside has not
    /// failed, nor has one whose reader went away.
    fn failure(&self) -> Option<(i32, Duration)> {
        let (code, took) = self.end?;
        code.filter(|code| !matches!(code, 0 | 130 | 141 | 148))
            .map(|code| (code, took))
    }
}

#[derive(Default)]
pub(crate) struct Commands {
    all: VecDeque<Command>,
}

impl Commands {
    /// A command starts whose prompt is there.
    pub(crate) fn started(
        &mut self,
        terminal: &Terminal,
        prompt: &TrackedGridRef,
        line: &str,
        at: SystemTime,
    ) -> Result<(), Error> {
        let Some(row) = row_of(prompt)? else {
            return Ok(());
        };
        if self.all.len() == MOST {
            self.all.pop_front();
        }
        self.all.push_back(Command {
            prompt: track(terminal, row)?,
            line: line.to_owned(),
            at,
            end: None,
        });
        Ok(())
    }

    /// The last one has ended.
    pub(crate) fn ended(&mut self, code: Option<i32>, now: SystemTime) {
        if let Some(command) = self.all.back_mut().filter(|last| last.end.is_none()) {
            let took = now.duration_since(command.at).unwrap_or_default();
            command.end = Some((code, took));
        }
    }

    /// Where the last one began, if it failed.
    pub(crate) fn last_failure(&self) -> Option<&TrackedGridRef> {
        let last = self.all.back()?;
        last.failure().map(|_| &last.prompt)
    }

    /// A prompt appears. Whatever was at or below it has been wiped away.
    pub(crate) fn prompt(&mut self, terminal: &Terminal) -> Result<(), Error> {
        let (prompt, _) = cursor(terminal)?;
        self.all.retain(|command| {
            row_of(&command.prompt).is_ok_and(|row| row.is_some_and(|row| row < prompt))
        });
        Ok(())
    }

    /// All of them from the top, without what they printed.
    pub(crate) fn sections(&self) -> Result<Vec<Section>, Error> {
        let mut sections = Vec::with_capacity(self.all.len());
        for command in &self.all {
            if let Some(row) = row_of(&command.prompt)? {
                sections.push(Section {
                    row,
                    line: command.line.clone(),
                    failed: command.failure().is_some(),
                    lines: Vec::new(),
                });
            }
        }
        Ok(sections)
    }

    /// Those that failed, from the top.
    pub(crate) fn failed(&self, terminal: &Terminal) -> Result<Vec<Failed>, Error> {
        let mut failed = Vec::new();
        if is_full_screen(terminal)? {
            return Ok(failed);
        }
        for command in &self.all {
            if let Some((code, took)) = command.failure()
                && let Some(row) = row_of(&command.prompt)?
            {
                failed.push(Failed {
                    row,
                    code,
                    at: command.at,
                    took,
                });
            }
        }
        Ok(failed)
    }

    /// The command whose output fills the first visible row, when its own row is
    /// above. `prompt` is the last prompt.
    pub(crate) fn on_top(
        &self,
        terminal: &Terminal,
        prompt: Option<&TrackedGridRef>,
    ) -> Result<Option<OnTop>, Error> {
        if is_full_screen(terminal)? {
            return Ok(None);
        }
        let top = u32::try_from(terminal.scrollbar()?.offset).unwrap_or(u32::MAX);
        // They stand in the order in which they ran.
        let after = (self.all).partition_point(|command| {
            row_of(&command.prompt).is_ok_and(|row| row.is_none_or(|row| row < top))
        });
        let begins_here = |place: &TrackedGridRef| row_of(place).map(|row| row == Some(top));
        if let Some(next) = self.all.get(after)
            && begins_here(&next.prompt)?
        {
            return Ok(None);
        }
        if let Some(prompt) = prompt
            && begins_here(prompt)?
        {
            return Ok(None);
        }
        let Some(command) = after.checked_sub(1).and_then(|at| self.all.get(at)) else {
            return Ok(None);
        };
        let line = command.line.lines().next().unwrap_or_default();
        Ok(row_of(&command.prompt)?
            .filter(|_| !line.trim().is_empty())
            .map(|row| OnTop {
                row,
                line: line.to_owned(),
            }))
    }
}
