//! What there is, and in which order.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::texts::{SavedText, TextKind};

/// This many sessions fit side by side.
pub const MOST_BESIDE: usize = 4;

/// Names a project for as long as it exists. Never used again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProjectId(pub u32);

/// Names a session for as long as it exists. Never used again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SessionId(pub u32);

/// A folder the person works in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Its number.
    pub id: ProjectId,
    /// What the sidebar calls it.
    pub name: String,
    /// The folder.
    #[serde(with = "path")]
    pub folder: PathBuf,
    /// Output of its sessions is kept for the next time.
    #[serde(default = "yes")]
    pub keeps: bool,
    /// The folder of the Claude Code account its sessions use. Without one, it
    /// is up to the shell.
    #[serde(default, with = "path_or_none")]
    pub account: Option<PathBuf>,
    /// The colour beside its name, counted from 1, or 0 for none.
    #[serde(default)]
    pub colour: u8,
    /// Its sessions are not listed below it.
    #[serde(default)]
    pub folded: bool,
}

/// How many colours there are to choose from.
pub const COLOURS: u8 = 6;

/// A conversation with an AI that can go on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    /// The command of its program. Empty for Claude Code.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub assistant: String,
    /// The folder where that keeps its things: with Claude Code, the one of the
    /// account it belongs to.
    #[serde(with = "path")]
    pub account: PathBuf,
    /// The folder it is about.
    #[serde(with = "path")]
    pub folder: PathBuf,
    /// Its name there.
    pub id: String,
    /// What it is about, in a few words.
    #[serde(default)]
    pub topic: String,
}

/// One session, running or not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// Its number.
    pub id: SessionId,
    /// Where it belongs. `None` is "Other".
    pub project: Option<ProjectId>,
    /// The name the person gave it.
    #[serde(default)]
    pub name: Option<String>,
    /// The folder it was started in.
    #[serde(with = "path")]
    pub start: PathBuf,
    /// The folder it is in now.
    #[serde(with = "path")]
    pub folder: PathBuf,
    /// The command that runs, for the next time.
    #[serde(default)]
    pub running: Option<String>,
    /// The conversation that runs, for the next time.
    #[serde(default, rename = "claude")]
    pub talk: Option<Conversation>,
}

/// How the window looked last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    /// Width and height, unless it was never changed.
    pub size: Option<(u32, u32)>,
    /// It filled the screen.
    pub maximised: bool,
    /// The size of the letters in points, unless it is the one in the settings.
    pub text_size: Option<f64>,
    /// The size in the settings when it was chosen. Another one there ends it.
    pub zoomed_from: Option<f64>,
    /// The person closed the sidebar.
    pub sidebar_hidden: bool,
    /// How wide it is, unless that was never changed.
    pub sidebar_width: Option<u32>,
    /// The sessions without a project are not listed.
    pub others_folded: bool,
    /// The conversations that are not open are not listed.
    pub earlier_folded: bool,
}

/// Where the lines between sessions side by side are.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lines {
    /// What the first column has of the width.
    pub across: f64,
    /// What the upper row has of the height.
    pub down: f64,
}

impl Default for Lines {
    fn default() -> Self {
        Self {
            across: 0.5,
            down: 0.5,
        }
    }
}

impl Lines {
    /// Leaves room for everybody.
    fn mended(self) -> Self {
        let share = |share: f64| {
            if share.is_finite() {
                share.clamp(0.1, 0.9)
            } else {
                0.5
            }
        };
        Self {
            across: share(self.across),
            down: share(self.down),
        }
    }
}

/// The lines of one group, which is known by any one of its sessions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct GroupLines {
    of: SessionId,
    #[serde(flatten)]
    lines: Lines,
}

/// A session that was closed, and where it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    place: Place,
    /// The one after it in the list of its project.
    before: Option<SessionId>,
    /// Those that showed together, with itself.
    together: Vec<SessionId>,
    lines: Lines,
}

impl Closed {
    /// Its number.
    #[must_use]
    pub fn id(&self) -> SessionId {
        self.place.id
    }
}

/// Everything that comes back the next time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    projects: Vec<Project>,
    sessions: Vec<Place>,
    /// Sessions that show together, two to four each.
    beside: Vec<Vec<SessionId>>,
    /// Where the lines between them are, unless all have the same room.
    lines: Vec<GroupLines>,
    /// The one of them that has the whole place for now.
    #[serde(skip)]
    whole: Option<SessionId>,
    /// Those in windows of their own. The next time, all are in this one again.
    #[serde(skip)]
    apart: Vec<SessionId>,
    /// The one that comes down from the upper edge.
    dropped: Option<SessionId>,
    /// The session that has the keyboard here.
    focused: Option<SessionId>,
    /// What the person saved to use again, the newest last.
    texts: Vec<SavedText>,
    /// The last number given to anything.
    last: u32,
    /// How the window looked.
    pub window: Window,
}

impl Layout {
    /// The projects, from top to bottom.
    #[must_use]
    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    /// A project.
    #[must_use]
    pub fn project(&self, id: ProjectId) -> Option<&Project> {
        self.projects.iter().find(|project| project.id == id)
    }

    /// The sessions of a project from top to bottom, or those of "Other".
    pub fn sessions_of(&self, project: Option<ProjectId>) -> impl Iterator<Item = &Place> {
        (self.sessions.iter()).filter(move |place| place.project == project)
    }

    /// Every session in the order of the sidebar.
    pub fn sessions(&self) -> impl Iterator<Item = &Place> {
        (self.projects.iter())
            .map(|project| Some(project.id))
            .chain([None])
            .flat_map(|project| self.sessions_of(project))
    }

    /// A session.
    #[must_use]
    pub fn session(&self, id: SessionId) -> Option<&Place> {
        self.sessions.iter().find(|place| place.id == id)
    }

