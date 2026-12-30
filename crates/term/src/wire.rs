//! What a window and the keeper of a session say to each other.
//!
//! Each frame is its kind (one byte), its length (four bytes) and that many
//! bytes. The keeper begins with one more byte, to which the terminal device is
//! attached, and then says [`Frame::Hello`] with [`LANGUAGE`] at its beginning.
//! That much stays the same in every version, and so do the two questions
//! [`Frame::Attach`] and [`Frame::End`].

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The number of this language. It changes with every frame that an older
/// keeper would not understand, and with the engine's way to write itself down.
pub(crate) const LANGUAGE: u32 = 1;

/// The byte that carries the device.
pub(crate) const FIRST: u8 = b'T';

/// Nothing true is longer.
const LONGEST: usize = 256 * 1024 * 1024;

/// What a keeper says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hello {
    /// The program that leads the terminal.
    pub(crate) leader: u32,
    pub(crate) began: SystemTime,
    /// See [`crate::signals::Scanner`].
    pub(crate) secret: String,
    /// The file for its output, if the window keeps it.
    pub(crate) kept: Option<PathBuf>,
}

/// Why nothing could be started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wrong {
    Program,
    Device,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    // The keeper begins.
    Hello(Hello),
    /// Nothing runs, and the system's number says why.
    Failed(Wrong, i32),

    // A window asks.
    /// To see everything from now on.
    Attach,
    /// To end the program.
    End,
    /// To type this. Only on Windows: elsewhere the window has the terminal.
    Input(Vec<u8>),
    /// To remember where the output is kept.
    Kept(Option<PathBuf>),

    // What happened so far, and what happens. Windows send sizes, too.
    /// Output of earlier times, which stands above.
    Above(String),
    Size(u16, u16, (u32, u32)),
    /// Everything before this, as the engine writes itself down.
    Snapshot(Vec<u8>),
    /// Signals that the engine doesn't keep. They change nothing on the screen.
    Marks(Vec<u8>),
    /// What follows happened then.
    Time(SystemTime),
    Output(Vec<u8>),
    /// A window has seen everything before this.
    Seen,
    /// What follows happens now.
    Live,
    /// No program holds the terminal any more.
    Silent,
    Ended(i32),
}

impl Frame {
    pub(crate) fn write(&self, to: &mut impl Write) -> Result<()> {
        let mut bytes = Vec::new();
        let kind = match self {
            Self::Hello(hello) => {
                bytes.extend(LANGUAGE.to_le_bytes());
                bytes.extend(hello.leader.to_le_bytes());
                bytes.extend(millis(hello.began).to_le_bytes());
                bytes.extend(u32::try_from(hello.secret.len()).unwrap_or(0).to_le_bytes());
                bytes.extend(hello.secret.as_bytes());
                bytes.extend(path(hello.kept.as_ref()));
                1
            }
            Self::Attach => 2,
            Self::Failed(wrong, number) => {
                bytes.push(u8::from(*wrong == Wrong::Program));
                bytes.extend(number.to_le_bytes());
                3
            }
            Self::End => 4,
            Self::Kept(kept) => {
                bytes.extend(path(kept.as_ref()));
                5
            }
            Self::Above(text) => {
                bytes.extend(text.as_bytes());
                6
            }
            Self::Size(cols, rows, (width, height)) => {
                bytes.extend(cols.to_le_bytes());
                bytes.extend(rows.to_le_bytes());
                bytes.extend(width.to_le_bytes());
                bytes.extend(height.to_le_bytes());
                7
            }
            Self::Snapshot(snapshot) => return write(to, 8, snapshot),
            Self::Marks(marks) => return write(to, 9, marks),
            Self::Time(time) => {
                bytes.extend(millis(*time).to_le_bytes());
                10
            }
            Self::Output(output) => return write(to, OUTPUT, output),
            Self::Input(input) => return write(to, 16, input),
            Self::Seen => 12,
            Self::Live => 13,
            Self::Silent => 14,
            Self::Ended(code) => {
                bytes.extend(code.to_le_bytes());
                15
            }
        };
        write(to, kind, &bytes)
    }

    /// The next frame. `None` when the other side is gone.
    pub(crate) fn read(from: &mut impl Read) -> Result<Option<Self>> {
        let Some((kind, bytes)) = read(from)? else {
            return Ok(None);
        };
        let mut rest = Rest(&bytes);
        let frame = match kind {
            1 => {
                if rest.number()? != LANGUAGE {
                    return Err(ErrorKind::Unsupported.into());
                }
                Self::Hello(Hello {
                    leader: rest.number()?,
                    began: rest.time()?,
                    secret: {
                        let length = usize::try_from(rest.number()?).map_err(|_| broken())?;
                        text(rest.some(length)?.to_vec())?
                    },
                    kept: rest.path(),
                })
            }
            2 => Self::Attach,
            3 => {
                let wrong = match rest.take::<1>()? {
                    [1] => Wrong::Program,
                    _ => Wrong::Device,
                };
                Self::Failed(wrong, i32::from_le_bytes(rest.take()?))
            }
            4 => Self::End,
            5 => Self::Kept(rest.path()),
            6 => Self::Above(text(bytes)?),
            7 => Self::Size(
                u16::from_le_bytes(rest.take()?),
                u16::from_le_bytes(rest.take()?),
                (rest.number()?, rest.number()?),
            ),
            8 => Self::Snapshot(bytes),
            9 => Self::Marks(bytes),
            10 => Self::Time(rest.time()?),
            OUTPUT => Self::Output(bytes),
            12 => Self::Seen,
            13 => Self::Live,
            14 => Self::Silent,
            15 => Self::Ended(i32::from_le_bytes(rest.take()?)),
            16 => Self::Input(bytes),
            _ => return Err(broken()),
        };
        Ok(Some(frame))
    }
}

