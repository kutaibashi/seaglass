//! What isn't for everybody: help for beginners, and advanced features. Each is
//! off until the person turns it on.

/// One of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Extra {
    /// A line that says what is going on, and what commands mean.
    Guide,
    /// Commands that can't be undone wait for a second word.
    Careful,
    /// Ctrl+C and Ctrl+V copy and paste, as in other programs.
    EasyCopy,
    /// Tasks in plain words, in the search.
    Tasks,
    /// What is selected is copied at once.
    CopyOnSelect,
    /// The command stays above its output.
    CommandOnTop,
    /// Text keeps to a width that is easy to read, in the middle.
    EasyWidth,
    /// The commands are shown with their output folded away.
    FoldOutput,
    /// Letters on the paths and links in sight.
    Hints,
    /// A sign among those of other programs.
    Tray,
    /// Sessions in windows of their own.
    MoreWindows,
    /// A session that one key brings down from the upper edge.
    DropDown,
    /// What could be typed after a common mistake.
    Fixes,
    /// Programs in a session can open another one, show a page or say something.
    SessionsFromInside,
    /// A box for commands, with suggestions.
    CommandBox,
    /// The answers below a question of Claude can be pressed.
    PressAnswers,
    /// A helper that knows commands, with the person's own key or model.
    Ai,
    /// One key writes down what is said.
    Voice,
    /// Alerts of the desktop can be heard.
    AlertSound,
    /// The servers of the person, in the search.
    Servers,
}

impl Extra {
    /// All of them, in the order of the settings.
    pub const ALL: [Self; 20] = [
        Self::Guide,
        Self::Careful,
        Self::EasyCopy,
        Self::Tasks,
        Self::CopyOnSelect,
        Self::CommandOnTop,
        Self::EasyWidth,
        Self::FoldOutput,
        Self::Hints,
        Self::Tray,
        Self::MoreWindows,
        Self::DropDown,
        Self::Fixes,
        Self::SessionsFromInside,
        Self::CommandBox,
        Self::PressAnswers,
        Self::Ai,
        Self::Voice,
        Self::AlertSound,
        Self::Servers,
    ];

    /// What it is called in the settings file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Guide => "guide",
            Self::Careful => "careful",
            Self::EasyCopy => "easy_copy",
            Self::Tasks => "tasks",
            Self::CopyOnSelect => "copy_on_select",
            Self::CommandOnTop => "command_on_top",
            Self::EasyWidth => "easy_width",
            Self::FoldOutput => "fold_output",
            Self::Hints => "hints",
            Self::Tray => "tray",
            Self::MoreWindows => "more_windows",
            Self::DropDown => "drop_down",
            Self::Fixes => "fixes",
            Self::SessionsFromInside => "sessions_from_inside",
            Self::CommandBox => "command_box",
            Self::PressAnswers => "press_answers",
            Self::Ai => "ai",
            Self::Voice => "voice",
            Self::AlertSound => "alert_sound",
            Self::Servers => "servers",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|extra| extra.name() == name)
    }
}
