//! The joint between the Rust core and the Qt window.
//!
//! C++ calls Rust, never the other way round. Rust wakes the window by making a
//! file descriptor readable. Everything that crosses is a copy of plain data.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arabic::shapes::undo_fixed_shapes;
use assistants::Assistant;
use projects::{Layout, Lines, ProjectId, SessionId, blanks, filled};
use term::{
    Asked, At, Command, Ending, KeyPress, Origin, Reason, SessionError, SessionOptions, Target,
};

mod amount;
mod called;
mod calling;
mod chores;
mod chosen;
mod desk;
mod differ;
mod errand;
mod files;
mod fixes;
mod guide;
mod learned;
mod library;
mod limits;
mod message;
mod moving;
mod page;
mod post;
mod reading;
mod recent;
mod rows;
mod servers;
mod speaking;
mod view;
mod watcher;
mod ways;
mod whose;

use called::{Called, open_called};
use desk::{Desk, Keeping, can_have_keys, key_name, plain, usual_act, usual_keys};
use differ::{Differ, open_differ};
use library::{fit, starts_right};
use page::page;
use reading::{Reader, open_reader};
use recent::{Recent, open_recent};
use speaking::{Voice, open_voice};

#[allow(
    unsafe_code,
    reason = "cxx generates the calls between the two languages; none is written by hand"
)]
#[cxx::bridge(namespace = "core")]
mod ffi {
    /// How a stretch is drawn. See `arabic::layout::Kind`.
    #[derive(Debug)]
    enum Kind {
        Grid,
        Flow,
        Island,
    }

    /// Neighbouring cells drawn as one piece. See `arabic::layout::Stretch`.
    #[derive(Debug)]
    struct StretchData {
        start: u16,
        end: u16,
        body: u16,
        inset: u16,
        kind: Kind,
        text: String,
        cell_of: Vec<u16>,
    }

    /// See `grid::Underline`.
    #[derive(Debug)]
    enum Underline {
        None,
        Single,
        Double,
        Curly,
        Dotted,
        Dashed,
    }

    /// Colours and styles. A colour is 0xAARRGGBB, and 0 is the window's own.
    #[derive(Debug)]
    struct LookData {
        text: u32,
        ground: u32,
        bold: bool,
        dim: bool,
        italic: bool,
        inverse: bool,
        hidden: bool,
        strike: bool,
        underline: Underline,
        /// The colour of the line under it, or 0 for the one of the text.
        line: u32,
        link: bool,
    }

    /// One row. Everything but `serial` is empty when the window already has it.
    #[derive(Debug, Default)]
    struct RowData {
        /// The same for rows that look the same, wherever they moved.
        serial: u64,
        fresh: bool,
        /// Its text starts at the right.
        right: bool,
        /// The row above is full of one ground, which goes on here.
        ground_goes_on: bool,
        /// See `arabic::layout::Row`.
        given: u16,
        taken: u16,
        led: u16,
        lent: u16,
        /// The first cell of each range, and the one behind it.
        loose: Vec<u16>,
        stretches: Vec<StretchData>,
        looks: Vec<LookData>,
        /// For every cell, its place in `looks`. Those taken from the next row
        /// stand at the end, and those of the row above at the beginning.
        look_of: Vec<u16>,
    }

    /// See `grid::Layer`.
    #[derive(Debug)]
    enum Layer {
        UnderGrounds,
        UnderText,
        OverText,
    }

    /// Where a picture lies. The first four are counted in cells and rows.
    #[derive(Debug, PartialEq)]
    struct PictureData {
        left: f64,
        top: f64,
        width: f64,
        height: f64,
        /// The serial of its image.
        image: u64,
        layer: Layer,
        /// The part of the image to show, in pixels.
        part_left: u32,
        part_top: u32,
        part_width: u32,
        part_height: u32,
    }

    /// The pixels of a picture. See `grid::Image`.
    #[derive(Debug)]
    struct ImageData {
        serial: u64,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    }

    /// What the window needs to draw one moment of a session.
    #[derive(Default)]
    struct Frame {
        /// Whether anything is new since the last call.
        fresh: bool,
        rows: Vec<RowData>,
        cols: u16,
        /// All rows of the output, and how many of them are above these.
        rows_total: u32,
        rows_above: u32,
        cursor_row: u16,
        cursor_cell: u16,
        cursor_visible: bool,
        cursor_block: bool,
        /// The pictures, the lowest first.
        pictures: Vec<PictureData>,
        /// The images among them that were not in the frame before.
        images: Vec<ImageData>,
        selected: Vec<Selected>,
        /// Where the text fits that the person looks for.
        found: Vec<FoundCells>,
        /// The commands that failed, from the top.
        failed: Vec<FailedData>,
        /// The command whose output is here while its own row is above, or
        /// empty, and that row.
        on_top: String,
        /// What is being typed at the prompt, and whether the shell asks for more.
        typed: String,
        typing_more: bool,
        /// The row where that prompt begins, or -1.
        typed_row: i32,
        asked: WishData,
        on_top_row: u32,
        /// The Left and Right keys go the other way in this paragraph.
        arrows_swapped: bool,
        /// What the program calls itself.
        title: String,
        /// The program that waits for the person, or empty.
        waiting: String,
        /// The answers an AI offers at the end of the output.
        choices: Vec<ChoiceData>,
    }

    /// See `assistants::Choice`.
    #[derive(Debug, PartialEq)]
    struct ChoiceData {
        number: u8,
        /// Its first row and its last one.
        first: u16,
        last: u16,
        /// Where its number is.
        cell: u16,
        chosen: bool,
    }

    /// See `term::Colours`. Each is 0xRRGGBB.
    struct Colours {
        text: u32,
        ground: u32,
        cursor: u32,
        sixteen: [u32; 16],
        night: bool,
    }

    /// See `grid::Failed`.
    #[derive(Debug, PartialEq)]
    struct FailedData {
        row: u32,
        code: i32,
        /// In seconds since 1970.
        at: i64,
        /// In milliseconds.
        took: u64,
    }

    /// The selected cells of one row.
    #[derive(Debug, PartialEq)]
    struct Selected {
        row: u16,
        from: u16,
        /// The cell after the last one.
        to: u16,
    }

    /// Cells of one row that fit what the person looks for.
    #[derive(Debug, PartialEq)]
    struct FoundCells {
        row: u16,
        from: u16,
        /// The cell after the last one.
        to: u16,
        /// The person is at this one.
        current: bool,
    }

    /// How often a text was found.
    struct Matches {
        /// Whether the session was asked for one and has looked.
        known: bool,
        count: u32,
        /// Counted from 1, or 0.
        current: u32,
        /// No pattern can be made of the text.
        wrong: bool,
    }

    /// A link in sight, and where it begins.
    struct HintData {
        row: u16,
        cell: u16,
        link: Link,
    }

    /// Every link in sight.
    #[derive(Default)]
    struct HintsData {
        /// Whether they came since the last call.
        fresh: bool,
        hints: Vec<HintData>,
    }

    /// A line and the row where it begins, in all of the output.
    struct PrintedLine {
        row: u32,
        text: String,
    }

    /// See `term::Section`.
    struct SectionData {
        row: u32,
        line: String,
        failed: bool,
        lines: Vec<PrintedLine>,
    }

    /// All of the output by commands.
    #[derive(Default)]
    struct OutlineData {
        /// Whether it came since the last call.
        fresh: bool,
        sections: Vec<SectionData>,
    }

    /// How often a text is in one of the other sessions.
    struct Elsewhere {
        session: u32,
        count: u32,
    }

    #[derive(Debug)]
    enum MouseKind {
        Press,
        Release,
        Move,
    }

    #[derive(Debug)]
    enum MouseButton {
        None,
        Left,
        Middle,
        Right,
    }

    /// Something the mouse did. See `term::MouseEvent`.
    struct MouseEvent {
        kind: MouseKind,
        button: MouseButton,
        row: u16,
        cell: u16,
        after: bool,
        beyond: i32,
        clicks: u8,
        shift: bool,
        ctrl: bool,
        alt: bool,
    }

    /// Something for the clipboard.
    #[derive(Default)]
    struct Copied {
        /// Whether anything is new since the last call.
        fresh: bool,
        text: String,
        /// It is what the last command printed. Empty when there is none.
        output: bool,
        /// It is all of the session's text.
        everything: bool,
    }

    /// A paste to ask about. See `term::Question`.
    #[derive(Default)]
    struct Question {
        fresh: bool,
        /// Hidden signs are the reason; otherwise the lines are.
        hidden_controls: bool,
        /// It would run something that can't be read in it.
        runs_unseen: bool,
        shown: String,
        text: String,
    }

    #[derive(Debug)]
    enum LinkKind {
        None,
        Web,
        Mail,
        File,
    }

    /// The answer to `find_link`. See `term::Found`.
    struct Link {
        fresh: bool,
        open: bool,
        kind: LinkKind,
        address: String,
        /// The line in a file, or 0.
        line: u32,
        text_differs: bool,
    }

    #[derive(Debug)]
    enum AskedKind {
        None,
        /// What was selected last, at this place.
        Paste,
        Menu,
    }