/// The kind of [`Frame::Output`].
pub(crate) const OUTPUT: u8 = 11;
/// The length of a frame without its content.
pub(crate) const HEAD: usize = 5;

/// Writes one frame in one piece.
pub(crate) fn write(to: &mut impl Write, kind: u8, bytes: &[u8]) -> Result<()> {
    to.write_all(&head(kind, bytes.len())?)?;
    to.write_all(bytes)
}

pub(crate) fn head(kind: u8, length: usize) -> Result<[u8; HEAD]> {
    let length = u32::try_from(length).map_err(|_| broken())?;
    let [a, b, c, d] = length.to_le_bytes();
    Ok([kind, a, b, c, d])
}

fn read(from: &mut impl Read) -> Result<Option<(u8, Vec<u8>)>> {
    let mut kind = [0];
    loop {
        match from.read(&mut kind) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let length = usize::try_from(u32::from_le_bytes(length)).map_err(|_| broken())?;
    if length > LONGEST {
        return Err(broken());
    }
    let mut bytes = Vec::with_capacity(length.min(1024 * 1024));
    from.take(length as u64).read_to_end(&mut bytes)?;
    if bytes.len() < length {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    Ok(Some((kind[0], bytes)))
}

fn broken() -> Error {
    ErrorKind::InvalidData.into()
}

fn text(bytes: Vec<u8>) -> Result<String> {
    String::from_utf8(bytes).map_err(|_| broken())
}

fn path(path: Option<&PathBuf>) -> &[u8] {
    path.map_or(&[], |path| path.as_os_str().as_encoded_bytes())
}

fn path_of(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    return std::ffi::OsString::from(
        <std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(bytes),
    )
    .into();
    // Names that are no text don't come from us there.
    #[cfg(windows)]
    return String::from_utf8_lossy(bytes).into_owned().into();
}

fn millis(time: SystemTime) -> u64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// The part of a frame that was not read yet.
struct Rest<'a>(&'a [u8]);

impl Rest<'_> {
    fn some(&mut self, length: usize) -> Result<&[u8]> {
        let (some, rest) = self.0.split_at_checked(length).ok_or_else(broken)?;
        self.0 = rest;
        Ok(some)
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.some(N)?.try_into().map_err(|_| broken())
    }

    fn number(&mut self) -> Result<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn time(&mut self) -> Result<SystemTime> {
        let since = Duration::from_millis(self.take().map(u64::from_le_bytes)?);
        UNIX_EPOCH.checked_add(since).ok_or_else(broken)
    }

    fn path(&mut self) -> Option<PathBuf> {
        let path = std::mem::take(&mut self.0);
        (!path.is_empty()).then(|| path_of(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn then() -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(1_798_000_000_123)
    }

    #[test]
    fn every_frame_arrives_as_it_was() {
        let hello = |kept| {
            Frame::Hello(Hello {
                leader: 77,
                began: then(),
                secret: "abc".to_owned(),
                kept,
            })
        };
        let frames = [
            hello(None),
            hello(Some("/a/ملف".into())),
            Frame::Failed(Wrong::Program, 2),
            Frame::Failed(Wrong::Device, 28),
            Frame::Attach,
            Frame::End,
            Frame::Kept(None),
            Frame::Kept(Some("/x".into())),
            Frame::Above("مرحبا\n".to_owned()),
            Frame::Size(80, 24, (9, 18)),
            Frame::Snapshot(vec![1, 2, 3]),
            Frame::Marks(vec![0x1b]),
            Frame::Time(then()),
            Frame::Output(vec![0; 100_000]),
            Frame::Seen,
            Frame::Live,
            Frame::Silent,
            Frame::Ended(-1),
            Frame::Input("نعم\r".into()),
        ];
        let mut bytes = Vec::new();
        for frame in &frames {
            frame.write(&mut bytes).expect("written");
        }
        let mut from = &bytes[..];
        for frame in &frames {
            assert_eq!(Frame::read(&mut from).expect("read").as_ref(), Some(frame));
        }
        assert_eq!(Frame::read(&mut from).expect("the end"), None);
    }

    #[test]
    fn broken_frames_are_errors() {
        let mut whole = Vec::new();
        Frame::Size(80, 24, (9, 18))
            .write(&mut whole)
            .expect("written");
        for end in 1..whole.len() {
            assert!(Frame::read(&mut &whole[..end]).is_err(), "{end}");
        }
        for bytes in [
            &[99, 0, 0, 0, 0][..],
            &[7, 1, 0, 0, 0, 0],
            &[6, 1, 0, 0, 0, 0xff],
            &[OUTPUT, 0xff, 0xff, 0xff, 0xff],
        ] {
            assert!(Frame::read(&mut &*bytes).is_err(), "{bytes:?}");
        }
    }

    #[test]
    fn another_language_is_told_apart() {
        let error = Frame::read(&mut &[1, 4, 0, 0, 0, 99, 0, 0, 0][..]).expect_err("another");
        assert_eq!(error.kind(), ErrorKind::Unsupported);
    }
}
