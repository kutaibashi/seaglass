//! The keeper of one session: a process of its own that has the terminal and
//! knows what was printed, so that windows can come and go.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::SystemTime;

use crate::door::{Door, Stream};
use crate::history::History;
use crate::pty::{Device, Front, Listener, run};
use crate::session::{SessionError, SessionOptions};
use crate::wire::{FIRST, Frame, Hello, OUTPUT, Wrong, write};

/// Keeps one session until it is ended. The first words are its socket, the
/// columns and rows, how many lines to keep, and then the program to run. On Linux the
/// window that wants it is at the standard input, on Windows the way to it.
pub fn keep_session(words: impl Iterator<Item = OsString>) -> ExitCode {
    match keep(words) {
        Some(()) => ExitCode::SUCCESS,
        None => ExitCode::FAILURE,
    }
}

fn keep(mut words: impl Iterator<Item = OsString>) -> Option<()> {
    let socket = PathBuf::from(words.next()?);
    let mut number = || words.next()?.to_str()?.parse().ok();
    let (cols, rows) = (number()?, number()?);
    let lines = words.next()?.to_str()?.parse().ok()?;
    let program = words.collect();
    let mut window = window_at_start()?;
    let folder = std::env::current_dir().ok()?;

    let mut above = Vec::new();
    let mut kept = None;
    loop {
        match Frame::read(&mut window).ok()?? {
            Frame::Kept(file) => kept = file,
            Frame::Attach => break,
            frame => above.push(frame),
        }
    }
    let shelf = Arc::new(Shelf::default());
    let device = Device::start(
        &SessionOptions {
            program,
            folder,
            cols,
            rows,
            before: String::new(),
            keep: None,
            variables: Vec::new(),
            lines,
        },
        Arc::clone(&shelf),
    );
    let ready = device.and_then(|device| {
        let doors = Door::open(&socket).map_err(SessionError::Device)?;
        Ok((device, doors))
    });
    let (device, doors) = match ready {
        Ok(ready) => ready,
        Err(error) => {
            let (wrong, why) = match &error {
                SessionError::Start { why, .. } => (Wrong::Program, Some(why)),
                SessionError::Device(why) => (Wrong::Device, Some(why)),
                _ => (Wrong::Device, None),
            };
            let number = why.and_then(std::io::Error::raw_os_error);
            send_first(&window, None).ok()?;
            let failed = Frame::Failed(wrong, number.unwrap_or_default());
            return failed.write(&mut window).ok();
        }
    };
    // It must not hold a disk that someone wants to take away.
    let root = std::env::var_os("SystemRoot").filter(|_| cfg!(windows));
    let _stays = std::env::set_current_dir(root.unwrap_or_else(|| "/".into())).is_err();

    let mut history = History::new(cols, rows, lines, device.secret.clone());
    for frame in &above {
        history.add(frame);
    }
    let hello = Hello {
        leader: device.leader(),
        began: SystemTime::now(),
        secret: device.secret.clone(),
        kept,
    };
    let desk = Desk {
        history,
        hello,
        window: None,
        windows: 0,
        silent: false,
        ended: None,
    };
    // Only now can what was printed be put away.
    let _twice = shelf.desk.set(Mutex::new(desk)).is_err();
    let keeper = Arc::new(Session {
        shelf,
        device,
        socket,
        newest: Mutex::new(None),
    });
    let number = keeper.welcome(&window)?;
    let first = Arc::clone(&keeper);
    run("window", move || first.serve(window, number)).ok()?;
    loop {
        let Ok(window) = doors.next() else {
            // Too many files are open, perhaps.
            std::thread::sleep(std::time::Duration::from_millis(100));
            continue;
        };
        let keeper = Arc::clone(&keeper);
        // Without a thread, this window has to try again.
        let _failed = run("window", move || keeper.receive(window)).is_err();
    }
}

#[cfg(unix)]
fn window_at_start() -> Option<Stream> {
    use std::os::fd::AsFd;
    // The signals of another terminal are not for this one. It fails only when
    // that is so already.
    let _already = rustix::process::setsid().is_err();
    let window = std::io::stdin().as_fd().try_clone_to_owned().ok()?;
    Some(window.into())
}

#[cfg(windows)]
fn window_at_start() -> Option<Stream> {
    crate::door::window().ok()
}

/// What the program did, and who watches.
struct Desk {
    history: History,
    hello: Hello,
    window: Option<Stream>,
    /// How many windows have come so far.
    windows: u64,
    silent: bool,
    ended: Option<i32>,
}

impl Desk {
    fn tell(&mut self, kind: u8, bytes: &[u8]) {
        let gone =
            (self.window.as_ref()).is_some_and(|mut to| write(&mut to, kind, bytes).is_err());
        if gone {
            self.left();
        }
    }