    /// What the middle or right button asks for. See `term::Asked`.
    struct Asked {
        kind: AskedKind,
        /// Something is selected.
        selected: bool,
        link: Link,
    }

    /// A key going down or up. See `term::KeyPress`.
    #[derive(Debug, Default, Clone)]
    struct KeyPress {
        position: u32,
        shift: bool,
        ctrl: bool,
        alt: bool,
        meta: bool,
        repeat: bool,
        release: bool,
        text: String,
    }

    /// Whether and how a session ended.
    struct End {
        ended: bool,
        /// The program's code.
        code: i32,
        /// The session itself broke, not its program.
        broken: bool,
        /// Why, for programmers.
        reason: String,
    }

    #[derive(Debug)]
    enum TroubleKind {
        /// No program was named.
        NoProgram,
        /// The folder in `what` does not exist.
        NoFolder,
        /// The system gave no terminal.
        NoTerminal,
        /// The program in `what` could not be started.
        NotStarted,
        /// It runs already, with another version of this program.
        OtherVersion,
    }

    /// Why a session could not start. The window has the words.
    #[derive(Debug)]
    struct TroubleData {
        kind: TroubleKind,
        what: String,
        /// The system's number for its reason, 0 without one.
        number: i32,
    }

    /// How a session stands. See `projects::State`.
    #[derive(Debug)]
    enum StateKind {
        Idle,
        Working,
        NeedsYou,
        Finished,
        Failed,
    }

    /// What the words in the row of a session are.
    #[derive(Debug, Default)]
    enum WordsKind {
        #[default]
        Nothing,
        /// By the AI, or as it says itself what it does.
        Said,
        /// By the person.
        Asked,
        /// The rest name what the AI does, or would do if the person lets it.
        Command,
        Change,
        Read,
        Search,
        Page,
        LookUp,
        Helper,
        /// It asks the person this.
        Question,
        /// It wants to begin with its plan. There are no words.
        Plan,
        Tool,
        /// Other AIs work for it. The words are how many.
        Calls,
        /// It looks at a picture, or makes one.
        Look,
        Draw,
    }

    /// How often a chat called one AI.
    #[derive(Debug, Clone, PartialEq)]
    struct CountData {
        /// The command of that AI, and its name.
        assistant: String,
        name: String,
        all: u32,
        running: u32,
        /// Those that ended without an answer.
        failed: u32,
    }

    /// The tint of the window. See `settings::Glass`.
    #[derive(Debug)]
    enum Tint {
        Smoke,
        Blue,
        Teal,
    }

    /// One session, as the sidebar shows it.
    #[derive(Debug, Clone, PartialEq)]
    struct SessionData {
        id: u32,
        /// 0 for "Other".
        project: u32,
        /// Empty when nothing gives it a name.
        name: String,
        state: StateKind,
        /// What finished was a reply, not a command.
        reply: bool,
        /// Something ended there that nobody has seen yet.
        unread: bool,
        /// An AI has finished its reply here and was asked nothing since.
        done: bool,
        /// Something happened while the person was away, see `away`.
        away: bool,
        /// Claude Code runs in it.
        claude: bool,
        /// An AI runs in it whose conversations can be read.
        talks: bool,
        /// The command of the AI that runs in it, or empty.
        assistant: String,
        assistant_name: String,
        /// It tells its profile, which is empty for the usual one.
        has_profile: bool,
        profile: String,
        /// The account it uses, where there are several.
        account: String,
        /// How full its conversation is, in percent. 0 when nobody knows.
        full: u8,
        folder: String,
        /// Its folder could become a project.
        offers_project: bool,
        branch: String,
        /// What it printed last, if the person wants three lines.
        line: String,
        /// The last thing in its conversation. See `rows::words`.
        words_kind: WordsKind,
        words: String,
        /// The AIs its conversation called.
        calls: Vec<CountData>,
        /// Where it serves pages on this computer, or empty.
        address: String,
        /// It is on a server, and which one, if its command says so.
        on_server: bool,
        server: String,
        /// The command that ran last, where the person writes commands.
        last: String,
        /// How long it has stood like this, or -1 when that says nothing. At rest,
        /// since something happened there.
        minutes: i32,
        /// How far it is in percent, or -1.
        progress: i32,
        progress_failed: bool,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct ProjectData {
        id: u32,
        name: String,
        folder: String,
        /// The output of its sessions is kept.
        keeps: bool,
        /// Counted from 1, or 0 for none.
        colour: u8,
        /// Its sessions are not listed.
        folded: bool,
        /// The account of Claude Code its sessions use. Empty leaves it to the
        /// shell.
        account: String,
    }

    /// A conversation that is not open now.
    #[derive(Debug, Clone, PartialEq)]
    struct EarlierData {
        name: TalkName,
        folder: String,
        title: String,
        /// The project its folder belongs to, or 0.
        project: u32,
        minutes: i32,
        /// The AIs it called.
        calls: Vec<CountData>,
    }

    /// Sessions that need the person.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct WaitingData {
        count: u32,
        /// The one that waits longest, or 0.
        longest: u32,
        minutes: u32,
    }

    /// Everything the window shows about projects and sessions.
    struct DeskView {
        projects: Vec<ProjectData>,
        /// From top to bottom.
        sessions: Vec<SessionData>,
        /// Those side by side now.
        shown: Vec<u32>,
        /// Those in windows of their own.
        apart: Vec<u32>,
        /// The one that comes down from the upper edge, or 0.
        dropped: u32,
        /// The one that has the keyboard, or 0.
        focused: u32,
        waiting: WaitingData,
        /// Those among them that are not in front of the person.
        elsewhere: WaitingData,
        sidebar_hidden: bool,
        /// 0 for the usual one.
        sidebar_width: u32,
        /// The sessions without a project are not listed.
        others_folded: bool,
        /// The last conversations that are not open, the newest first.
        earlier: Vec<EarlierData>,
        earlier_folded: bool,
        /// Those that belong side by side, even while one hides the others.
        together: Vec<u32>,
        /// The focused one hides those beside it.
        whole: bool,
        /// What the first column and the upper row have of the place.
        across: f64,
        down: f64,
        /// A session was closed that can come back.
        can_reopen: bool,
        /// The limits of the accounts in use.
        limits: Vec<LimitData>,
    }

    /// What the person may want to run.
    #[derive(Debug, Clone)]
    struct GuessData {
        line: String,
        /// What is shown of it.
        shown: String,
        is_file: bool,
    }

    /// The answer to what was typed in a session.
    #[derive(Debug, Default)]
    struct GuessesData {
        fresh: bool,
        session: u32,
        line: String,
        guesses: Vec<GuessData>,
    }

    /// A message or command the person saved to use again.
    struct TextData {
        id: u32,
        command: bool,
        text: String,
        /// The project it is offered in, or 0 for all.
        project: u32,
    }

    /// How much of an allowance is used.
    #[derive(Clone, Debug, PartialEq)]
    struct LimitData {
        /// The command of the program.
        assistant: String,
        /// Its folder, where there are several.
        account: String,
        /// `session`, or something with `week`.
        name: String,
        /// In percent.
        used: u8,
        /// When it begins anew, such as `Dec 29, 4:20pm (Asia/Damascus)`.
        resets: String,
        /// The same in seconds since 1970, or 0.
        renews: i64,
        /// When the program said so, in seconds since 1970. 0 where it was asked.
        told: i64,
    }

    #[derive(Debug)]
    enum AlertKind {
        NeedsYou,
        /// It was told before, and nobody has looked.
        StillNeedsYou,
        ReplyFinished,
        CommandFinished,
        CommandFailed,
        /// A program says something of its own.
        Message,
    }

    /// Something the person should hear about.
    #[derive(Debug)]
    struct AlertData {
        session: u32,
        kind: AlertKind,
        /// How a command failed.
        code: i32,
        /// Plain text of a program: what it asks, or the command.
        text: String,
    }

    /// What a look at the sessions brought.
    #[derive(Default)]
    struct News {
        /// `view` says something else now.
        changed: bool,
        /// The settings file was changed.
        settings: bool,
        alerts: Vec<AlertData>,
        /// There is a shorter way for what was done.
        ways: Vec<LongWay>,
    }

    /// What can be done the long way.
    #[derive(Debug)]
    enum LongWay {
        None,
        /// Copying and pasting by the menu.
        Copy,
        Paste,
        /// Going to other sessions with the mouse.
        Sessions,
        /// Turning the wheel for a long way up.
        Scroll,
        /// Finding an earlier conversation with Claude Code itself.
        Resume,
        /// Looking at changes as text.
        Changes,
        /// Typing the same long command again.
        Saved,
    }

    /// A server of the person, by the name they gave it.
    #[derive(Debug, PartialEq, Eq)]
    struct ServerData {
        name: String,
        /// Who one is there and its address, as far as that is known.
        place: String,
    }

    #[derive(Debug)]
    enum NoticeKind {
        /// Saved data was damaged and is in the folder in the text now.
        Damaged,
        /// Another window saves already, so this one doesn't.
        SavedElsewhere,
        /// The same, and that window is the program under its old name.
        OldIsOpen,
        /// Nothing can be saved. The number is the system's reason.
        NotSaved,
        /// The lines in the text can't be used.
        Settings,
        /// A setting could not be written. The number is the system's reason.
        SettingsNotSaved,
    }

