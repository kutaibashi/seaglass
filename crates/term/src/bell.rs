//! Wakes the window, which sleeps until the system says that something can be read.

use std::io::{Read, Write};

#[cfg(unix)]
type Ends = (std::io::PipeReader, std::io::PipeWriter);
#[cfg(windows)]
type Ends = (std::net::TcpStream, std::net::TcpStream);

/// A bell with room for one ring. Whoever hears it calls [`Bell::hush`].
///
/// Both ends stay together: writing to a pipe nobody can read would end the
/// whole program, because a C++ main leaves the system's SIGPIPE rule in place.
#[derive(Debug)]
pub struct Bell {
    ends: Ends,
}

impl Bell {
    /// A silent bell.
    ///
    /// # Errors
    ///
    /// When the system has nothing left for it.
    pub fn new() -> std::io::Result<Self> {
        Ok(Self { ends: ends()? })
    }

    /// Rings. Whether that worked.
    pub fn ring(&self) -> bool {
        (&self.ends.1).write_all(&[1]).is_ok()
    }

    /// Takes one ring away. Whether that worked.
    pub fn hush(&self) -> bool {
        (&self.ends.0).read_exact(&mut [0]).is_ok()
    }

    /// The number by which the window waits for it.
    #[must_use]
    pub fn number(&self) -> i32 {
        #[cfg(unix)]
        return std::os::fd::AsRawFd::as_raw_fd(&self.ends.0);
        // Windows uses no more of a number than this, on every system.
        #[cfg(windows)]
        return i32::try_from(std::os::windows::io::AsRawSocket::as_raw_socket(
            &self.ends.0,
        ))
        .unwrap_or(-1);
    }
}

#[cfg(unix)]
impl std::os::fd::AsFd for Bell {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.ends.0.as_fd()
    }
}

#[cfg(unix)]
fn ends() -> std::io::Result<Ends> {
    std::io::pipe()
}

/// The window can wait only for connections there, so this is one with itself.
#[cfg(windows)]
fn ends() -> std::io::Result<Ends> {
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let bell = TcpStream::connect(door.local_addr()?)?;
    bell.set_nodelay(true)?;
    let ours = bell.local_addr()?;
    loop {
        // Another program may have knocked in between.
        let (wake, from) = door.accept()?;
        if from == ours {
            return Ok((wake, bell));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_is_heard_once() {
        let bell = Bell::new().expect("a bell");
        assert!(bell.number() > 0);
        for _ in 0..3 {
            assert!(bell.ring());
            assert!(bell.hush());
        }
    }
}
