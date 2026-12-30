//! The window's way to the keeper of a session.

use std::io::{BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::door::{self, Stream};
use crate::environment::child_environment;
use crate::pty::{Handed, Listener, run};
use crate::session::{SessionError, SessionOptions};
use crate::wire::{Frame, Hello, Wrong};

/// How long a keeper may take to answer.
const PATIENCE: Duration = Duration::from_secs(3);

/// How a session is kept that goes on without its window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lasting {
    /// The program that keeps it, `seaglass-keeper`.
    pub program: PathBuf,
    /// Where windows find it. The folder is made for this person alone. On
    /// Windows this is a file that leads to it.
    pub socket: PathBuf,
}

/// A session that goes on, found by a new window.
#[derive(Debug)]
pub struct Found {
    /// When it began.
    pub began: SystemTime,
    /// The file for its output, if one was given.
    pub kept: Option<PathBuf>,
    pub(crate) link: Link,
}

/// A keeper that has said who it is, and tells everything next.
#[derive(Debug)]
pub(crate) struct Link {
    pub(crate) stream: Stream,
    pub(crate) from: BufReader<Stream>,
    pub(crate) pty: Handed,
    pub(crate) hello: Hello,
}

/// Looks for the session at a socket. `None` when there is none.
///
/// # Errors
///
/// When there is one that can't be understood, or that doesn't answer.
pub fn find_lasting(socket: &Path) -> Result<Option<Found>, SessionError> {
    let Some(stream) = door::knock(socket).map_err(SessionError::Device)? else {
        return Ok(None);
    };
    let link = greet(stream)?;
    Ok(link.map(|link| Found {
        began: link.hello.began,
        kept: link.hello.kept.clone(),
        link,
    }))
}

/// Ends the session at a socket, in whatever version it runs, and waits until
/// it has. Where there is none, nothing happens.
pub fn end_lasting(socket: &Path) {
    let Ok(Some(mut stream)) = door::knock(socket) else {
        return;
    };
    let _gone = Frame::End.write(&mut stream).is_err();
    let _wait = stream.set_read_timeout(Some(PATIENCE)).is_err();
    // It says nothing, and is gone when this ends, however that is.
    let end = std::io::copy(&mut stream, &mut std::io::sink());
    let stays =
        end.is_err_and(|error| matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut));
    if stays {
        door::force(socket, &stream);
    }
}

/// Starts a program with a keeper of its own.
pub(crate) fn start(options: &SessionOptions, lasting: &Lasting) -> Result<Link, SessionError> {
    if options.program.is_empty() {
        return Err(SessionError::Empty);
    }
    if !options.folder.is_dir() {
        return Err(SessionError::Folder(options.folder.clone()));
    }
    // On Linux: in a unit of its own, nothing that ends the window's reaches it.
    // Where there is no systemd, it is only a process of its own.
    let ways: &[bool] = if cfg!(unix) { &[true, false] } else { &[false] };
    for unit in ways.iter().copied() {
        let (mut child, mut ours) = match spawn(command(options, lasting, unit)) {
            Ok(started) => started,
            Err(_) if unit => continue,
            Err(error) => return Err(SessionError::Device(error)),
        };
        run("term-keeper", move || {
            // How it ended says nothing.
            let _ended = child.wait().is_err();
        })
        .map_err(SessionError::Device)?;
        let mut told = Ok(());
        if !options.before.is_empty() {
            told = Frame::Above(options.before.clone()).write(&mut ours);
        }
        let kept = options.keep.as_ref().map(|keep| keep.file.clone());
        told = told.and_then(|()| Frame::Kept(kept).write(&mut ours));
        if told.is_ok()
            && let Some(link) = greet(ours).map_err(|error| named(error, options))?
        {
            return Ok(link);
        }
    }
    Err(SessionError::Device(ErrorKind::BrokenPipe.into()))
}

#[cfg(unix)]
fn spawn(mut command: Command) -> std::io::Result<(Child, Stream)> {
    let (ours, theirs) = Stream::pair()?;
    // The keeper's end is nobody else's when this is over.
    let child = command.stdin(std::os::fd::OwnedFd::from(theirs)).spawn()?;
    Ok((child, ours))
}

#[cfg(windows)]
fn spawn(mut command: Command) -> std::io::Result<(Child, Stream)> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    const OWN_GROUP: u32 = 0x0000_0200;
    // Out of what ends everything the window has started.
    const OUT_OF_JOB: u32 = 0x0100_0000;
    let alone = door::start(command.creation_flags(NO_WINDOW | OWN_GROUP | OUT_OF_JOB));
    // Not everybody may leave.
    alone.or_else(|_| door::start(command.creation_flags(NO_WINDOW | OWN_GROUP)))
}