    #[derive(Debug)]
    struct NoticeData {
        kind: NoticeKind,
        text: String,
        number: i32,
    }

    /// What the line at the foot of a session is about.
    #[derive(Debug, Default)]
    enum GuideKind {
        #[default]
        Nothing,
        /// A command can be typed.
        Idle,
        /// The parts of the one being typed.
        Typing,
        /// It isn't whole yet.
        More,
        /// A password is wanted, and not shown.
        Password,
        /// How to leave the program.
        Leave,
        /// The program waits for text.
        Text,
        /// It takes its time.
        Running,
        Done,
        Failed,
        /// Claude asks for permission, for something that can be undone.
        Asks,
        /// The same for what can't be.
        AsksGrave,
        /// How to talk to Claude.
        Claude,
        /// What to do in the practice folder.
        Lesson,
    }

    /// What a button beside the guide leads to.
    #[derive(Debug, Default)]
    enum WayKind {
        #[default]
        Nowhere,
        Claude,
        Practice,
    }

    /// A task in plain words, the command for it, and how well it fits.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct TaskData {
        title: String,
        line: String,
    }

    /// What Claude asks permission for.
    #[derive(Debug, Default)]
    enum WishKind {
        #[default]
        Nothing,
        Command,
        Create,
        Edit,
        Read,
        Fetch,
    }

    /// A question of Claude, and the command or file it is about.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct WishData {
        kind: WishKind,
        text: String,
    }

    /// A part of a command, and what it means.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct GuidePart {
        text: String,
        words: String,
    }

    /// What to say at the foot of a session, in the language that was asked for.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct GuideData {
        kind: GuideKind,
        words: String,
        parts: Vec<GuidePart>,
        way: WayKind,
        /// Ask again after so many milliseconds. 0 when something will tell.
        again: u32,
    }

    /// A command that waits for a second word, because it can't be undone.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct HeldCommand {
        /// Whether there is one.
        held: bool,
        /// It could break the computer.
        grave: bool,
        line: String,
        /// What it would do, and what is worth knowing.
        title: String,
        about: String,
        /// The same with the bin, or empty.
        safer: String,
    }

    #[derive(Debug)]
    enum OfferKind {
        None,
        /// A conversation, with its topic.
        Talk,
        /// A command.
        Command,
        /// What could help after a mistake: a word that was meant.
        Meant,
        /// A place on the server for the branch.
        Upstream,
        /// Who has the port.
        Port,
        /// The package of a program.
        Package,
    }

    /// What ran in a session the last time and could go on, or what could help
    /// after a mistake.
    #[derive(Debug)]
    struct Offer {
        kind: OfferKind,
        text: String,
    }

    /// Whether a message stands in Claude's own box.
    #[derive(Debug)]
    enum InTheBox {
        /// There is no box to see now.
        Unknown,
        Yes,
        No,
    }

    /// Whether an AI would take a message now.
    #[derive(Debug)]
    enum MaySend {
        Yes,
        /// It works on something.
        Working,
        /// It waits for a permission or an answer, which a message must not give.
        Asks,
        /// It doesn't say what it does.
        Unknown,
        /// There is none that takes one.
        Nobody,
    }

    #[derive(Debug)]
    enum SendingState {
        Typing,
        /// All of it was sent.
        Sent,
        /// It stopped: Claude is busy or asks something.
        StateChanged,
        /// It stopped: the letters did not appear.
        NotShown,
        /// It stopped: a picture was not taken.
        NoPicture,
        /// It stands behind what was in the box before, and was not sent.
        HeldText,
        /// Claude Code is gone.
        Ended,
    }

    /// How far a message is.
    #[derive(Debug, PartialEq)]
    struct Sending {
        state: SendingState,
        /// Letters typed, of how many.
        done: u32,
        all: u32,
    }

    /// A part of a text. Marked where it fits a search.
    #[derive(Debug, Clone, PartialEq)]
    struct Span {
        text: String,
        marked: bool,
    }

    /// A conversation that fits a search. See `find::TalkFound`.
    #[derive(Debug)]
    struct TalkData {
        name: TalkName,
        folder: String,
        title: Vec<Span>,
        line: Vec<Span>,
        /// When it last changed, in seconds since 1970.
        at: i64,
        /// The session where it runs now, or 0.
        session: u32,
        /// Another AI or a command asked there, not the person.
        is_call: bool,
    }

    /// A command that fits a search. See `find::RanFound`.
    #[derive(Debug)]
    struct RanData {
        line: String,
        spans: Vec<Span>,
        /// Empty when it is not known.
        folder: String,
        /// 0 when it is not known.
        at: i64,
        failed: bool,
        /// How it ended is known, and how many seconds it took.
        ended: bool,
        code: i32,
        took: u32,
    }

    /// A file of the project that fits a search.
    #[derive(Debug)]
    struct FileData {
        /// From the top of the project on.
        path: String,
        spans: Vec<Span>,
    }

    /// Something the person chose in the search, and how much that counts now.
    #[derive(Debug)]
    struct ChosenData {
        name: String,
        weight: f64,
    }

    /// The answer to a search.
    #[derive(Debug, Default)]
    struct FoundData {
        fresh: bool,
        text: String,
        talks: Vec<TalkData>,
        commands: Vec<RanData>,
        files: Vec<FileData>,
        /// Where the paths of files begin.
        root: String,
        /// How many of each there are in all.
        talks_many: u32,
        commands_many: u32,
        files_many: u32,
        /// Not everything has been read yet.
        learning: bool,
    }

    /// Whether a text fits a search. See `find::Wanted`.
    #[derive(Debug)]
    struct Fit {
        fits: bool,
        exact: bool,
        spans: Vec<Span>,
    }

    /// What a part of a page is.
    #[derive(Debug)]
    enum BlockKind {
        Text,
        Heading,
        /// Always from the left.
        Code,
        Table,
        /// A line across the page.
        Rule,
    }

    /// Where the words of a cell stand.
    #[derive(Debug)]
    enum CellPlace {
        /// Where the table begins.
        Start,
        Middle,
        End,
    }

    /// Words of one look. A `\n` begins a new line of the same paragraph.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct RunData {
        text: String,
        strong: bool,
        slanted: bool,
        struck: bool,
        code: bool,
        /// Where a click leads, not looked at yet. Empty without one.
        link: String,
    }

    #[derive(Debug, PartialEq, Eq)]
    struct CellData {
        runs: Vec<RunData>,
        place: CellPlace,
    }

    /// A paragraph, or what stands in the place of one.
    #[derive(Debug, PartialEq, Eq)]
    struct BlockData {
        kind: BlockKind,
        /// It begins on the right. The columns of a table do, too.
        right: bool,
        /// Of a heading, from 1.
        level: u8,
        /// How many lists it stands in.
        depth: u8,
        /// What stands before the first paragraph of an item in a list.
        sign: String,
        /// How many quotes it stands in.
        quoted: u8,
        runs: Vec<RunData>,
        /// Of a table.
        columns: u32,
        /// Row after row. The first row is the head.
        cells: Vec<CellData>,
    }

    /// A reply, ready to be laid out. See `page::page`.
    #[derive(Debug, PartialEq, Eq)]
    struct PageData {
        blocks: Vec<BlockData>,
        /// It goes on, but nobody would read that much.
        cut: bool,
    }

    /// A conversation held in a session.
    #[derive(Debug, Default)]
    struct ConversationData {
        known: bool,
        name: TalkName,
        folder: String,
    }

    /// What happened in a session while the person was away.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct AwayData {
        known: bool,
        /// How long they were.
        minutes: u32,
        kind: AlertKind,
        /// What a command ended with.
        code: i32,
        /// How long it had worked, in seconds.
        took: u32,
        /// The command.
        line: String,
        /// Where the file of the conversation ended when they left.
        begin: u64,
    }

    /// The end of a conversation.
    #[derive(Debug, Default, Clone, PartialEq, Eq)]
    struct RecentData {
        fresh: bool,
        turn: u32,
        /// It could be read.
        known: bool,
        /// What the person said last, and the end of Claude's last words.
        asked: String,
        said: String,
        /// How many files were written to, and commands run.
        files: u32,
        commands: u32,
        /// A picture as an address that holds all of it, or empty.
        picture: String,
        /// Everything the person said, the oldest first, if that was asked.
        messages: Vec<MessageData>,
    }

    /// See `claude::Message`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct MessageData {
        place: u64,
        at: i64,
        /// Its beginning, on one line.
        text: String,
    }

    /// See `claude::Reply`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct ReplyData {
        place: u64,
        /// The message, on one line.
        question: String,
        at: i64,
        /// Markdown.
        text: String,
    }

    /// Which conversation: the command of its AI, where that keeps its things, and
    /// its name there.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct TalkName {
        /// The command of its program.
        assistant: String,
        /// The folder where that keeps its things: with Claude Code, the one of
        /// the account.
        home: String,
        id: String,
    }

    #[derive(Debug, Default)]
    enum CallState {
        #[default]
        Runs,
        Answered,
        /// It ended without an answer.
        Failed,
    }

    /// A conversation that a chat began with an AI.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct CallData {
        name: TalkName,
        assistant_name: String,
        /// What it was asked, in one sentence.
        title: String,
        state: CallState,
        /// What it does now, if it runs and that is known. See `WordsKind`.
        step_kind: WordsKind,
        step: String,
        /// The beginning of its answer, or why there is none.
        text: String,
        /// When it began, and when it was asked last, in seconds since 1970.
        began: i64,
        asked: i64,
        /// When the last of it was written.
        ended: i64,
        /// The message of the person during which it began, or 0.
        group: u64,
    }

    /// A message of the person, during which calls began.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct GroupData {
        place: u64,
        at: i64,
        question: String,
    }

    #[derive(Debug, Default)]
    enum PieceKind {
        #[default]
        Asked,
        Said,
        /// The last thing it said to a question.
        Answer,
        Steps,
        /// It called an AI itself.
        Call,
    }

    /// A piece of a conversation with an AI that was called.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct PieceData {
        kind: PieceKind,
        at: i64,
        /// What was said, as Markdown.
        text: String,
        /// Steps of one kind, one after the other.
        deed: WordsKind,
        details: Vec<String>,
        /// How many of them did not work.
        failed: u32,
        /// Which of its own calls it is.
        call: u32,
        /// The person asked this, or what this answers.
        own: bool,
    }

    /// The calls of a chat, or one of them.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct CalledData {
        fresh: bool,
        /// The number that came with the question.
        turn: u32,
        known: bool,
        /// The newest first. Of one call, those that it made itself.
        calls: Vec<CallData>,
        /// Only of a chat, the newest first.
        groups: Vec<GroupData>,
        /// Only of a chat: how often it called each AI.
        counts: Vec<CountData>,
        /// The rest is only there for one call.
        call: CallData,
        pieces: Vec<PieceData>,
        /// The command of the AI that called it, and its name.
        caller: String,
        caller_name: String,
        folder: String,
        folder_is_there: bool,
        /// The person has asked last.
        own: bool,
    }

    /// What was read of a conversation.
    #[derive(Debug, Default)]
    struct ReadData {
        fresh: bool,
        /// The number that came with the question.
        turn: u32,
        /// There is a file of it.
        saved: bool,
        /// The newest first.
        replies: Vec<ReplyData>,
        /// There are no older ones.
        all: bool,
    }

    /// What there is to say about the changes in a folder.
    #[derive(Debug, Default, PartialEq)]
    enum ChangesState {
        /// They are here, perhaps none.
        #[default]
        Shown,
        /// The `git` program is missing.
        NoGit,
        /// Git does not keep the folder.
        NotKept,
        /// The folder belongs to somebody else.
        Foreign,
        Failed,
        /// Nothing is saved of the conversation yet.
        NoTalk,
    }

    /// See `changes::Kind`.
    #[derive(Debug, PartialEq)]
    enum ChangeKind {
        Changed,
        New,
        Gone,
        Renamed,
    }

    /// See `changes::Mark`.
    #[derive(Debug, PartialEq)]
    enum LineKind {
        /// Lines that stayed are left out here. The number is the next one's.
        Gap,
        Same,
        Added,
        Removed,
    }

    /// See `changes::code::Token`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum TokenKind {
        Word,
        Text,
        Number,
        Comment,
    }

    /// A part of a line of code, in the units of a `QString`.
    #[derive(Clone, Debug, PartialEq)]
    struct TokenData {
        from: u32,
        length: u32,
        kind: TokenKind,
    }

    /// See `changes::Line`.
    #[derive(Clone, Debug, PartialEq)]
    struct LineData {
        kind: LineKind,
        number: u32,
        text: String,
        /// The parts that are not plain, one after the other.
        tokens: Vec<TokenData>,
    }

    /// See `changes::Change`.
    #[derive(Clone, Debug, PartialEq)]
    struct ChangeData {
        path: String,
        /// Empty unless it was renamed.
        before: String,
        kind: ChangeKind,
        added: u32,
        removed: u32,
        binary: bool,
        cut: bool,
        lines: Vec<LineData>,
    }

    /// What changed in the files of a project.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct ChangesData {
        fresh: bool,
        /// The number that came with the question.
        turn: u32,
        state: ChangesState,
        /// The project's folder.
        root: String,
        files: Vec<ChangeData>,
        /// There are more files.
        cut: bool,
    }

    /// See `settings::Act`.
    #[derive(Debug)]
    enum ActKind {
        None,
        NewSession,
        Split,
        Close,
        NextWaiting,
        Sidebar,
        Switch,
        Next,
        Previous,
        Copy,
        Paste,
        Flip,
        Bigger,
        Smaller,
        NormalSize,
        Palette,
        Find,
        Write,
        Read,
        Settings,
        GoLeft,
        GoRight,
        GoUp,
        GoDown,
        Whole,
        Reopen,
        CommandBefore,
        CommandAfter,
        CopyOutput,
        Changes,
        Calls,
        Fold,
        Hints,
        Messages,
        Speak,
        /// To a session, by its place in the sidebar. The first stands for all.
        Go1,
        Go2,
        Go3,
        Go4,
        Go5,
        Go6,
        Go7,
        Go8,
        Go9,
    }

    /// See `settings::Settings`. Where two would say the same, neither means
    /// "as the desktop".
    struct SettingsData {
        arabic: bool,
        english: bool,
        day: bool,
        night: bool,
        tint: Tint,
        /// As it is now, and as it stands in the file.
        text_size: f64,
        chosen_size: f64,
        /// The other Arabic font.
        naskh: bool,
        /// The letters of everything else.
        latin_font: String,
        line_space: f64,
        /// Where the helper asks, and which model.
        ai_address: String,
        ai_model: String,
        /// Voice typing: always one language, and the person's own words.
        voice_english: bool,
        voice_arabic: bool,
        voice_words: String,
        night_colours: String,
        day_colours: String,
        solid_panels: bool,
        alerts: bool,
        remind: bool,
        clean_copy: bool,
        shorter_ways: bool,
        arrows_follow_text: bool,
        keep_output: bool,
        stay_awake: bool,
        claude_limits: bool,
        calls: bool,
        tell_away: bool,
        keep_running: bool,
        check_updates: bool,
        /// About how many lines of output a session keeps.
        scrollback: u32,
        /// How many lines each session has in the sidebar.
        row_lines: u8,
        /// The names of the advanced features that are on.
        extras: Vec<String>,
        editor: String,
        /// Where they stand.
        file: String,
    }

    /// What it would mean to take a settings file over.
    enum Weight {
        /// It is none.
        Wrong,
        Fine,
        /// The output that was kept would be deleted.
        Forgets,
    }

    /// How the window was the last time. 0 by 0 when it is the first.
    struct WindowData {
        width: u32,
        height: u32,
        maximised: bool,
    }

    extern "Rust" {
        type Desk;

        /// Opens what was saved in a folder. This always works. The keeper is
        /// the program with which sessions go on without the window, or empty.
        fn open_desk(data: &str, settings_file: &str, keeper: &str) -> Box<Desk>;
        fn settings(self: &Desk) -> SettingsData;
        /// Changes one setting, with a value as it stands in the file.
        fn change_setting(self: &mut Desk, name: &str, value: &str) -> bool;
        /// The settings file as it stands.
        fn settings_text(self: &Desk) -> String;
        /// The one of the first day. What the person said about terminals stays,
        /// so that they are not asked again.
        fn usual_settings(self: &Desk) -> String;
        /// What it would mean to take another settings file over.
        fn weigh_settings(self: &Desk, text: &str) -> Weight;
        fn replace_settings(self: &mut Desk, text: &str) -> bool;
        fn change_text_size(self: &mut Desk, points: f64);
        /// What a key does, by its place.
        fn act(self: &Desk, place: u32, shift: bool, ctrl: bool, alt: bool, meta: bool) -> ActKind;
        /// The same with the usual keys, for a session without a desk.
        fn usual_act(place: u32, shift: bool, ctrl: bool, alt: bool, meta: bool) -> ActKind;
        /// The keys of an act, as people write them.
        fn keys_of(self: &Desk, act: ActKind) -> String;
        /// Something was done the long way. Returns whether to tell of the short one.
        fn went_long(self: &mut Desk, way: LongWay) -> bool;
        /// Keys did it, so the person knows them.
        fn went_short(self: &mut Desk, act: ActKind);
        /// The servers with a name. None while the person doesn't want them.
        fn servers(self: &mut Desk) -> Vec<ServerData>;
        fn usual_keys(act: ActKind) -> String;
        /// The commands of the AIs that a session can be known by.
        fn assistants() -> Vec<String>;
        /// The word for the account of a program, or empty for the usual one.
        fn account_name(assistant: &str, folder: &str) -> String;
        /// How an AI is called, by the command that starts it. Empty for another word.
        fn assistant_name(command: &str) -> String;
        /// Whether keys can do it.
        fn can_have_keys(act: ActKind) -> bool;
        /// The letter on a key of an English keyboard, or empty.
        fn letter_at(place: u32) -> String;
        /// The names of the blanks in a saved command.
        fn blanks(text: &str) -> Vec<String>;
        /// The command with these in its blanks, in their order.
        fn filled(text: &str, values: &[String]) -> String;
        /// Whether the person has turned on what it belongs to.
        fn offers(self: &Desk, act: ActKind) -> bool;
        /// A key and those held down as people write them. Empty when they are
        /// needed for writing.
        fn key_name(place: u32, shift: bool, ctrl: bool, alt: bool, meta: bool) -> String;
        /// Gives an act other keys, or none. The act that had them loses them.
        fn change_keys(self: &mut Desk, act: ActKind, keys: &str) -> bool;
        fn take_notices(self: &mut Desk) -> Vec<NoticeData>;
        fn view(self: &Desk) -> DeskView;
        /// Asks every session but one how often a text is in it.
        fn count_elsewhere(self: &mut Desk, but: u32, text: &str, pattern: bool);
        /// What they said so far, those with none left out. `all` says whether
        /// everyone has answered.
        fn counted_elsewhere(self: &Desk, all: &mut bool) -> Vec<Elsewhere>;
        fn window(self: &Desk) -> WindowData;
        fn set_window(self: &mut Desk, window: WindowData);
        fn set_sidebar_hidden(self: &mut Desk, hidden: bool);
        fn set_sidebar_width(self: &mut Desk, width: u32);
        /// Lists the sessions of a project, or not. 0 stands for those without.
        fn set_folded(self: &mut Desk, project: u32, folded: bool);
        fn set_earlier_folded(self: &mut Desk, folded: bool);
        fn away(self: &Desk, id: u32) -> AwayData;
        fn forget_away(self: &mut Desk, id: u32);
        fn last_lines(self: &Desk, id: u32) -> Vec<String>;

        /// Starts the shell of a session that is in the list. If it throws,
        /// `why` says why.
        #[cxx_name = "start"]
        fn start_in_window(
            self: &mut Desk,
            id: u32,
            cols: u16,
            rows: u16,
            why: &mut TroubleData,
        ) -> Result<Box<Session>>;
        fn is_through(self: &Desk, id: u32) -> bool;
        fn forget_run(self: &mut Desk, id: u32);
        /// Looks at one session again, because it has news.
        fn refresh(self: &mut Desk, id: u32, active: bool) -> News;
        /// Looks at everything again. Once a second.
        fn tick(self: &mut Desk, active: bool) -> News;

        fn open_session(self: &mut Desk) -> u32;
        fn open_in_project(self: &mut Desk, project: u32) -> u32;
        fn open_in_folder(self: &mut Desk, folder: &str) -> u32;
        /// Opens a session that runs a command and goes away when that went well.
        /// The title may be empty.
        fn run_in_folder(self: &mut Desk, folder: &str, words: &[String], title: &str) -> u32;
        fn split(self: &mut Desk) -> u32;
        fn show(self: &mut Desk, id: u32);
        fn show_beside(self: &mut Desk, id: u32, other: u32);
        fn show_alone(self: &mut Desk, id: u32);
        fn show_next_waiting(self: &mut Desk) -> u32;
        /// Which session stands at a place in the sidebar, counted from 1, or 0.
        fn session_at(self: &Desk, place: usize) -> u32;
        /// Gives a session a window of its own, or takes it back into this one.
        fn set_apart(self: &mut Desk, id: u32, apart: bool);
        /// Takes the session that comes down from the upper edge out of the
        /// window, and says which it is.
        fn drop_down(self: &mut Desk) -> u32;
        /// The session a process runs in, or 0.
        fn session_of(self: &Desk, process: u32) -> u32;
        /// Opens a session out of sight, for a program in another one, with a line
        /// that waits at its prompt. Returns 0 when that was asked for too often.
        fn open_behind(self: &mut Desk, from: u32, folder: &str, line: &str) -> u32;
        /// What a program in a session says to the person, fit to be shown. Empty
        /// when it said something just now.
        fn hear(self: &mut Desk, id: u32, words: &str) -> String;
        /// The name of a file that such a program wants to show, fit to be shown.
        /// Empty when that was asked for too often.
        fn offer_page(self: &mut Desk, file: &str) -> String;
        /// What was saved for the project of a session and for all projects.
        fn saved_texts(self: &Desk, session: u32) -> Vec<TextData>;
        /// Saves a text for the project of a session, or for all with 0.
        fn keep_text(self: &mut Desk, text: &str, command: bool, session: u32) -> bool;
        fn forget_text(self: &mut Desk, id: u32);
        /// What a session ran last, or empty.
        fn last_command(self: &Desk, session: u32) -> String;
        /// Which of those is out of sight in spite of its window, or 0.
        fn set_hidden(self: &mut Desk, id: u32);
        fn step(self: &mut Desk, places: i32);
        /// Gives the focused session the whole place, or brings the others back.
        fn toggle_whole(self: &mut Desk);
        /// Moves the lines between the sessions side by side.
        fn set_lines(self: &mut Desk, across: f64, down: f64);
        /// Brings back the session that was closed last. Returns it, or 0.
        fn reopen(self: &mut Desk) -> u32;
        fn rename(self: &mut Desk, id: u32, name: &str);
        /// 0 moves to the end.
        fn move_session(self: &mut Desk, id: u32, before: u32);
        fn add_project(self: &mut Desk, folder: &str) -> u32;
        fn make_project(self: &mut Desk, id: u32);
        fn remove_project(self: &mut Desk, project: u32);
        fn move_project(self: &mut Desk, project: u32, before: u32);
        fn set_keeps(self: &mut Desk, project: u32, keeps: bool);
        fn set_colour(self: &mut Desk, project: u32, colour: u8);
        /// Asks for the limits again.
        fn refresh_limits(self: &Desk);
        /// The folders of the accounts of Claude Code there are now.
        fn accounts(self: &mut Desk) -> Vec<String>;
        /// An empty account leaves it to the shell.
        fn set_account(self: &mut Desk, project: u32, account: &str);

        /// What closing a session would stop, in words.
        fn stops(self: &Desk, id: u32) -> Vec<String>;
        /// What closing the window would stop. The rest goes on without it.
        fn stops_all(self: &Desk) -> Vec<String>;
        /// What ending all sessions would stop.
        fn stops_everything(self: &Desk) -> Vec<String>;
        /// Whether something works that goes on without the window.
        fn works(self: &Desk) -> bool;
        fn close(self: &mut Desk, id: u32);
        /// Leaves all sessions, or ends them all with `stop`.
        fn quit(self: &mut Desk, stop: bool);

        /// Looks for conversations and commands. The answer comes later.
        /// Files are looked for in the project of `folder`, if it isn't empty.
        fn search(self: &Desk, text: &str, most: u32, folder: &str);
        /// Remembers that the person chose something in the search.
        fn chose(self: &mut Desk, name: &str);
        fn often_chosen(self: &Desk) -> Vec<ChosenData>;
        /// Opens a session with Claude Code where the focused one is. The words
        /// wait there as a draft.
        fn start_claude(self: &mut Desk, words: &str) -> u32;
        /// Nobody looks at the answers any more.
        fn end_search(self: &Desk);
        /// Readable when there is an answer, or -1 when there never will be.
        fn found_fd(self: &Desk) -> i32;
        fn take_found(self: &mut Desk) -> FoundData;
        /// Runs a command in a session whose shell waits for one. With hidden signs
        /// in it, it only stands there, once the person has allowed it. Returns
        /// whether it runs.
        fn run_line(self: &Desk, session: u32, line: &str) -> bool;
        /// Puts it at the prompt of a session.
        fn put_line(self: &Desk, session: u32, line: &str);
        /// Asks what a person may want who typed this in a session.
        fn guess(self: &Desk, session: u32, line: &str);
        /// Readable when there is an answer, or -1 when there never will be.
        fn guess_fd(self: &Desk) -> i32;
        fn take_guesses(self: &mut Desk) -> GuessesData;
        /// Forgets the commands, and learns the conversations again.
        fn clear_library(self: &mut Desk);
        fn fit(wanted: &str, text: &str) -> Fit;
        /// Whether a text begins on the right, by the rule of the terminal.
        fn starts_right(text: &str) -> bool;
        /// Reads Markdown. What it holds of other languages stays text.
        fn page(markdown: &str) -> PageData;
        /// Goes on with a conversation, or shows it where it runs.
        fn resume(self: &mut Desk, name: &TalkName, folder: &str) -> u32;
        /// Opens a session in which a call can go on, and puts the command for that
        /// at its prompt. Where its folder is gone, `instead` is taken. Returns the
        /// session, or 0 when that can't be typed safely.
        fn go_on(self: &mut Desk, name: &TalkName, folder: &str, instead: &str) -> u32;
        /// Puts a command at the prompt of a session, or of the focused one with
        /// 0, and doesn't run it.
        fn put_command(self: &mut Desk, id: u32, line: &str) -> u32;

        fn conversation(self: &Desk, id: u32) -> ConversationData;

        fn may_send(self: &Desk, id: u32) -> MaySend;
        /// Begins to type a message. Returns whether it may.
        fn send_message(self: &mut Desk, id: u32, text: &str) -> bool;
        /// The path of a picture as the AI in a session takes it when it is pasted.
        fn pasted_path(self: &Desk, id: u32, path: &str) -> String;
        /// Types on. Every 30 ms, until it says something else than `Typing`.
        fn go_on_sending(self: &mut Desk, id: u32) -> Sending;
        /// Leaves the rest untyped.
        fn stop_sending(self: &mut Desk, id: u32);
        fn find_message(self: &Desk, id: u32, text: &str) -> InTheBox;
        /// The message that is being written in a session.
        fn draft(self: &Desk, id: u32) -> String;
        fn keep_draft(self: &Desk, id: u32, text: &str);
        /// The files of the pictures that go with it.
        fn pictures(self: &Desk, id: u32) -> Vec<String>;
        fn keep_pictures(self: &Desk, id: u32, pictures: &[String]);
        /// The notes on changes that are not in the message yet, as the window
        /// wrote them down.
        fn notes(self: &Desk, id: u32) -> String;
        fn keep_notes(self: &Desk, id: u32, notes: &str);
        /// An empty file for a new picture, only for the person. Empty when
        /// there can be none.
        fn new_picture(self: &Desk) -> String;

        fn offer(self: &Desk, id: u32) -> Offer;
        /// What to say to a beginner about a session. `typed` is what stands at
        /// the prompt, and `more` says that the shell asks for the rest.
        /// `asked` is what Claude asks for.
        fn guide(
            self: &mut Desk,
            id: u32,
            typed: &str,
            more: bool,
            asked: &WishData,
            arabic: bool,
        ) -> GuideData;
        /// Whether what stands at the prompt should not run without a second word.
        fn hold(self: &Desk, id: u32, arabic: bool) -> HeldCommand;
        /// The same for a line that is written somewhere else and is to run there.
        fn hold_line(self: &Desk, id: u32, line: &str, arabic: bool) -> HeldCommand;
        /// Puts another line in its place, and doesn't run it.
        fn put_instead(self: &Desk, id: u32, line: &str);
        /// Explains everything again.
        fn forget_learned(self: &mut Desk);
        /// Nobody has used this program here before, nor said how well they know
        /// terminals.
        fn is_first(self: &Desk) -> bool;
        /// Takes the answer: "claude", "learn" or "known". It turns on the help
        /// that goes with it.
        fn begin(self: &mut Desk, answer: &str) -> bool;
        /// The answer, or empty.
        fn beginning(self: &Desk) -> String;
        /// Claude Code is on this computer.
        fn has_claude(self: &Desk) -> bool;
        /// Whether a session is in the home folder, which is no place to work.
        fn is_at_home(self: &Desk, id: u32) -> bool;
        /// Makes a folder of this name in the home folder, and says where it is.
        /// Empty when that is not possible.
        fn make_folder(self: &Desk, name: &str) -> String;
        /// Puts the practice files into their folder, begins with the first
        /// lesson, and says where that is. Empty when it isn't possible.
        fn begin_practice(self: &mut Desk, arabic: bool) -> String;
        /// The tasks that fit some words in any language, the best first. All
        /// of them without words. None while the setting is off.
        fn tasks(self: &Desk, wanted: &str, arabic: bool) -> Vec<TaskData>;
        fn accept(self: &mut Desk, id: u32);
        fn dismiss(self: &mut Desk, id: u32);
    }

    extern "Rust" {
        type Reader;

        fn open_reader() -> Result<Box<Reader>>;
        /// Reads the newest replies of a conversation. The answer comes later,
        /// and only if there is news or `turn` is another one than before.
        fn read(self: &Reader, turn: u32, name: &TalkName, most: u32);
        /// The same for a Markdown file. It comes as one reply, with its name in
        /// place of the message.
        fn read_file(self: &Reader, turn: u32, file: &str);
        /// Readable when there is an answer.
        fn wake_fd(self: &Reader) -> i32;
        fn take(self: &mut Reader) -> ReadData;
        /// Where a link on a page leads. `text` is what it says, `folder` the
        /// one its files are in.
        fn follow(address: &str, text: &str, folder: &str) -> Link;
    }

    /// What there is to say about speech.
    enum HeardKind {
        /// Nothing new.
        Nothing,
        /// Words while the person speaks.
        Live,
        /// The whole text, perhaps empty.
        Done,
        /// The models aren't there, or can't be used.
        Missing,
        Broken,
    }

    struct HeardData {
        kind: HeardKind,
        arabic: bool,
        /// What stays, or the whole text.
        sure: String,
        /// What may still change.
        open: String,
    }

    extern "Rust" {
        type Voice;

        /// Understands speech with the models of a folder. They are read when they
        /// are needed, and shared by all.
        fn open_voice(folder: &str) -> Box<Voice>;
        /// Begins to listen. Neither language means that it is found out.
        /// `command` says that a shell gets the text.
        fn begin(self: &mut Voice, english: bool, arabic: bool, words: &str, command: bool);
        /// Takes sound: 16000 values a second.
        fn sound(self: &Voice, sound: &[f32]);
        /// That was all. The text comes with `take`.
        fn end(self: &Voice);
        /// As if nothing was said.
        fn give_up(self: &mut Voice);
        /// Gives back the memory of the models.
        fn forget(self: &Voice);
        /// The next that is known by now.
        fn take(self: &mut Voice) -> HeardData;
    }

    extern "Rust" {
        type Recent;

        fn open_recent() -> Result<Box<Recent>>;
        /// Reads what was said last in a conversation. The answer comes later.
        fn words(self: &Recent, turn: u32, name: &TalkName);
        /// The same, with what was done from a place in its file on.
        fn since(self: &Recent, turn: u32, name: &TalkName, begin: u64);
        /// Reads a picture that the conversation calls `[Image #number]`.
        fn picture(self: &Recent, turn: u32, name: &TalkName, number: u32);
        /// Reads everything the person said in a conversation.
        fn messages(self: &Recent, turn: u32, name: &TalkName);
        /// Readable when there is an answer.
        fn wake_fd(self: &Recent) -> i32;
        fn take(self: &mut Recent) -> RecentData;
    }

    extern "Rust" {
        type Called;

        /// Reads calls that were found by the desk which saves in this folder.
        fn open_called(data: &str) -> Result<Box<Called>>;
        /// Reads the calls of a chat. The answer comes later, and only if there is
        /// news or `turn` is another one.
        fn list(self: &Called, turn: u32, name: &TalkName);
        /// The same for the conversation behind one call.
        fn read(self: &Called, turn: u32, name: &TalkName);
        /// Readable when there is an answer.
        fn wake_fd(self: &Called) -> i32;
        fn take(self: &mut Called) -> CalledData;
    }

    extern "Rust" {
        type Differ;

        fn open_differ() -> Result<Box<Differ>>;
        /// Looks what changed in the project that a folder belongs to: since the
        /// last commit, or since a conversation began when one is named. The
        /// answer comes later, and only if there is news or `turn` is another
        /// one than before.
        fn look(self: &Differ, turn: u32, folder: &str, name: &TalkName);
        /// Counts what changed there since the last commit. The files come
        /// without their lines.
        fn count(self: &Differ, turn: u32, folder: &str);
        /// Readable when there is an answer.
        fn wake_fd(self: &Differ) -> i32;
        fn take(self: &mut Differ) -> ChangesData;
    }

    extern "Rust" {
        type Session;

        /// Starts a program. An empty list means the person's own shell. If it
        /// throws, `why` says why.
        fn start_session(
            program: Vec<String>,
            folder: &str,
            cols: u16,
            rows: u16,
            why: &mut TroubleData,
        ) -> Result<Box<Session>>;
        fn send_text(self: &Session, text: &str);
        /// Which prompt it is that waits for a command, with nothing typed there,
        /// or -1.
        fn prompt(self: &Session) -> i64;
        fn send_key(self: &Session, press: KeyPress);
        fn send_focus(self: &Session, focused: bool);
        fn use_colours(self: &Session, colours: &Colours);
        /// Pastes a text, or asks about it first.
        fn paste(self: &Session, text: &str);
        fn paste_anyway(self: &Session, text: &str);
        fn take_question(self: &Session) -> Question;
        fn find_link(self: &Session, row: u16, cell: u16, open: bool);
        fn take_link(self: &Session) -> Link;
        /// Looks for a text and goes on by some places.
        fn find(self: &Session, text: &str, pattern: bool, step: i32);
        fn end_find(self: &Session);
        fn matches(self: &Session) -> Matches;
        fn send_mouse(self: &Session, event: MouseEvent);
        /// Turns the wheel by some lines. Up is negative.
        fn send_wheel(self: &Session, lines: i32, event: MouseEvent);
        /// Copies what is selected. Otherwise the key may go to the program.
        fn copy(self: &Session, press: KeyPress);
        /// The same, and then nothing is selected. Without a selection, the key
        /// goes to the program in any case.
        fn copy_or_key(self: &Session, press: KeyPress);
        /// Copies and marks what the last command printed. Nothing is told by
        /// an empty text.
        fn copy_output(self: &Session);
        /// Asks for all of the text. It comes as something copied.
        fn take_everything(self: &Session);
        fn find_hints(self: &Session);
        fn take_hints(self: &Session) -> HintsData;
        /// Asks for the output by commands.
        fn ask_outline(self: &Session);
        fn take_outline(self: &Session) -> OutlineData;
        /// Goes some commands down the output. Up is negative.
        fn go_to_command(self: &Session, places: i32);
        /// Shows the output from a row on.
        fn scroll_to(self: &Session, row: u32);
        fn take_asked(self: &Session) -> Asked;
        /// What was selected with the mouse since the last call, or empty.
        fn take_chosen(self: &Session) -> String;
        fn take_copied(self: &Session) -> Copied;
        /// Whether signs in a text turn the order of its letters around unseen.
        fn has_hidden_controls(text: &str) -> bool;
        /// The text with every hidden direction control written out.
        fn safe_copy(text: &str) -> String;
        fn resize(self: &Session, cols: u16, rows: u16, cell_width: u32, cell_height: u32);
        fn wake_fd(self: &Session) -> i32;
        /// Lets the wake rest until the next news. Look at the news after this.
        fn hush(self: &Session);
        /// Whether Left and Right follow the text on the screen.
        fn set_arrows_follow_text(self: &mut Session, follow: bool);
        /// See `term::Command::KeepOnTop`.
        fn keep_on_top(self: &Session, keep: bool);
        fn take_frame(self: &mut Session) -> Frame;
        /// Shows the paragraph of a row from its other side.
        fn flip(self: &mut Session, row: u16) -> Frame;
        /// The same screen with every row sent again.
        fn redraw(self: &mut Session) -> Frame;
        fn end(self: &Session) -> End;
    }
}

