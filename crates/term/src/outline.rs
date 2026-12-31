//! All of the output by commands: what each printed, to fold it away.

use ghostty_vt::{Error, Terminal};

use crate::commands::is_output;
use crate::ran::Commands;
use crate::search::each_line;

/// One command and what it printed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    /// Where its prompt begins, in all of the output.
    pub row: u32,
    /// What was typed. Empty for what stands above the first command that is
    /// known, and for one that the person keeps to themselves.
    pub line: String,
    /// It ended with a fault.
    pub failed: bool,
    /// Every line it printed, with the row where that begins.
    pub lines: Vec<(u32, String)>,
}

/// Every command there is, from the top. What stands above the first one comes
/// before it, if there is anything.
pub(crate) fn outline(
    terminal: &Terminal,
    commands: &Commands,
    turns: Option<bool>,
) -> Result<Vec<Section>, Error> {
    let mut known = commands.sections()?.into_iter().peekable();
    let mut sections = vec![Section::default()];
    let mut prints = Ok(());
    each_line(terminal, turns, |rows, line| {
        let Some(&(row, _)) = rows.first() else {
            return;
        };
        while let Some(next) = known.next_if(|next| next.row <= row) {
            sections.push(next);
        }
        let is_printed = is_output(terminal, row);
        if let (Ok(true), Some(section)) = (&is_printed, sections.last_mut()) {
            section.lines.push((row, line.trim_end().to_owned()));
        }
        if let Err(error) = is_printed {
            prints = Err(error);
        }
    })?;
    prints?;
    for section in &mut sections {
        while section.lines.pop_if(|(_, line)| line.is_empty()).is_some() {}
    }
    if sections[0].lines.is_empty() {
        sections.remove(0);
    }
    Ok(sections)
}
