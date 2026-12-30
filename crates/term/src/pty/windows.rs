//! The terminal devices of Windows.

use std::fmt::Display;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::{Listener, run, secret};
use crate::door::Stream;
use crate::environment::child_environment;
use crate::session::{SessionError, SessionOptions};
use crate::wire::Frame;

/// What tells who has the keyboard: the program that leads the terminal.
pub(crate) type Front = u32;
/// A keeper has to keep the terminal itself, so what is typed goes through it.
#[derive(Debug)]
pub(crate) struct Handed;

/// The terminal, until its program has ended.
type Terminal = Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>;

/// A running program and its terminal.
pub(crate) struct Device {
    terminal: Terminal,
    leader: u32,
    typing: Sender<Vec<u8>>,
    /// The way to the program's keeper, if it has one of its own. Frames of two
    /// threads must not mix.
    keeper: Option<Arc<Mutex<Stream>>>,
    /// Our script for the shell puts it into its marks. See [`crate::Scanner`].
    pub(crate) secret: String,
}

fn size(cols: u16, rows: u16, cell_px: (u32, u32)) -> PtySize {
    let pixels = |cells: u16, size: u32| {
        u16::try_from(u32::from(cells).saturating_mul(size)).unwrap_or(u16::MAX)
    };
    PtySize {
        rows,
        cols,
        pixel_width: pixels(cols, cell_px.0),
        pixel_height: pixels(rows, cell_px.1),
    }
}

/// The system's reason, which stands in the words of an error.
fn why(error: &impl Display) -> std::io::Error {
    let words = format!("{error:#}");
    let number = words.rsplit_once("(os error ").and_then(|(_, rest)| {
        let (number, _) = rest.split_once(')')?;
        number.parse().ok()
    });
    match number {
        Some(number) => std::io::Error::from_raw_os_error(number),
        // It looks for the program itself, and says only in words that there is none.
        None if words.contains("PATH") => std::io::Error::from_raw_os_error(2),
        None => std::io::Error::other(words),
    }
}

impl Device {
    pub(crate) fn start(
        options: &SessionOptions,
        listener: Arc<impl Listener>,
    ) -> Result<Self, SessionError> {
        let (program, arguments) = options.program.split_first().ok_or(SessionError::Empty)?;
        if !options.folder.is_dir() {
            return Err(SessionError::Folder(options.folder.clone()));
        }
        let failed = |why: std::io::Error| SessionError::Start {
            program: program.to_string_lossy().into_owned(),
            why,
        };
        let secret = secret().map_err(SessionError::Device)?;
        let mut command = CommandBuilder::new(program);
        command.args(arguments);
        command.cwd(&options.folder);
        command.env_clear();
        for (name, value) in child_environment(std::env::vars_os()) {
            command.env(name, value);
        }
        command.env("SEAGLASS_MARK", &secret);
        for (name, value) in &options.variables {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            }
        }