/// A session, as the window sees it.
pub struct Session {
    session: Arc<term::Session>,
    view: view::View,
}

fn start_session(
    program: Vec<String>,
    folder: &str,
    cols: u16,
    rows: u16,
    why: &mut ffi::TroubleData,
) -> Result<Box<Session>, SessionError> {
    let program = if program.is_empty() {
        usual_shell()
    } else {
        program.into_iter().map(OsString::from).collect()
    };
    let session = term::Session::start(SessionOptions {
        program,
        folder: folder.into(),
        cols,
        rows,
        before: String::new(),
        keep: None,
        variables: Vec::new(),
        lines: term::USUAL_LINES,
    })
    .inspect_err(|error| *why = trouble_of(error))?;
    Ok(Box::new(Session::new(Arc::new(session))))
}

/// The same error for the window, which says it in its own language.
fn trouble_of(error: &SessionError) -> ffi::TroubleData {
    let (kind, what, number) = match error {
        SessionError::Empty => (ffi::TroubleKind::NoProgram, String::new(), 0),
        SessionError::Folder(folder) => {
            let folder = folder.to_string_lossy().into_owned();
            (ffi::TroubleKind::NoFolder, folder, 0)
        }
        SessionError::Device(why) => {
            let number = projects::number_of(why);
            (ffi::TroubleKind::NoTerminal, String::new(), number)
        }
        SessionError::Start { program, why } => {
            let number = projects::number_of(why);
            (ffi::TroubleKind::NotStarted, program.clone(), number)
        }
        SessionError::OtherVersion => (ffi::TroubleKind::OtherVersion, String::new(), 0),
    };
    ffi::TroubleData { kind, what, number }
}