    /// A session, to note where it is and what it does.
    pub fn session_mut(&mut self, id: SessionId) -> Option<&mut Place> {
        self.sessions.iter_mut().find(|place| place.id == id)
    }

    /// The session that has the keyboard.
    #[must_use]
    pub fn focused(&self) -> Option<SessionId> {
        self.focused
    }

    /// The sessions that show now, side by side.
    #[must_use]
    pub fn shown(&self) -> Vec<SessionId> {
        match self.focused {
            Some(focused) if self.is_whole() => vec![focused],
            _ => self.together(),
        }
    }

    /// Those that belong side by side with the focused one, even while it has
    /// the whole place.
    #[must_use]
    pub fn together(&self) -> Vec<SessionId> {
        let Some(focused) = self.focused else {
            return Vec::new();
        };
        let group = self.group_of(focused);
        group.map_or_else(|| vec![focused], <[_]>::to_vec)
    }

    /// Whether the focused session hides those beside it for now.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.whole.is_some() && self.whole == self.focused
    }

    /// Gives the focused session the whole place, or brings back those beside it.
    pub fn toggle_whole(&mut self) {
        self.whole = self
            .focused
            .filter(|id| !self.is_whole() && self.group_of(*id).is_some());
    }

    /// Where the lines between the sessions side by side are.
    #[must_use]
    pub fn lines(&self) -> Lines {
        let known = self.focused.and_then(|id| self.group_of(id));
        known.map_or_else(Lines::default, |group| self.lines_of(group))
    }

    /// Moves these lines.
    pub fn set_lines(&mut self, lines: Lines) {
        let Some(id) = self.focused else { return };
        let Some(group) = self.group_of(id).map(<[_]>::to_vec) else {
            return;
        };
        self.lines.retain(|known| !group.contains(&known.of));
        let lines = lines.mended();
        if lines != Lines::default() {
            self.lines.push(GroupLines { of: id, lines });
        }
    }

    fn lines_of(&self, group: &[SessionId]) -> Lines {
        let known = self.lines.iter().find(|known| group.contains(&known.of));
        known.map_or_else(Lines::default, |known| known.lines)
    }

    fn group_of(&self, id: SessionId) -> Option<&[SessionId]> {
        let group = self.beside.iter().find(|group| group.contains(&id));
        group.map(Vec::as_slice)
    }

    /// The project a folder is in. The deepest one, if they contain each other.
    #[must_use]
    pub fn project_for(&self, folder: &Path) -> Option<ProjectId> {
        (self.projects.iter())
            .filter(|project| folder.starts_with(&project.folder))
            .max_by_key(|project| project.folder.components().count())
            .map(|project| project.id)
    }

    /// Makes a folder a project. Sessions of "Other" that began in it move there.
    pub fn add_project(&mut self, folder: &Path) -> ProjectId {
        if let Some(known) = self.projects.iter().find(|known| known.folder == folder) {
            return known.id;
        }
        let id = ProjectId(self.number());
        let name = folder.file_name().unwrap_or(folder.as_os_str());
        self.projects.push(Project {
            id,
            name: name.to_string_lossy().into_owned(),
            folder: folder.to_owned(),
            keeps: true,
            account: None,
            colour: 0,
            folded: false,
        });
        for place in &mut self.sessions {
            if place.project.is_none() && place.start.starts_with(folder) {
                place.project = Some(id);
            }
        }
        id
    }

    /// Takes a project out of the list. Its sessions go on under "Other".
    pub fn remove_project(&mut self, id: ProjectId) {
        self.projects.retain(|project| project.id != id);
        for place in &mut self.sessions {
            if place.project == Some(id) {
                place.project = None;
            }
        }
        for text in &mut self.texts {
            text.project = text.project.filter(|project| *project != id);
        }
    }

    /// What the person saved for a project and for all of them, the newest
    /// first.
    pub fn texts(&self, project: Option<ProjectId>) -> impl Iterator<Item = &SavedText> {
        let fits = move |text: &&SavedText| text.project.is_none() || text.project == project;
        self.texts.iter().rev().filter(fits)
    }

    /// Saves a text to use again. Returns whether there was anything to save. One
    /// that is there already comes to the front.
    pub fn keep_text(&mut self, kind: TextKind, text: &str, project: Option<ProjectId>) -> bool {
        /// More than anybody writes by hand.
        const LONGEST: usize = 100_000;
        let text: String = match kind {
            TextKind::Message => text.trim().to_owned(),
            // Nothing in it may press Enter.
            TextKind::Command => (text.trim().chars())
                .map(|letter| if letter.is_control() { ' ' } else { letter })
                .collect(),
        };
        if text.is_empty() || text.len() > LONGEST {
            return false;
        }
        let project = project.filter(|id| self.project(*id).is_some());
        self.texts
            .retain(|known| known.kind != kind || known.text != text || known.project != project);
        let id = self.number();
        self.texts.push(SavedText {
            id,
            kind,
            text,
            project,
        });
        true
    }

    /// Deletes a saved text.
    pub fn forget_text(&mut self, id: u32) {
        self.texts.retain(|text| text.id != id);
    }

    /// Puts a session into a project.
    pub fn assign(&mut self, id: SessionId, project: ProjectId) {
        if self.project(project).is_some()
            && let Some(place) = self.session_mut(id)
        {
            place.project = Some(project);
        }
    }

    /// Puts a project before another one, or last.
    pub fn move_project(&mut self, id: ProjectId, before: Option<ProjectId>) {
        put_before(&mut self.projects, |project| project.id, id, before);
    }

    /// Whether the output of a project's sessions is kept.
    pub fn set_keeps(&mut self, id: ProjectId, keeps: bool) {
        if let Some(project) = self.projects.iter_mut().find(|project| project.id == id) {
            project.keeps = keeps;
        }
    }

    /// Gives a project a colour. Beyond [`COLOURS`] there is none.
    pub fn set_colour(&mut self, id: ProjectId, colour: u8) {
        if let Some(project) = self.projects.iter_mut().find(|project| project.id == id) {
            project.colour = if colour > COLOURS { 0 } else { colour };
        }
    }

    /// Lists the sessions of a project, or not. Without one, those that have none.
    pub fn set_folded(&mut self, id: Option<ProjectId>, folded: bool) {
        match id {
            None => self.window.others_folded = folded,
            Some(id) => {
                if let Some(project) = self.projects.iter_mut().find(|project| project.id == id) {
                    project.folded = folded;
                }
            }
        }
    }

    /// Chooses the account of Claude Code for a project, or leaves it to the
    /// shell.
    pub fn set_account(&mut self, id: ProjectId, account: Option<PathBuf>) {
        if let Some(project) = self.projects.iter_mut().find(|project| project.id == id) {
            project.account = account;
        }
    }

    /// Adds a session and shows it, alone or beside another one. Without a
    /// project it goes to the one its folder is in.
    pub fn open(
        &mut self,
        folder: &Path,
        project: Option<ProjectId>,
        beside: Option<SessionId>,
    ) -> SessionId {
        let id = SessionId(self.number());
        let project = project
            .filter(|project| self.project(*project).is_some())
            .or_else(|| self.project_for(folder));
        self.sessions.push(Place {
            id,
            project,
            name: None,
            start: folder.to_owned(),
            folder: folder.to_owned(),
            running: None,
            talk: None,
        });
        match beside {
            Some(other) if self.session(other).is_some() => self.show_beside(id, other),
            _ => self.show(id),
        }
        id
    }

    /// Opens a session for a program in another one. What the person sees stays
    /// as it is.
    pub fn open_behind(&mut self, folder: &Path, from: SessionId) -> SessionId {
        let id = SessionId(self.number());
        let near = self.session(from).and_then(|place| place.project);
        let holds = |project: &ProjectId| {
            (self.project(*project)).is_some_and(|project| folder.starts_with(&project.folder))
        };
        let project = near.filter(holds).or_else(|| self.project_for(folder));
        self.sessions.push(Place {
            id,
            project,
            name: None,
            start: folder.to_owned(),
            folder: folder.to_owned(),
            running: None,
            talk: None,
        });
        if self.focused.is_none() {
            self.show(id);
        }
        id
    }

    /// Takes in a session that runs already, under the number it has. Nothing
    /// else of it is known.
    pub fn adopt(&mut self, id: SessionId, folder: &Path) {
        if self.session(id).is_some() {
            return;
        }
        self.last = self.last.max(id.0);
        self.sessions.push(Place {
            id,
            project: None,
            name: None,
            start: folder.to_owned(),
            folder: folder.to_owned(),
            running: None,
            talk: None,
        });
        if self.focused.is_none() {
            self.show(id);
        }
    }

    /// Takes a session away. If it had the keyboard, its neighbour gets it: one
    /// beside it, or else the next in the list.
    ///
    /// What it returns brings the session back with [`Layout::reopen`].
    pub fn close(&mut self, id: SessionId) -> Option<Closed> {
        let place = self.session(id)?.clone();
        let together = self.group_of(id).unwrap_or(&[id]).to_vec();
        let same_list = self.sessions_of(place.project).map(|place| place.id);
        let before = same_list.skip_while(|other| *other != id).nth(1);
        let closed = Closed {
            before,
            lines: self.lines_of(&together),
            place,
            together,
        };
        self.lose_focus(id);
        self.leave_group(id);
        self.apart.retain(|known| *known != id);
        self.dropped = self.dropped.filter(|known| *known != id);
        self.sessions.retain(|place| place.id != id);
        Some(closed)
    }

    /// Its neighbour gets the keyboard, if this one has it.
    fn lose_focus(&mut self, id: SessionId) {
        if self.focused != Some(id) {
            return;
        }
        let order = self.sessions().map(|place| place.id);
        let order: Vec<_> = order.filter(|id| !self.is_apart(*id)).collect();
        let beside = self.group_of(id).unwrap_or_default();
        self.focused = neighbour(beside, id).or_else(|| neighbour(&order, id));
    }

    /// The sessions in windows of their own.
    #[must_use]
    pub fn apart(&self) -> &[SessionId] {
        &self.apart
    }

    fn is_apart(&self, id: SessionId) -> bool {
        self.apart.contains(&id)
    }

    /// Gives a session a window of its own.
    pub fn take_apart(&mut self, id: SessionId) {
        if self.session(id).is_none() || self.is_apart(id) {
            return;
        }
        self.lose_focus(id);
        self.leave_group(id);
        self.apart.push(id);
    }

    /// The same because the person asked for it. It is a window like others
    /// then, and no longer the one at the upper edge.
    pub fn open_apart(&mut self, id: SessionId) {
        self.dropped = self.dropped.filter(|known| *known != id);
        self.take_apart(id);
    }

    /// The session that comes down from the upper edge, if there is one.
    #[must_use]
    pub fn dropped(&self) -> Option<SessionId> {
        self.dropped
    }

    /// Takes the session that comes down from the upper edge out of this
    /// window. It is the same one each time. The first time, it begins in
    /// `folder`.
    pub fn drop_down(&mut self, folder: &Path) -> SessionId {
        if let Some(id) = self.dropped {
            self.take_apart(id);
            return id;
        }
        let before = self.focused;
        let id = self.open(folder, None, None);
        self.take_apart(id);
        self.focused = before;
        self.dropped = Some(id);
        id
    }

    /// Brings a session back from its own window and shows it.
    pub fn bring_back(&mut self, id: SessionId) {
        self.apart.retain(|known| *known != id);
        self.show(id);
    }

    /// Brings a closed session back to its place, as far as that is still
    /// there, and shows it.
    pub fn reopen(&mut self, closed: Closed) -> SessionId {
        let Closed {
            mut place,
            before,
            together,
            lines,
        } = closed;
        let id = place.id;
        if self.session(id).is_some() {
            self.show(id);
            return id;
        }
        place.project = place.project.filter(|id| self.project(*id).is_some());
        self.last = self.last.max(id.0);
        self.sessions.push(place);
        if before.is_some() {
            self.move_session(id, before);
        }
        let is_there = |other: &&SessionId| {
            **other != id && self.session(**other).is_some() && !self.is_apart(**other)
        };
        if let Some(other) = together.iter().find(is_there).copied() {
            self.join_again(id, other, &together, lines);
        }
        self.show(id);
        id
    }

    /// Puts a session back among those it showed with. `all` is their order.
    fn join_again(&mut self, id: SessionId, other: SessionId, all: &[SessionId], lines: Lines) {
        let at = |id: &SessionId| all.iter().position(|known| known == id);
        let group = match self.beside.iter().position(|group| group.contains(&other)) {
            Some(group) => group,
            None => {
                self.beside.push(vec![other]);
                self.beside.len() - 1
            }
        };
        let group = &mut self.beside[group];
        if group.len() == MOST_BESIDE {
            return;
        }
        // Before the first one that stood behind it.
        let place = group.iter().position(|known| at(known) > at(&id));
        group.insert(place.unwrap_or(group.len()), id);
        // Where new ones came meanwhile, the lines are theirs.
        let is_new = group.len() == 2;
        if is_new && lines != Lines::default() {
            self.lines.push(GroupLines { of: id, lines });
        }
    }

    /// Gives a session a name. An empty one takes it back.
    pub fn rename(&mut self, id: SessionId, name: &str) {
        let name: String = name.trim().chars().take(100).collect();
        if let Some(place) = self.session_mut(id) {
            place.name = (!name.is_empty()).then_some(name);
        }
    }

    /// Shows a session, together with those beside it. One in a window of its
    /// own shows there already.
    pub fn show(&mut self, id: SessionId) {
        if self.session(id).is_some() && !self.is_apart(id) {
            self.focus(id);
        }
    }

    /// Gives a session the keyboard. One that was hidden by its neighbour shows
    /// all of them again.
    fn focus(&mut self, id: SessionId) {
        let hides = |whole: SessionId| {
            whole != id && (self.group_of(whole)).is_some_and(|group| group.contains(&id))
        };
        if self.whole.is_some_and(hides) {
            self.whole = None;
        }
        self.focused = Some(id);
    }

    /// Puts a session beside another one and shows both. Where four are already,
    /// it takes the other one's place.
    pub fn show_beside(&mut self, id: SessionId, other: SessionId) {
        if id == other || self.session(id).is_none() || self.session(other).is_none() {
            return self.show(id);
        }
        if self.is_apart(other) {
            return self.bring_back(id);
        }
        self.apart.retain(|known| *known != id);
        self.leave_group(id);
        match self.beside.iter_mut().find(|group| group.contains(&other)) {
            None => self.beside.push(vec![other, id]),
            Some(group) => {
                let place = group.iter().position(|known| *known == other);
                let place = place.unwrap_or_default();
                if group.len() < MOST_BESIDE {
                    group.insert(place + 1, id);
                } else {
                    group[place] = id;
                    self.hand_over(other, Some(id));
                }
            }
        }
        self.focus(id);
    }

    /// Shows a session without those beside it, which stay together.
    pub fn show_alone(&mut self, id: SessionId) {
        self.leave_group(id);
        self.bring_back(id);
    }

    /// Puts a session before another one of its project, or last.
    pub fn move_session(&mut self, id: SessionId, before: Option<SessionId>) {
        let project = |id| self.session(id).map(|place| place.project);
        if before.is_none_or(|before| project(before) == project(id)) {
            put_before(&mut self.sessions, |place| place.id, id, before);
        }
    }

    /// Shows the session some places further in the list, from the end to the
    /// beginning again.
    pub fn step(&mut self, places: i32) {
        let order = self.sessions().map(|place| place.id);
        let order: Vec<_> = order.filter(|id| !self.is_apart(*id)).collect();
        let Ok(count @ 1..) = i32::try_from(order.len()) else {
            return;
        };
        let here = order.iter().position(|id| Some(*id) == self.focused);
        let here = here.and_then(|here| i32::try_from(here).ok()).unwrap_or(0);
        let there = here.saturating_add(places).rem_euclid(count);
        let there = usize::try_from(there).ok();
        if let Some(id) = there.and_then(|there| order.get(there)) {
            self.focus(*id);
        }
    }

    /// Mends whatever a changed or damaged file could have got wrong.
    pub fn repair(&mut self) {
        let mut seen = HashSet::new();
        self.projects.retain(|project| seen.insert(project.id));
        let mut seen = HashSet::new();
        self.sessions.retain(|place| seen.insert(place.id));
        for place in &mut self.sessions {
            let known = |id: &ProjectId| self.projects.iter().any(|project| project.id == *id);
            place.project = place.project.filter(known);
        }
        // A session is in one group only; what is left in `seen` is in none yet.
        for group in &mut self.beside {
            group.retain(|id| seen.remove(id));
            group.truncate(MOST_BESIDE);
        }
        self.beside.retain(|group| group.len() > 1);
        let mut lined = HashSet::new();
        let groups = &self.beside;
        self.lines.retain_mut(|known| {
            known.lines = known.lines.mended();
            let group = groups.iter().position(|group| group.contains(&known.of));
            group.is_some_and(|group| lined.insert(group))
        });
        let sessions = &self.sessions;
        self.apart
            .retain(|id| sessions.iter().any(|place| place.id == *id));
        self.dropped = self.dropped.filter(|id| self.session(*id).is_some());
        if (self.focused).is_none_or(|id| self.session(id).is_none() || self.is_apart(id)) {
            let order: Vec<_> = self.sessions().map(|place| place.id).collect();
            self.focused = order.into_iter().find(|id| !self.is_apart(*id));
        }
        let mut seen = HashSet::new();
        self.texts.retain(|text| seen.insert(text.id));
        for text in &mut self.texts {
            let known = |id: &ProjectId| self.projects.iter().any(|project| project.id == *id);
            text.project = text.project.filter(known);
        }
        let sessions = self.sessions.iter().map(|place| place.id.0);
        let numbers = sessions
            .chain(self.projects.iter().map(|project| project.id.0))
            .chain(self.texts.iter().map(|text| text.id));
        self.last = numbers.max().unwrap_or_default().max(self.last);
    }

    fn number(&mut self) -> u32 {
        self.last = self.last.saturating_add(1);
        self.last
    }

    fn leave_group(&mut self, id: SessionId) {
        let others: Vec<_> = self.group_of(id).unwrap_or_default().to_vec();
        for group in &mut self.beside {
            group.retain(|known| *known != id);
        }
        self.beside.retain(|group| group.len() > 1);
        self.whole = self.whole.filter(|whole| self.group_of(*whole).is_some());
        let other = others.into_iter().find(|other| *other != id);
        self.hand_over(id, other.filter(|other| self.group_of(*other).is_some()));
    }

    /// The lines that were known by one session are known by another one now.
    /// Those of a group that is gone go, too.
    fn hand_over(&mut self, from: SessionId, to: Option<SessionId>) {
        let known = self.lines.iter_mut().find(|known| known.of == from);
        if let (Some(known), Some(to)) = (known, to) {
            known.of = to;
        }
        let groups = &self.beside;
        (self.lines).retain(|known| groups.iter().any(|group| group.contains(&known.of)));
    }
}