    fn say(&mut self, frame: &Frame) {
        let gone = (self.window.as_ref()).is_some_and(|mut to| frame.write(&mut to).is_err());
        if gone {
            self.left();
        }
    }

    fn left(&mut self) {
        if self.window.take().is_some() {
            self.history.seen();
        }
    }
}

/// Takes what the device tells. The desk comes a moment after the device.
#[derive(Default)]
struct Shelf {
    desk: OnceLock<Mutex<Desk>>,
}

impl Shelf {
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk
            .wait()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Listener for Shelf {
    fn printed(&self, bytes: &[u8]) -> bool {
        let mut desk = self.desk();
        // First to the window, because a fold takes a moment.
        desk.tell(OUTPUT, bytes);
        desk.history.output(bytes, SystemTime::now());
        true
    }

    fn silent(&self) {
        let mut desk = self.desk();
        desk.silent = true;
        desk.say(&Frame::Silent);
    }

    fn ended(&self, code: i32) {
        let mut desk = self.desk();
        desk.ended = Some(code);
        desk.say(&Frame::Ended(code));
    }
}

struct Session {
    shelf: Arc<Shelf>,
    device: Device,
    socket: PathBuf,
    /// The window that came last. It is let go before the desk is asked for,
    /// which may wait for it.
    newest: Mutex<Option<Stream>>,
}

impl Session {
    /// A window came through the socket.
    fn receive(&self, mut window: Stream) {
        match Frame::read(&mut window) {
            Ok(Some(Frame::Attach)) => {
                if let Some(number) = self.welcome(&window) {
                    self.serve(window, number);
                }
            }
            Ok(Some(Frame::End)) => self.end(),
            _ => {}
        }
    }

    /// Tells a window everything, and from now on what happens. Returns the
    /// window's number.
    fn welcome(&self, window: &Stream) -> Option<u64> {
        let mut newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(before) = newest.replace(window.try_clone().ok()?) {
            let _gone = before.shutdown(std::net::Shutdown::Both).is_err();
        }
        let mut desk = self.shelf.desk();
        drop(newest);
        desk.left();
        send_first(window, Some(&self.device.front())).ok()?;
        let mut to = std::io::BufWriter::with_capacity(64 * 1024, window);
        Frame::Hello(desk.hello.clone()).write(&mut to).ok()?;
        desk.history.tell(&mut to).ok()?;
        if desk.silent {
            Frame::Silent.write(&mut to).ok()?;
        }
        if let Some(code) = desk.ended {
            Frame::Ended(code).write(&mut to).ok()?;
        }
        to.into_inner().ok()?;
        desk.window = Some(window.try_clone().ok()?);
        desk.windows += 1;
        Some(desk.windows)
    }

    /// Does what a window asks until it is gone.
    fn serve(&self, mut window: Stream, number: u64) {
        while let Ok(Some(frame)) = Frame::read(&mut window) {
            match frame {
                Frame::Size(cols, rows, cell_px) => {
                    let mut desk = self.shelf.desk();
                    self.device.resize(cols, rows, cell_px);
                    desk.history.add(&frame);
                }
                Frame::Kept(file) => self.shelf.desk().hello.kept = file,
                Frame::Input(bytes) => self.device.type_in(bytes),
                Frame::End => self.end(),
                _ => {}
            }
        }
        let _gone = window.shutdown(std::net::Shutdown::Both).is_err();
        let mut desk = self.shelf.desk();
        // Another window may have taken its place.
        if desk.windows == number {
            desk.left();
        }
    }

    fn end(&self) {
        let _gone = std::fs::remove_file(&self.socket).is_err();
        self.device.hang_up();
        std::process::exit(0);
    }
}

/// Sends the first byte, and the terminal with it.
#[cfg(unix)]
fn send_first(window: &Stream, pty: Option<&Front>) -> std::io::Result<()> {
    use std::io::IoSlice;
    use std::mem::MaybeUninit;
    use std::os::fd::AsFd;

    use rustix::cmsg_space;
    use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};

    let mut space = [MaybeUninit::uninit(); cmsg_space!(ScmRights(1))];
    let mut with = SendAncillaryBuffer::new(&mut space);
    let devices: Vec<_> = pty.map(|pty| pty.as_fd()).into_iter().collect();
    if !devices.is_empty() {
        with.push(SendAncillaryMessage::ScmRights(&devices));
    }
    let byte = [FIRST];
    sendmsg(
        window,
        &[IoSlice::new(&byte)],
        &mut with,
        SendFlags::NOSIGNAL,
    )?;
    Ok(())
}

/// Sends the first byte. The terminal stays here.
#[cfg(windows)]
fn send_first(mut window: &Stream, pty: Option<&Front>) -> std::io::Result<()> {
    let first = pty.map_or(FIRST, |_| crate::door::STARTED);
    std::io::Write::write_all(&mut window, &[first])
}