impl Default for ffi::AwayData {
    fn default() -> Self {
        Self {
            known: false,
            minutes: 0,
            kind: ffi::AlertKind::NeedsYou,
            code: 0,
            took: 0,
            line: String::new(),
            begin: 0,
        }
    }
}

impl Desk {
    fn start_in_window(
        &mut self,
        id: u32,
        cols: u16,
        rows: u16,
        why: &mut ffi::TroubleData,
    ) -> Result<Box<Session>, SessionError> {
        self.start(id, cols, rows)
            .inspect_err(|error| *why = trouble_of(error))
    }
}

fn follow(address: &str, text: &str, folder: &str) -> ffi::Link {
    link_data(term::follow(address, text, Path::new(folder)))
}

fn link_data(known: Option<term::Link>) -> ffi::Link {
    let mut link = ffi::Link {
        fresh: true,
        open: true,
        kind: ffi::LinkKind::None,
        address: String::new(),
        line: 0,
        text_differs: false,
    };
    let Some(known) = known else {
        return link;
    };
    link.text_differs = known.text_differs;
    (link.kind, link.address) = match known.target {
        Target::Web(address) => (ffi::LinkKind::Web, address),
        Target::Mail(address) => (ffi::LinkKind::Mail, address),
        Target::File { path, line } => {
            link.line = line.unwrap_or_default();
            (ffi::LinkKind::File, path.to_string_lossy().into_owned())
        }
    };
    link
}