/// The one after `id`, or before it if it is the last.
fn neighbour(order: &[SessionId], id: SessionId) -> Option<SessionId> {
    let here = order.iter().position(|known| *known == id)?;
    let before = || here.checked_sub(1).and_then(|before| order.get(before));
    order.get(here + 1).or_else(before).copied()
}

fn put_before<T, I: PartialEq + Copy>(
    list: &mut Vec<T>,
    id_of: impl Fn(&T) -> I,
    id: I,
    before: Option<I>,
) {
    let place = |list: &[T], id: I| list.iter().position(|item| id_of(item) == id);
    if before == Some(id) || before.is_some_and(|before| place(list, before).is_none()) {
        return;
    }
    let Some(from) = place(list, id) else { return };
    let item = list.remove(from);
    let to = before.and_then(|before| place(list, before));
    list.insert(to.unwrap_or(list.len()), item);
}

fn yes() -> bool {
    true
}

/// Paths as text. A name that is no text loses its odd bytes, and the rest of
/// the file is saved all the same.
mod path {
    use std::path::{Path, PathBuf};

    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(path: &Path, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&path.to_string_lossy())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<PathBuf, D::Error> {
        String::deserialize(from).map(PathBuf::from)
    }
}

/// The same for one that may be missing.
mod path_or_none {
    use std::path::PathBuf;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(super) fn serialize<S: Serializer>(
        path: &Option<PathBuf>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        let path = path.as_ref().map(|path| path.to_string_lossy());
        path.serialize(to)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Option<PathBuf>, D::Error> {
        Ok(Option::<String>::deserialize(from)?.map(PathBuf::from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(layout: &mut Layout, folder: &str) -> SessionId {
        layout.open(Path::new(folder), None, None)
    }

    fn order(layout: &Layout) -> Vec<SessionId> {
        layout.sessions().map(|place| place.id).collect()
    }

    #[test]
    fn a_conversation_from_before_is_one_with_claude() {
        let saved = r#"{"account":"/home/me/.claude","folder":"/home/me","id":"x","topic":"y"}"#;
        let talk: Conversation = serde_json::from_str(saved).expect("read");
        assert_eq!(talk.assistant, "");
        // An older version can read it, too.
        assert_eq!(serde_json::to_string(&talk).expect("written"), saved);
        let codex = Conversation {
            assistant: "codex".into(),
            ..talk
        };
        let written = serde_json::to_string(&codex).expect("written");
        assert_eq!(
            serde_json::from_str::<Conversation>(&written).expect("read"),
            codex
        );
    }

    #[test]
    fn a_folder_is_one_project_only() {
        let mut layout = Layout::default();
        let site = layout.add_project(Path::new("/w/موقعي"));
        assert_eq!(layout.add_project(Path::new("/w/موقعي")), site);
        assert_eq!(layout.projects().len(), 1);
        assert_eq!(layout.projects()[0].name, "موقعي");
        let root = layout.add_project(Path::new("/"));
        assert_eq!(layout.project(root).map(|p| &*p.name), Some("/"));
    }

    #[test]
    fn a_session_belongs_to_the_project_it_was_started_in() {
        let mut layout = Layout::default();
        let outer = layout.add_project(Path::new("/w"));
        let inner = layout.add_project(Path::new("/w/site"));
        let project = |layout: &Layout, id| layout.session(id).and_then(|place| place.project);
        let deep = at(&mut layout, "/w/site/src");
        assert_eq!(project(&layout, deep), Some(inner));
        let near = at(&mut layout, "/w/site-old");
        assert_eq!(project(&layout, near), Some(outer));
        let other = at(&mut layout, "/home/me");
        assert_eq!(project(&layout, other), None);
        layout.session_mut(deep).expect("there").folder = "/tmp".into();
        assert_eq!(project(&layout, deep), Some(inner));
    }

    #[test]
    fn a_project_has_a_colour_or_none() {
        let mut layout = Layout::default();
        let id = layout.add_project(Path::new("/a"));
        let colour = |layout: &Layout| layout.project(id).expect("it is there").colour;
        assert_eq!(colour(&layout), 0);
        layout.set_colour(id, 3);
        assert_eq!(colour(&layout), 3);
        layout.set_colour(id, COLOURS + 1);
        assert_eq!(colour(&layout), 0);
        // One from before there were colours has none.
        let old = r#"{"id":1,"name":"a","folder":"/a"}"#;
        let project: Project = serde_json::from_str(old).expect("readable");
        assert_eq!(project.colour, 0);
    }

    #[test]
    fn a_new_project_takes_the_sessions_that_began_in_it() {
        let mut layout = Layout::default();
        let inside = at(&mut layout, "/w/site/src");
        let outside = at(&mut layout, "/w");
        // One that only went there later stays.
        layout.session_mut(outside).expect("there").folder = "/w/site".into();
        let site = layout.add_project(Path::new("/w/site"));
        let sessions: Vec<_> = layout.sessions_of(Some(site)).map(|p| p.id).collect();
        assert_eq!(sessions, [inside]);
        layout.remove_project(site);
        assert_eq!(layout.sessions_of(None).count(), 2);
    }

    #[test]
    fn a_session_is_taken_in_under_its_number() {
        let mut layout = Layout::default();
        layout.adopt(SessionId(7), Path::new("/w"));
        layout.adopt(SessionId(3), Path::new("/w"));
        layout.adopt(SessionId(7), Path::new("/other"));
        assert_eq!(order(&layout), [SessionId(7), SessionId(3)]);
        assert_eq!(layout.focused(), Some(SessionId(7)));
        assert_eq!(at(&mut layout, "/"), SessionId(8));
    }

    #[test]
    fn four_fit_side_by_side_and_a_fifth_takes_a_place() {
        let mut layout = Layout::default();
        let first = at(&mut layout, "/");
        let mut all = vec![first];
        for _ in 0..3 {
            let last = all[all.len() - 1];
            all.push(layout.open(Path::new("/"), None, Some(last)));
        }
        assert_eq!(layout.shown(), all);
        let fifth = layout.open(Path::new("/"), None, Some(all[1]));
        assert_eq!(layout.shown(), [all[0], fifth, all[2], all[3]]);
        assert_eq!(layout.focused(), Some(fifth));
        assert_eq!(order(&layout).len(), 5);
        layout.show(all[1]);
        assert_eq!(layout.shown(), [all[1]]);
    }

    #[test]
    fn showing_one_brings_back_those_beside_it() {
        let mut layout = Layout::default();
        let [a, b, c] = ["/a", "/b", "/c"].map(|folder| at(&mut layout, folder));
        layout.show_beside(b, a);
        assert_eq!(layout.shown(), [a, b]);
        layout.show(c);
        assert_eq!(layout.shown(), [c]);
        layout.show(a);
        assert_eq!(layout.shown(), [a, b]);
        layout.show_alone(a);
        assert_eq!(layout.shown(), [a]);
        layout.show(b);
        assert_eq!(layout.shown(), [b]);
        layout.show_beside(b, b);
        assert_eq!(layout.shown(), [b]);
    }

    #[test]
    fn a_neighbour_takes_over_from_a_closed_session() {
        let mut layout = Layout::default();
        let [a, b, c] = ["/a", "/b", "/c"].map(|folder| at(&mut layout, folder));
        layout.show_beside(c, a);
        layout.close(c);
        assert_eq!(layout.shown(), [a]);
        layout.close(a);
        assert_eq!(layout.focused(), Some(b));
        layout.close(b);
        assert_eq!((layout.focused(), layout.shown()), (None, vec![]));
        layout.step(1);
        assert_eq!(layout.focused(), None);
    }

    /// Three sessions side by side, with the last one in front.
    fn three(layout: &mut Layout) -> [SessionId; 3] {
        let a = at(layout, "/a");
        let b = layout.open(Path::new("/b"), None, Some(a));
        let c = layout.open(Path::new("/c"), None, Some(b));
        [a, b, c]
    }

    #[test]
    fn one_of_several_gets_the_whole_place_and_gives_it_back() {
        let mut layout = Layout::default();
        let alone = at(&mut layout, "/");
        layout.toggle_whole();
        assert!(!layout.is_whole(), "it had the whole place already");
        let [a, b, c] = three(&mut layout);
        layout.toggle_whole();
        assert!(layout.is_whole());
        assert_eq!(layout.shown(), [c]);
        assert_eq!(layout.together(), [a, b, c]);
        layout.toggle_whole();
        assert_eq!(layout.shown(), [a, b, c]);
        // Another one of them is shown among the others.
        layout.toggle_whole();
        layout.show(a);
        assert_eq!(layout.shown(), [a, b, c]);
        layout.show(c);
        assert_eq!(layout.shown(), [a, b, c]);
        // One that is elsewhere changes nothing about it.
        layout.toggle_whole();
        layout.show(alone);
        layout.show(c);
        assert_eq!(layout.shown(), [c]);
        // Closing it brings back the ones it hid.
        layout.close(c);
        assert_eq!(layout.shown(), [a, b]);
        layout.toggle_whole();
        layout.step(1);
        assert!(!layout.is_whole());
    }

    #[test]
    fn the_lines_between_sessions_stay_where_they_were_put() {
        let mut layout = Layout::default();
        assert_eq!(layout.lines(), Lines::default());
        layout.set_lines(Lines {
            across: 0.7,
            down: 0.3,
        });
        assert_eq!(layout.lines(), Lines::default(), "nothing is beside it");
        let [a, b, c] = three(&mut layout);
        let put = Lines {
            across: 0.7,
            down: 0.3,
        };
        layout.set_lines(put);
        assert_eq!(layout.lines(), put);
        let other = at(&mut layout, "/");
        assert_eq!(layout.lines(), Lines::default());
        layout.show(b);
        assert_eq!(layout.lines(), put);
        // They belong to all of them, whoever leaves.
        layout.close(a);
        assert_eq!(layout.lines(), put);
        layout.set_lines(Lines {
            across: 2.0,
            down: f64::NAN,
        });
        let mended = Lines {
            across: 0.9,
            down: 0.5,
        };
        assert_eq!(layout.lines(), mended);
        layout.show_alone(c);
        assert_eq!(layout.lines(), Lines::default());
        layout.show_beside(c, other);
        assert_eq!(layout.lines(), Lines::default(), "these are new neighbours");
    }

    #[test]
    fn a_closed_session_comes_back_to_its_place() {
        let mut layout = Layout::default();
        let site = layout.add_project(Path::new("/s"));
        let [x, one, two, last] = ["/x", "/s", "/s", "/s"].map(|folder| at(&mut layout, folder));
        layout.rename(two, "server");
        layout.session_mut(two).expect("there").running = Some("make".to_owned());
        let before = layout.session(two).cloned();
        let closed = layout.close(two).expect("it was there");
        assert_eq!(order(&layout), [one, last, x]);
        layout.show(x);
        assert_eq!(layout.reopen(closed.clone()), two);
        assert_eq!(order(&layout), [one, two, last, x]);
        assert_eq!(layout.session(two).cloned(), before);
        assert_eq!(layout.shown(), [two]);
        // It is there already.
        layout.reopen(closed);
        assert_eq!(order(&layout).len(), 4);
        // Its project and its neighbour are gone meanwhile.
        let closed = layout.close(two).expect("it was there");
        layout.close(last);
        layout.remove_project(site);
        layout.reopen(closed);
        assert_eq!(layout.session(two).expect("back").project, None);
        assert_eq!(order(&layout), [x, one, two]);
        assert_eq!(layout.close(SessionId(99)), None);
    }

    #[test]
    fn a_closed_session_comes_back_beside_the_others() {
        let mut layout = Layout::default();
        let [a, b, c] = three(&mut layout);
        let put = Lines {
            across: 0.6,
            down: 0.4,
        };
        layout.set_lines(put);
        for id in [a, b, c] {
            let closed = layout.close(id).expect("it was there");
            layout.reopen(closed);
            assert_eq!(layout.shown(), [a, b, c]);
            assert_eq!(layout.focused(), Some(id));
        }
        // Of two, too, with their line.
        layout.close(c);
        let closed = layout.close(a).expect("it was there");
        layout.reopen(closed);
        assert_eq!(layout.shown(), [a, b]);
        assert_eq!(layout.lines(), put);
        // Where four are, there is no place left.
        let closed = layout.close(b).expect("it was there");
        for _ in 0..3 {
            layout.open(Path::new("/"), None, Some(a));
        }
        layout.reopen(closed);
        assert_eq!(layout.shown(), [b]);
    }

    #[test]
    fn only_the_person_changes_the_order() {
        let mut layout = Layout::default();
        let site = layout.add_project(Path::new("/s"));
        let app = layout.add_project(Path::new("/p"));
        let [x, a, b, c] = ["/x", "/s", "/s", "/p"].map(|folder| at(&mut layout, folder));
        assert_eq!(order(&layout), [a, b, c, x]);
        layout.move_session(b, Some(a));
        assert_eq!(order(&layout), [b, a, c, x]);
        layout.move_session(b, None);
        assert_eq!(order(&layout), [a, b, c, x]);
        // Not into another project.
        layout.move_session(a, Some(c));
        assert_eq!(order(&layout), [a, b, c, x]);
        layout.move_project(app, Some(site));
        assert_eq!(order(&layout), [c, a, b, x]);
        layout.show(x);
        layout.step(1);
        assert_eq!(layout.focused(), Some(c));
        layout.step(-2);
        assert_eq!(layout.focused(), Some(b));
    }

    #[test]
    fn repair_mends_what_does_not_fit_together() {
        let place = |id, project| Place {
            id: SessionId(id),
            project,
            name: None,
            start: "/".into(),
            folder: "/".into(),
            running: None,
            talk: None,
        };
        let ids = |ids: &[u32]| ids.iter().copied().map(SessionId).collect::<Vec<_>>();
        let mut layout = Layout {
            sessions: vec![place(5, Some(ProjectId(9))), place(5, None), place(7, None)],
            beside: vec![ids(&[5, 5, 8]), ids(&[7, 5]), ids(&[])],
            focused: Some(SessionId(99)),
            ..Layout::default()
        };
        layout.repair();
        assert_eq!(order(&layout), ids(&[5, 7]));
        assert_eq!(layout.sessions_of(None).count(), 2);
        assert_eq!(layout.beside, Vec::<Vec<SessionId>>::new());
        assert_eq!(layout.focused(), Some(SessionId(5)));
        assert_eq!(at(&mut layout, "/"), SessionId(8));
    }

    #[test]
    fn a_session_in_its_own_window_is_nowhere_else() {
        let mut layout = Layout::default();
        let one = at(&mut layout, "/");
        let two = at(&mut layout, "/");
        let three = at(&mut layout, "/");
        layout.show_beside(three, two);
        layout.take_apart(three);
        assert_eq!(layout.shown(), [two]);
        // It shows there, not here.
        layout.show(three);
        assert_eq!(layout.focused(), Some(two));
        layout.step(1);
        assert_eq!(layout.focused(), Some(one));
        layout.bring_back(three);
        assert_eq!(layout.shown(), [three]);
        assert!(layout.apart().is_empty());
        // The last one leaves nothing behind, and a drag brings one back.
        for id in [one, two, three] {
            layout.take_apart(id);
        }
        assert_eq!(layout.focused(), None);
        layout.show_alone(one);
        layout.show_beside(two, one);
        assert_eq!(layout.shown(), [one, two]);
        // The next time, all are in one window.
        let saved = serde_json::to_string(&layout).expect("written");
        let mut again: Layout = serde_json::from_str(&saved).expect("read");
        again.repair();
        assert!(again.apart().is_empty());
    }

    #[test]
    fn the_same_session_comes_down_each_time() {
        let mut layout = Layout::default();
        let one = at(&mut layout, "/");
        let two = at(&mut layout, "/");
        layout.show_beside(two, one);
        layout.toggle_whole();
        let down = layout.drop_down(Path::new("/home"));
        assert_eq!(layout.shown(), [two], "nothing changes here");
        assert_eq!(layout.apart(), [down]);
        layout.bring_back(down);
        assert_eq!(layout.shown(), [down]);
        assert_eq!(layout.drop_down(Path::new("/")), down);
        // The next time, too, until it is closed.
        let saved = serde_json::to_string(&layout).expect("written");
        let mut again: Layout = serde_json::from_str(&saved).expect("read");
        again.repair();
        assert_eq!(again.drop_down(Path::new("/")), down);
        // In a window of its own it is one like others.
        layout.open_apart(down);
        assert_eq!(layout.dropped(), None);
        assert_eq!(layout.apart(), [down]);
        again.close(down);
        assert_eq!(again.dropped(), None);
        assert_ne!(again.drop_down(Path::new("/")), down);
    }

    #[test]
    fn a_session_opens_behind_the_others() {
        let mut layout = Layout::default();
        let site = layout.add_project(Path::new("/site"));
        let first = layout.open(Path::new("/site"), None, None);
        let second = layout.open(Path::new("/site"), None, Some(first));
        let (shown, focused) = (layout.shown(), layout.focused());
        let new = layout.open_behind(Path::new("/site/src"), first);
        assert_eq!((layout.shown(), layout.focused()), (shown, focused));
        assert_eq!(focused, Some(second));
        let project = |id| layout.session(id).and_then(|place| place.project);
        assert_eq!(project(new), Some(site));
        let mut empty = Layout::default();
        let only = empty.open_behind(Path::new("/"), first);
        assert_eq!(empty.focused(), Some(only));
    }

    #[test]
    fn texts_are_saved_for_one_project_or_all() {
        const MESSAGE: &str = "راجع الملف\nثم اختبره";
        let mut layout = Layout::default();
        let site = layout.add_project(Path::new("/site"));
        assert!(layout.keep_text(TextKind::Message, &format!(" {MESSAGE} "), None));
        assert!(layout.keep_text(TextKind::Command, "make\tall\n", Some(site)));
        assert!(!layout.keep_text(TextKind::Message, " \n", None));
        let of = |layout: &Layout, project| {
            let texts = layout.texts(project).map(|text| text.text.clone());
            texts.collect::<Vec<_>>()
        };
        assert_eq!(of(&layout, None), [MESSAGE]);
        assert_eq!(of(&layout, Some(site)), ["make all", MESSAGE]);
        // The same one again is not a second one.
        assert!(layout.keep_text(TextKind::Message, MESSAGE, None));
        assert_eq!(of(&layout, Some(site)), [MESSAGE, "make all"]);
        let saved = serde_json::to_string(&layout).expect("written");
        let mut again: Layout = serde_json::from_str(&saved).expect("read");
        again.repair();
        assert_eq!(again, layout);
        // Those of a project that goes are for all.
        layout.remove_project(site);
        assert_eq!(of(&layout, None).len(), 2);
        let first = layout.texts(None).next().expect("there").id;
        layout.forget_text(first);
        assert_eq!(of(&layout, None), ["make all"]);
    }

    #[test]
    fn every_order_of_steps_keeps_the_rules() {
        let mut layout = Layout::default();
        let mut state = 7_u64;
        let mut random = |below: usize| {
            // A plain generator, so that a failure comes back the same.
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            usize::try_from(state >> 40).unwrap_or_default() % below.max(1)
        };
        let folders = ["/", "/a", "/a/b", "/c", "/c/d/e"];
        let mut closed = Vec::new();
        for _ in 0..5000 {
            let sessions = order(&layout);
            let mut some = || sessions.get(random(sessions.len() + 1)).copied();
            let (one, two) = (some(), some());
            let folder = Path::new(folders[random(folders.len())]);
            let project = layout.projects().get(random(6)).map(|project| project.id);
            match (random(18), one, two) {
                (17, ..) => {
                    layout.drop_down(folder);
                }
                (15, Some(one), _) => layout.take_apart(one),
                (16, Some(one), _) => layout.bring_back(one),
                (0 | 1, ..) => {
                    layout.open(folder, project, one);
                }
                (2, Some(one), _) => closed.extend(layout.close(one)),
                (3 | 4, Some(one), Some(two)) => layout.show_beside(one, two),
                (5, Some(one), _) => layout.show_alone(one),
                (6, Some(one), _) => layout.show(one),
                (7, Some(one), two) => layout.move_session(one, two),
                (8, ..) => {
                    layout.add_project(folder);
                }
                (9, ..) => project.into_iter().for_each(|id| layout.remove_project(id)),
                (10, ..) => layout.step(1),
                (11, ..) => layout.toggle_whole(),
                (12, ..) => layout.set_lines(Lines {
                    across: 0.25,
                    down: 0.75,
                }),
                (13, ..) => {
                    closed.pop().map(|closed| layout.reopen(closed));
                }
                _ => project
                    .into_iter()
                    .for_each(|id| layout.move_project(id, None)),
            }
            let mut mended = layout.clone();
            mended.repair();
            assert_eq!(mended, layout, "nothing needs mending");
            assert!(layout.shown().len() <= MOST_BESIDE);
            let apart = layout.apart().to_vec();
            let here = order(&layout).iter().any(|id| !apart.contains(id));
            assert_eq!(layout.focused().is_some(), here);
            assert!(layout.together().iter().all(|id| !apart.contains(id)));
            assert_eq!(order(&layout).len(), layout.sessions.len());
        }
    }
}
