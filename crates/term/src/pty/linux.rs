//! The terminal devices of Linux.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use pty_process::blocking::{Command, open};
use rustix::process::{Pid, Signal, kill_process, kill_process_group};
use rustix::termios::{
    InputModes, LocalModes, OptionalActions, Winsize, tcgetattr, tcgetpgrp, tcsetattr, tcsetwinsize,
};

use super::{Listener, run, secret};
use crate::environment::child_environment;
use crate::session::{SessionError, SessionOptions};
use crate::wire::Frame;

/// What tells who has the keyboard.
pub(crate) type Front = Arc<File>;
/// What the keeper of a program hands to a window.
pub(crate) type Handed = File;

/// A running program and its terminal.
pub(crate) struct Device {
    pty: Arc<File>,
    leader: Option<Pid>,
    typing: Sender<Vec<u8>>,
    /// The way to the program's keeper, if it has one of its own.
    keeper: Option<UnixStream>,
    /// Our script for the shell puts it into its marks. See [`crate::Scanner`].
    pub(crate) secret: String,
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

        let (pty, pts) = open().map_err(|error| SessionError::Device(plain(error)))?;
        let device = |why: rustix::io::Errno| SessionError::Device(why.into());
        // Without this, Backspace in a plain program cuts Arabic letters in half.
        let mut modes = tcgetattr(&pts).map_err(device)?;
        modes.input_modes |= InputModes::IUTF8;
        tcsetattr(&pts, OptionalActions::Now, &modes).map_err(device)?;
        pty.resize(pty_process::Size::new(options.rows, options.cols))
            .map_err(|error| SessionError::Device(plain(error)))?;

        let secret = secret().map_err(SessionError::Device)?;
        let mut command = Command::new(program)
            .args(arguments)
            .current_dir(&options.folder)
            .env_clear()
            .envs(child_environment(std::env::vars_os()))
            .env("PWD", &options.folder)
            .env("SEAGLASS_MARK", &secret);
        for (name, value) in &options.variables {
            command = match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        let mut child = command.spawn(pts).map_err(|error| failed(plain(error)))?;

        let pty = pty.as_fd().try_clone_to_owned().map_err(failed)?;
        let pty = Arc::new(File::from(pty));
        let (typing, typed) = channel();
        let leader = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
        run("term-read", {
            let (pty, listener) = (Arc::clone(&pty), Arc::clone(&listener));
            move || read(&pty, &*listener)
        })
        .map_err(failed)?;
        run("term-write", {
            let pty = Arc::clone(&pty);
            move || write(&pty, &typed)
        })
        .map_err(failed)?;
        run("term-wait", move || {
            listener.ended(child.wait().map_or(-1, code));
        })
        .map_err(failed)?;
        Ok(Self {
            pty,
            leader,
            typing,
            keeper: None,
            secret,
        })
    }

    /// The terminal of a program that its keeper has started. What it prints
    /// comes from the keeper.
    pub(crate) fn of(
        keeper: UnixStream,
        pty: File,
        leader: u32,
        secret: String,
    ) -> std::io::Result<Self> {
        let pty = Arc::new(pty);
        let (typing, typed) = channel();
        run("term-write", {
            let pty = Arc::clone(&pty);
            move || write(&pty, &typed)
        })?;
        Ok(Self {
            pty,
            leader: i32::try_from(leader).ok().and_then(Pid::from_raw),
            typing,
            keeper: Some(keeper),
            secret,
        })
    }

    /// Whether the program goes on without this window.
    pub(crate) fn lasts(&self) -> bool {
        self.keeper.is_some()
    }

    /// Tells the keeper something. It may be gone already.
    fn tell(&self, frame: &Frame) {
        if let Some(mut keeper) = self.keeper.as_ref() {
            let _gone = frame.write(&mut keeper).is_err();
        }
    }

    /// Lets the program go on alone.
    pub(crate) fn leave(&self) {
        if let Some(keeper) = &self.keeper {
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
        let pixels = |cells: u16, size: u32| {
            u16::try_from(u32::from(cells).saturating_mul(size)).unwrap_or(u16::MAX)
        };
        if self.lasts() {
            // It changes the size itself, so that it knows where that was.
            self.tell(&Frame::Size(cols, rows, cell_px));
            return;
        }
        let size = Winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: pixels(cols, cell_px.0),
            ws_ypixel: pixels(rows, cell_px.1),
        };
        // Fails only when the program is gone, and then its size doesn't matter.
        let _gone = tcsetwinsize(&*self.pty, size).is_err();
    }

    pub(crate) fn front(&self) -> Front {
        Arc::clone(&self.pty)
    }

    /// The program that was started, which leads all others in this terminal.
    pub(crate) fn leader(&self) -> u32 {
        u32::try_from(Pid::as_raw(self.leader)).unwrap_or_default()
    }

    /// Lets our script for the shell look again at what it was told. Where
    /// nothing listens to this signal, it does nothing.
    pub(crate) fn nudge(leader: u32) {
        let leader = i32::try_from(leader).ok().and_then(Pid::from_raw);
        // Fails only when the shell has already ended.
        let _ended = leader.is_some_and(|leader| kill_process(leader, Signal::URG).is_err());
    }

    fn foreground(&self) -> Option<Pid> {
        tcgetpgrp(&*self.pty).ok()
    }

    /// Tells the shell and what runs in front of it that their terminal is gone.
    pub(crate) fn hang_up(&self) {
        if self.lasts() {
            self.tell(&Frame::End);
            self.leave();
            return;
        }
        for group in [self.foreground(), self.leader].into_iter().flatten() {
            // Fails only when the group has already ended.
            let _ended = kill_process_group(group, Signal::HUP).is_err();
        }
    }
}

/// The first process of the group that has the keyboard.
pub(crate) fn process_in_front(front: &Front) -> Option<u32> {
    u32::try_from(tcgetpgrp(&**front).ok()?.as_raw_nonzero().get()).ok()
}

/// The program reads a line that it doesn't show, as for a password.
pub(crate) fn hides_typing(front: &Front) -> bool {
    tcgetattr(&**front).is_ok_and(|modes| {
        let modes = modes.local_modes;
        modes.contains(LocalModes::ICANON) && !modes.contains(LocalModes::ECHO)
    })
}

fn read(mut pty: &File, listener: &impl Listener) {
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match pty.read(&mut buffer) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            // An error here means that no program holds the terminal any more.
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

fn write(mut pty: &File, typed: &Receiver<Vec<u8>>) {
    for bytes in typed {
        if pty.write_all(&bytes).is_err() {
            return;
        }
    }
}

fn plain(error: pty_process::Error) -> std::io::Error {
    match error {
        pty_process::Error::Io(error) => error,
        pty_process::Error::Rustix(error) => error.into(),
    }
}

fn code(status: ExitStatus) -> i32 {
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(-1)
}