fn assistants() -> Vec<String> {
    let commands = Assistant::all().map(|assistant| assistant.command().to_owned());
    commands.collect()
}

fn assistant_name(command: &str) -> String {
    let assistant = Assistant::of_command(command);
    assistant.map_or_else(String::new, |assistant| assistant.name().to_owned())
}

fn account_name(assistant: &str, folder: &str) -> String {
    let assistant = Assistant::of_command(assistant).unwrap_or(Assistant::Claude);
    assistant.named(Path::new(folder))
}

fn letter_at(place: u32) -> String {
    settings::letter_at(place).map_or_else(String::new, String::from)
}

/// The person's own shell, and what to start it with.
fn usual_shell() -> Vec<OsString> {
    term::shell_program(term::usual_shell(), &folder_for_scripts())
}

fn open_desk(data: &str, settings_file: &str, keeper: &str) -> Box<Desk> {
    let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let (data, settings_file) = (Path::new(data), Path::new(settings_file));
    // Without that folder, nothing could be found again.
    let runtime = folder_while_running();
    let runtime = runtime.filter(|runtime| runtime.is_absolute() && !keeper.is_empty());
    let places = moving::bring(data, settings_file, runtime.as_deref());
    let keeping = runtime.map(|runtime| Keeping::new(keeper.into(), &runtime, &places.data));
    Box::new(Desk::open(&places, &home, keeping))
}