fn command(options: &SessionOptions, lasting: &Lasting, unit: bool) -> Command {
    let mut command = if unit {
        let mut command = Command::new("systemd-run");
        command
            .args(["--user", "--scope", "--quiet", "--collect"])
            .arg("--expand-environment=no")
            // A shell ends at this signal, but not at the usual one.
            .arg("--property=SendSIGHUP=yes")
            .arg("--description=A session of Seaglass")
            .arg("--")
            .arg(&lasting.program);
        command
    } else {
        Command::new(&lasting.program)
    };
    command
        .arg(&lasting.socket)
        .args([options.cols.to_string(), options.rows.to_string()])
        .arg(options.lines.to_string())
        .args(&options.program)
        .current_dir(&options.folder)
        .env_clear()
        .envs(child_environment(std::env::vars_os()))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    command.env("PWD", &options.folder);
    for (name, value) in &options.variables {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    command
}

/// Says what could not start, which the keeper leaves out.
fn named(error: SessionError, options: &SessionOptions) -> SessionError {
    match error {
        SessionError::Start { why, .. } => SessionError::Start {
            program: options.program[0].to_string_lossy().into_owned(),
            why,
        },
        other => other,
    }
}

/// Asks a keeper to tell everything. `None` when it is gone.
fn greet(mut stream: Stream) -> Result<Option<Link>, SessionError> {
    let device = SessionError::Device;
    if Frame::Attach.write(&mut stream).is_err() {
        return Ok(None);
    }
    stream.set_read_timeout(Some(PATIENCE)).map_err(device)?;
    let Some(pty) = first(&stream).map_err(device)? else {
        return Ok(None);
    };
    let mut from = BufReader::with_capacity(64 * 1024, stream.try_clone().map_err(device)?);
    let hello = match Frame::read(&mut from) {
        Ok(Some(Frame::Hello(hello))) => hello,
        Ok(Some(Frame::Failed(wrong, number))) => {
            let why = std::io::Error::from_raw_os_error(number);
            return Err(match wrong {
                Wrong::Program => SessionError::Start {
                    program: String::new(),
                    why,
                },
                Wrong::Device => SessionError::Device(why),
            });
        }
        Ok(None) => return Ok(None),
        Err(error) if error.kind() == ErrorKind::Unsupported => {
            return Err(SessionError::OtherVersion);
        }
        Err(error) => return Err(device(error)),
        Ok(Some(_)) => return Err(device(ErrorKind::InvalidData.into())),
    };
    let Pty::Here(pty) = pty else {
        return Err(device(ErrorKind::InvalidData.into()));
    };
    // Windows keeps the time of a copy apart from that of the first one, and a
    // session may be silent for days.
    for stream in [&stream, from.get_ref()] {
        stream.set_read_timeout(None).map_err(device)?;
    }
    Ok(Some(Link {
        stream,
        from,
        pty,
        hello,
    }))
}

enum Pty {
    Here(Handed),
    /// Nothing was started.
    Missing,
}

/// Takes the first byte, and the terminal device with it. `None` at the end.
#[cfg(unix)]
fn first(stream: &Stream) -> std::io::Result<Option<Pty>> {
    use std::io::IoSliceMut;
    use std::mem::MaybeUninit;

    use rustix::cmsg_space;
    use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, recvmsg};

    let mut space = [MaybeUninit::uninit(); cmsg_space!(ScmRights(1))];
    let mut with = RecvAncillaryBuffer::new(&mut space);
    let mut byte = [0];
    let got = loop {
        let mut parts = [IoSliceMut::new(&mut byte)];
        match recvmsg(stream, &mut parts, &mut with, RecvFlags::CMSG_CLOEXEC) {
            Err(rustix::io::Errno::INTR) => {}
            Err(rustix::io::Errno::CONNRESET) => return Ok(None),
            other => break other?.bytes,
        }
    };
    if got == 0 {
        return Ok(None);
    }
    let pty = with.drain().find_map(|message| match message {
        RecvAncillaryMessage::ScmRights(mut devices) => devices.next(),
        _ => None,
    });
    Ok(Some(pty.map_or(Pty::Missing, |pty| Pty::Here(pty.into()))))
}

/// Takes the first byte. A keeper there keeps the terminal itself.
#[cfg(windows)]
fn first(mut stream: &Stream) -> std::io::Result<Option<Pty>> {
    let mut first = [0];
    match std::io::Read::read(&mut stream, &mut first) {
        Ok(0) => Ok(None),
        Ok(_) if first == [door::STARTED] => Ok(Some(Pty::Here(Handed))),
        Ok(_) => Ok(Some(Pty::Missing)),
        Err(error) if error.kind() == ErrorKind::ConnectionReset => Ok(None),
        Err(error) => Err(error),
    }
}

/// Passes on what the program does from now on, until there is no more.
pub(crate) fn listen(mut from: BufReader<Stream>, listener: &impl Listener) {
    loop {
        match Frame::read(&mut from) {
            Ok(Some(Frame::Output(bytes))) => {
                if !listener.printed(&bytes) {
                    return;
                }
            }
            Ok(Some(Frame::Silent)) => listener.silent(),
            Ok(Some(Frame::Ended(code))) => listener.ended(code),
            Ok(Some(_)) => {}
            Ok(None) | Err(_) => break,
        }
    }
    listener.lost();
}