        let device = |error| SessionError::Device(why(&error));
        let pair = native_pty_system()
            .openpty(size(options.cols, options.rows, (0, 0)))
            .map_err(device)?;
        let output = pair.master.try_clone_reader().map_err(device)?;
        let input = pair.master.take_writer().map_err(device)?;
        let mut child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| failed(why(&error)))?;
        drop(pair.slave);
        let leader = child.process_id().unwrap_or_default();
        let terminal: Terminal = Arc::new(Mutex::new(Some(pair.master)));

        let (typing, typed) = channel();
        run("term-read", {
            let listener = Arc::clone(&listener);
            move || read(output, &*listener)
        })
        .map_err(failed)?;
        run("term-write", move || write(input, &typed)).map_err(failed)?;
        run("term-wait", {
            let terminal = Arc::clone(&terminal);
            move || {
                let status = child.wait();
                listener.ended(status.map_or(-1, |status| code(status.exit_code())));
                // It stays open until it is told so, and tells the rest before.
                close(&terminal);
            }
        })
        .map_err(failed)?;
        Ok(Self {
            terminal,
            leader,
            typing,
            keeper: None,
            secret,
        })
    }

    /// The terminal of a program that its keeper has started. What it prints
    /// comes from the keeper.
    pub(crate) fn of(
        keeper: Stream,
        Handed: Handed,
        leader: u32,
        secret: String,
    ) -> std::io::Result<Self> {
        let keeper = Arc::new(Mutex::new(keeper));
        let (typing, typed) = channel();
        run("term-write", {
            let keeper = Arc::clone(&keeper);
            move || {
                for bytes in typed {
                    tell(&keeper, &Frame::Input(bytes));
                }
            }
        })?;
        Ok(Self {
            terminal: Terminal::default(),
            leader,
            typing,
            keeper: Some(keeper),
            secret,
        })
    }

    /// Whether the program goes on without this window.
    pub(crate) fn lasts(&self) -> bool {
        self.keeper.is_some()
    }

    fn tell(&self, frame: &Frame) {
        if let Some(keeper) = &self.keeper {
            tell(keeper, frame);
        }
    }

    /// Lets the program go on alone.
    pub(crate) fn leave(&self) {
        if let Some(keeper) = &self.keeper {
            let keeper = keeper.lock().unwrap_or_else(PoisonError::into_inner);
            let _gone = keeper.shutdown(std::net::Shutdown::Both).is_err();
        }
    }

    /// Where the output is kept from now on.
    pub(crate) fn kept(&self, file: Option<&Path>) {
        self.tell(&Frame::Kept(file.map(Path::to_owned)));
    }

    /// Sends bytes to the program, in order, without waiting for it to read them.
    pub(crate) fn type_in(&self, bytes: Vec<u8>) {
        // The receiver is gone only when the terminal is; there is no one left to type to.
        drop(self.typing.send(bytes));
    }

    pub(crate) fn resize(&self, cols: u16, rows: u16, cell_px: (u32, u32)) {
        if self.lasts() {
            // It changes the size itself, so that it knows where that was.
            self.tell(&Frame::Size(cols, rows, cell_px));
            return;
        }
        let terminal = self.terminal.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(terminal) = &*terminal {
            // Fails only when the program is gone, and then its size doesn't matter.
            let _gone = terminal.resize(size(cols, rows, cell_px)).is_err();
        }
    }

    pub(crate) fn front(&self) -> Front {
        self.leader
    }

    /// The program that was started, which leads all others in this terminal.
    pub(crate) fn leader(&self) -> u32 {
        self.leader
    }

    /// There are no signals here. Our script for the shell looks at what it was
    /// told before each command.
    pub(crate) fn nudge(_leader: u32) {}

    /// Tells everything in the terminal that it is gone.
    pub(crate) fn hang_up(&self) {
        if self.lasts() {
            self.tell(&Frame::End);
            self.leave();
            return;
        }
        let terminal = Arc::clone(&self.terminal);
        // Some versions of Windows wait here until every program has gone.
        let _none = run("term-close", move || close(&terminal)).is_err();
    }
}

fn close(terminal: &Terminal) {
    let terminal = terminal
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    drop(terminal);
}

/// Tells the keeper something. It may be gone already.
fn tell(keeper: &Mutex<Stream>, frame: &Frame) {
    let mut keeper = keeper.lock().unwrap_or_else(PoisonError::into_inner);
    let _gone = frame.write(&mut *keeper).is_err();
}

/// The first process of those the shell has started that reads the keyboard now:
/// the newest. Windows itself doesn't know of such a thing.
pub(crate) fn process_in_front(front: &Front) -> Option<u32> {
    Some(processes::below(*front).pop().unwrap_or(*front))
}

/// Windows doesn't tell this to others.
pub(crate) fn hides_typing(_front: &Front) -> bool {
    false
}

fn read(mut output: impl Read, listener: &impl Listener) {
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match output.read(&mut buffer) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            // An error here means that the terminal is closed.
            Ok(0) | Err(_) => break,
            Ok(length) => {
                if !listener.printed(&buffer[..length]) {
                    return;
                }
            }
        }
    }
    listener.silent();
}

fn write(mut input: impl Write, typed: &Receiver<Vec<u8>>) {
    for bytes in typed {
        if input.write_all(&bytes).is_err() || input.flush().is_err() {
            return;
        }
    }
}

/// The number a shell on Linux would show, for the one that says Ctrl+C.
fn code(code: u32) -> i32 {
    const STOPPED: u32 = 0xC000_013A;
    if code == STOPPED {
        130
    } else {
        code.cast_signed()
    }
}