/// What the window asks for by number.
impl Desk {
    fn window(&self) -> ffi::WindowData {
        let window = self.window_was();
        let (width, height) = window.size.unwrap_or_default();
        ffi::WindowData {
            width,
            height,
            maximised: window.maximised,
        }
    }

    fn set_window(&mut self, window: ffi::WindowData) {
        self.change(|layout| {
            layout.window.size = Some((window.width, window.height));
            layout.window.maximised = window.maximised;
        });
    }

    fn set_sidebar_hidden(&mut self, hidden: bool) {
        self.change(|layout| layout.window.sidebar_hidden = hidden);
    }

    fn set_earlier_folded(&mut self, folded: bool) {
        self.change(|layout| layout.window.earlier_folded = folded);
    }

    fn set_sidebar_width(&mut self, width: u32) {
        self.change(|layout| layout.window.sidebar_width = (width > 0).then_some(width));
    }

    fn show(&mut self, id: u32) {
        self.change(|layout| layout.show(SessionId(id)));
    }

    fn show_beside(&mut self, id: u32, other: u32) {
        self.change(|layout| layout.show_beside(SessionId(id), SessionId(other)));
    }

    fn show_alone(&mut self, id: u32) {
        self.change(|layout| layout.show_alone(SessionId(id)));
    }

    fn step(&mut self, places: i32) {
        self.change(|layout| layout.step(places));
    }

    fn toggle_whole(&mut self) {
        self.change(Layout::toggle_whole);
    }

    fn set_lines(&mut self, across: f64, down: f64) {
        self.change(|layout| layout.set_lines(Lines { across, down }));
    }

    fn rename(&mut self, id: u32, name: &str) {
        self.change(|layout| layout.rename(SessionId(id), name));
    }

    fn move_session(&mut self, id: u32, before: u32) {
        let before = (before != 0).then_some(SessionId(before));
        self.change(|layout| layout.move_session(SessionId(id), before));
    }

    fn add_project(&mut self, folder: &str) -> u32 {
        self.change(|layout| layout.add_project(Path::new(folder)))
            .0
    }

    fn remove_project(&mut self, project: u32) {
        self.change(|layout| layout.remove_project(ProjectId(project)));
    }

    fn move_project(&mut self, project: u32, before: u32) {
        let before = (before != 0).then_some(ProjectId(before));
        self.change(|layout| layout.move_project(ProjectId(project), before));
    }
}

/// A folder of ours that only this person can read.
fn folder_for_scripts() -> PathBuf {
    let cache = || std::env::home_dir().unwrap_or_default().join(".cache");
    folder_while_running()
        .unwrap_or_else(cache)
        .join("seaglass")
}

/// Where the person's programs keep what means something only while they run. Linux
/// empties it when they log out. Windows has no such place, so there it is one of
/// their folders that don't follow them to other computers.
fn folder_while_running() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "XDG_RUNTIME_DIR"
    };
    std::env::var_os(name).map(PathBuf::from)
}

fn has_hidden_controls(text: &str) -> bool {
    term::has_hidden_controls(text)
}

fn safe_copy(text: &str) -> String {
    term::safe_copy(text)
}

