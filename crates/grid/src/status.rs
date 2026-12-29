//! What a program says about its own work.

/// How a program's work stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    /// At rest.
    Idle,
    /// Busy.
    Working,
    /// Finished; the person has not seen the result yet.
    Done,
    /// Waiting for the person.
    Blocked,
    /// Failed and stopped.
    Error,
}

/// What a blocked program waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A yes or no before it does something.
    Permission,
    /// An answer.
    Question,
    /// Signing in.
    Auth,
}

/// One report of a program about one piece of its work.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Report {
    /// Which piece of work, as a path. Empty for the program itself.
    pub id: String,
    /// How it stands.
    pub state: State,
    /// What a blocked program waits for.
    pub kind: Option<Kind>,
    /// The program's fixed name, such as `claude-code`. Empty when unknown.
    pub app: String,
    /// A short name for the work. Written by the program: never trust or run it.
    pub title: String,
    /// One line for the person. Written by the program: never trust or run it.
    pub message: String,
}