fn key_press(position: u32, press: ffi::KeyPress) -> KeyPress {
    KeyPress {
        position,
        shift: press.shift,
        ctrl: press.ctrl,
        alt: press.alt,
        meta: press.meta,
        repeat: press.repeat,
        release: press.release,
        text: press.text,
    }
}

fn mouse_event(event: &ffi::MouseEvent) -> term::MouseEvent {
    term::MouseEvent {
        kind: match event.kind {
            ffi::MouseKind::Release => term::MouseKind::Release,
            ffi::MouseKind::Move => term::MouseKind::Move,
            _ => term::MouseKind::Press,
        },
        button: match event.button {
            ffi::MouseButton::Left => Some(term::MouseButton::Left),
            ffi::MouseButton::Middle => Some(term::MouseButton::Middle),
            ffi::MouseButton::Right => Some(term::MouseButton::Right),
            _ => None,
        },
        at: At {
            row: event.row,
            cell: event.cell,
        },
        after: event.after,
        beyond: event.beyond,
        clicks: event.clicks,
        shift: event.shift,
        ctrl: event.ctrl,
        alt: event.alt,
    }
}

impl Session {
    fn new(session: Arc<term::Session>) -> Self {
        Self {
            session,
            view: view::View::default(),
        }
    }

    fn hush(&self) {
        self.session.hush();
    }

    fn keep_on_top(&self, keep: bool) {
        self.session.send(Command::KeepOnTop(keep));
    }

    fn set_arrows_follow_text(&mut self, follow: bool) {
        self.view.arrows_as_pressed = !follow;
    }

    fn send_text(&self, text: &str) {
        self.session.send(Command::Input(text.into()));
    }

    fn prompt(&self) -> i64 {
        let shell = self.session.shell();
        if shell.at_prompt && !shell.typed {
            i64::try_from(shell.prompts).unwrap_or(i64::MAX)
        } else {
            -1
        }
    }

    fn send_key(&self, press: ffi::KeyPress) {
        let position = self.view.aim(&press);
        self.session.send(Command::Key(key_press(position, press)));
    }

    fn use_colours(&self, colours: &ffi::Colours) {
        let parts = |colour: u32| {
            let [_, red, green, blue] = colour.to_be_bytes();
            [red, green, blue]
        };
        self.session.send(Command::Colours(Box::new(term::Colours {
            text: parts(colours.text),
            ground: parts(colours.ground),
            cursor: parts(colours.cursor),
            sixteen: colours.sixteen.map(parts),
            night: colours.night,
        })));
    }

    fn paste(&self, text: &str) {
        let paste = if explain::pasted::runs_unseen(text) {
            Command::PasteUnseen
        } else {
            Command::Paste
        };
        self.session.send(paste(text.to_owned()));
    }

    fn paste_anyway(&self, text: &str) {
        self.session.send(Command::PasteAnyway(text.to_owned()));
    }

    fn take_question(&self) -> ffi::Question {
        self.session
            .take_question()
            .map_or_else(ffi::Question::default, |question| ffi::Question {
                fresh: true,
                hidden_controls: question.reason == Reason::HiddenControls,
                runs_unseen: question.reason == Reason::RunsUnseen,
                shown: question.shown,
                text: question.text,
            })
    }

    fn find_link(&self, row: u16, cell: u16, open: bool) {
        let at = At { row, cell };
        self.session.send(Command::FindLink { at, open });
    }

    fn take_link(&self) -> ffi::Link {
        let found = self.session.take_link();
        ffi::Link {
            fresh: found.is_some(),
            open: found.as_ref().is_some_and(|found| found.open),
            ..link_data(found.and_then(|found| found.link))
        }
    }

    fn find(&self, text: &str, pattern: bool, step: i32) {
        self.session.send(Command::Find {
            text: text.to_owned(),
            pattern,
            step,
        });
    }

    fn end_find(&self) {
        self.session.send(Command::EndFind);
    }

    fn matches(&self) -> ffi::Matches {
        let matches = self.session.matches();
        let term::Matches {
            count,
            current,
            wrong,
        } = matches.unwrap_or_default();
        ffi::Matches {
            known: matches.is_some(),
            count,
            current,
            wrong,
        }
    }

    fn send_mouse(&self, event: ffi::MouseEvent) {
        self.session.send(Command::Mouse(mouse_event(&event)));
    }

    fn send_wheel(&self, lines: i32, event: ffi::MouseEvent) {
        self.session
            .send(Command::Wheel(lines, mouse_event(&event)));
    }

    fn copy(&self, press: ffi::KeyPress) {
        self.session
            .send(Command::Copy(key_press(press.position, press)));
    }

    fn copy_or_key(&self, press: ffi::KeyPress) {
        self.session
            .send(Command::CopyOrKey(key_press(press.position, press)));
    }

    fn copy_output(&self) {
        self.session.send(Command::CopyOutput);
    }

    fn find_hints(&self) {
        self.session.send(Command::FindHints);
    }

    fn take_hints(&self) -> ffi::HintsData {
        let hints = self.session.take_hints();
        ffi::HintsData {
            fresh: hints.is_some(),
            hints: (hints.unwrap_or_default().into_iter())
                .map(|hint| ffi::HintData {
                    row: hint.at.row,
                    cell: hint.at.cell,
                    link: link_data(Some(hint.link)),
                })
                .collect(),
        }
    }

    fn ask_outline(&self) {
        self.session.send(Command::TakeOutline);
    }

    fn take_outline(&self) -> ffi::OutlineData {
        let outline = self.session.take_outline();
        let fresh = outline.is_some();
        let sections = outline.unwrap_or_default().into_iter();
        let data = |section: term::Section| ffi::SectionData {
            row: section.row,
            line: plain(&section.line, 500),
            failed: section.failed,
            lines: (section.lines.into_iter())
                .map(|(row, text)| ffi::PrintedLine {
                    row,
                    text: desk::on_one_line(&text, 2000),
                })
                .collect(),
        };
        ffi::OutlineData {
            fresh,
            sections: sections.map(data).collect(),
        }
    }

    fn take_everything(&self) {
        self.session.send(Command::TakeEverything);
    }

    fn go_to_command(&self, places: i32) {
        self.session.send(Command::GoToCommand(places));
    }

    fn scroll_to(&self, row: u32) {
        self.session.send(Command::ScrollTo(row));
    }

    fn take_asked(&self) -> ffi::Asked {
        let (kind, selected, link) = match self.session.take_asked() {
            None => (ffi::AskedKind::None, false, None),
            Some(Asked::Paste) => (ffi::AskedKind::Paste, false, None),
            Some(Asked::Menu { link, selected }) => (ffi::AskedKind::Menu, selected, link),
        };
        ffi::Asked {
            kind,
            selected,
            link: link_data(link),
        }
    }

    fn take_chosen(&self) -> String {
        let chosen = self.session.take_chosen().unwrap_or_default();
        // Letters that vim shaped for the screen are not what was written.
        undo_fixed_shapes(&chosen).into_owned()
    }

    fn take_copied(&self) -> ffi::Copied {
        let Some(copied) = self.session.take_copied() else {
            return ffi::Copied::default();
        };
        // Letters that vim shaped for the screen are not what was written.
        let text = if copied.origin == Origin::Program {
            copied.text
        } else {
            undo_fixed_shapes(&copied.text).into_owned()
        };
        ffi::Copied {
            fresh: true,
            output: copied.origin == Origin::LastOutput,
            everything: copied.origin == Origin::Everything,
            text,
        }
    }

    fn send_focus(&self, focused: bool) {
        self.session.send(Command::Focus(focused));
    }

    fn flip(&mut self, row: u16) -> ffi::Frame {
        self.view.flip(row);
        self.view.again()
    }

    fn redraw(&mut self) -> ffi::Frame {
        self.view.forget();
        self.view.again()
    }

    fn resize(&self, cols: u16, rows: u16, cell_width: u32, cell_height: u32) {
        self.session.send(Command::Resize {
            cols,
            rows,
            cell_px: (cell_width, cell_height),
        });
    }

    fn wake_fd(&self) -> i32 {
        self.session.wake().number()
    }

    fn take_frame(&mut self) -> ffi::Frame {
        let Some(screen) = self.session.take_screen() else {
            return ffi::Frame::default();
        };
        let front = self.session.foreground();
        let assistant = front.and_then(|program| program.assistant);
        let is_claude = |assistant| assistant == Some(Assistant::Claude);
        let claude = is_claude(assistant);
        // There it turns Arabic around itself, because no other terminal does.
        if cfg!(windows) && claude != is_claude(self.view.assistant) {
            self.session.send(Command::TurnsText(claude));
        }
        self.view.assistant = assistant;
        self.view.frame(&screen)
    }

    fn end(&self) -> ffi::End {
        let ending = self.session.ending();
        let ended = ending.is_some();
        let (code, broken, reason) = match ending {
            None => (0, false, String::new()),
            Some(Ending::Exited(code)) => (code, false, String::new()),
            Some(Ending::Failed(reason)) => (-1, true, reason),
        };
        ffi::End {
            ended,
            code,
            broken,
            reason,
        }
    }
}
