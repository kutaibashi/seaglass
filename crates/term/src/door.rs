//! How a window and a keeper reach each other: by a socket on Linux. Windows has
//! none that works everywhere, so there it is a connection inside of this
//! computer, and both sides prove first who they are.

#[cfg(unix)]
mod system {
    use std::io::ErrorKind;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;

    pub(crate) type Stream = UnixStream;

    /// Where windows knock.
    pub(crate) struct Door(UnixListener);

    impl Door {
        /// Opens one, for this person alone.
        pub(crate) fn open(place: &Path) -> std::io::Result<Self> {
            if let Some(folder) = place.parent() {
                private::folder(folder)?;
            }
            // Whoever starts a session has looked whether another one is there.
            let _none = std::fs::remove_file(place).is_err();
            UnixListener::bind(place).map(Self)
        }

        pub(crate) fn next(&self) -> std::io::Result<Stream> {
            self.0.accept().map(|(stream, _)| stream)
        }
    }

    /// Knocks at a door. `None` when there is none.
    pub(crate) fn knock(place: &Path) -> std::io::Result<Option<Stream>> {
        match UnixStream::connect(place) {
            Ok(stream) => Ok(Some(stream)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) if error.kind() == ErrorKind::ConnectionRefused => {
                // Its keeper was killed. Only the name is left.
                let _gone = std::fs::remove_file(place).is_err();
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Ends whoever is behind a door and doesn't do it when asked.
    pub(crate) fn force(_place: &Path, stream: &Stream) {
        if let Ok(keeper) = rustix::net::sockopt::socket_peercred(stream) {
            let end = rustix::process::Signal::TERM;
            let _gone = rustix::process::kill_process(keeper.pid, end).is_err();
        }
    }
}

#[cfg(windows)]
mod system {
    use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Result, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::path::Path;
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::time::{Duration, Instant};

    use crate::pty::secret;

    pub(crate) type Stream = TcpStream;

    /// The first byte of a keeper whose program runs.
    pub(crate) const STARTED: u8 = 1;
    /// How long the other side may take to prove who it is.
    const PATIENCE: Duration = Duration::from_secs(3);
    /// How long a new keeper may take, on a computer that is just starting.
    const START: Duration = Duration::from_secs(20);

    /// The number of a door, and what each side says to prove who it is. It
    /// stands in a file in the person's own folder, which nobody else can read.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Way {
        port: u16,
        keeper_says: String,
        window_says: String,
        process: u32,
    }

    impl Way {
        fn to(door: &TcpListener) -> Result<Self> {
            Ok(Self {
                port: door.local_addr()?.port(),
                keeper_says: secret()? + &secret()?,
                window_says: secret()? + &secret()?,
                process: std::process::id(),
            })
        }

        fn write(&self) -> String {
            let Self {
                port,
                keeper_says,
                window_says,
                process,
            } = self;
            format!("{port} {keeper_says} {window_says} {process}\n")
        }

        fn read(line: &str) -> Option<Self> {
            let mut words = line.split_ascii_whitespace();
            let way = Self {
                port: words.next()?.parse().ok()?,
                keeper_says: words.next()?.to_owned(),
                window_says: words.next()?.to_owned(),
                process: words.next()?.parse().ok()?,
            };
            (way.keeper_says.len() == 32 && way.window_says.len() == 32).then_some(way)
        }
    }

    /// Proves who we are. Only the keeper speaks first: what it says is of no use
    /// to whoever has its number by now.
    fn prove(
        mut stream: &Stream,
        first: Option<&str>,
        hears: &str,
        then: Option<&str>,
    ) -> Result<()> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        if let Some(first) = first {
            stream.write_all(first.as_bytes())?;
        }
        let mut heard = vec![0; hears.len()];
        stream.read_exact(&mut heard)?;
        if heard != hears.as_bytes() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if let Some(then) = then {
            stream.write_all(then.as_bytes())?;
        }
        stream.set_read_timeout(None)
    }

    /// Where windows knock.
    pub(crate) struct Door {
        door: TcpListener,
        way: Way,
    }

    impl Door {
        /// Opens one, for this person alone.
        pub(crate) fn open(place: &Path) -> Result<Self> {
            if let Some(folder) = place.parent() {
                private::folder(folder)?;
            }
            let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let way = Way::to(&door)?;
            let draft = place.with_extension("new");
            std::fs::write(&draft, way.write())?;
            std::fs::rename(&draft, place)?;
            Ok(Self { door, way })
        }

        /// The next one who proves to be a window of this person.
        pub(crate) fn next(&self) -> Result<Stream> {
            let (stream, _) = self.door.accept()?;
            let Way {
                keeper_says,
                window_says,
                ..
            } = &self.way;
            prove(&stream, Some(keeper_says), window_says, None)?;
            Ok(stream)
        }
    }

    fn way_at(place: &Path) -> Result<Option<Way>> {
        match std::fs::read_to_string(place) {
            Ok(line) => Ok(Way::read(&line)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Knocks at a door. `None` when there is none.
    pub(crate) fn knock(place: &Path) -> Result<Option<Stream>> {
        let Some(way) = way_at(place)? else {
            return Ok(None);
        };
        // The keeper is gone, perhaps with the computer, when another program has
        // its number, or nobody.
        let is_keeper = |name: String| name.contains("keeper");
        let gone = || {
            let _gone = std::fs::remove_file(place).is_err();
            Ok(None)
        };
        if !processes::name(way.process).is_some_and(is_keeper) {
            return gone();
        }
        let Ok(stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, way.port)) else {
            return gone();
        };
        match prove(&stream, None, &way.keeper_says, Some(&way.window_says)) {
            Ok(()) => Ok(Some(stream)),
            Err(error) if error.kind() == ErrorKind::PermissionDenied => gone(),
            Err(error) => Err(error),
        }
    }

    /// Ends whoever is behind a door and doesn't do it when asked.
    pub(crate) fn force(place: &Path, _stream: &Stream) {
        if let Ok(Some(way)) = way_at(place) {
            processes::end(way.process);
        }
        let _gone = std::fs::remove_file(place).is_err();
    }

    /// Starts a keeper, and waits until it is connected with this window.
    pub(crate) fn start(command: &mut Command) -> Result<(Child, Stream)> {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let way = Way::to(&door)?;
        let mut child = command.stdin(Stdio::piped()).spawn()?;
        let told = child
            .stdin
            .take()
            .map(|mut to: ChildStdin| to.write_all(way.write().as_bytes()));
        told.ok_or(ErrorKind::BrokenPipe)??;
        door.set_nonblocking(true)?;
        let begin = Instant::now();
        loop {
            match door.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false)?;
                    if prove(&stream, None, &way.keeper_says, Some(&way.window_says)).is_ok() {
                        return Ok((child, stream));
                    }
                }
                Err(error) if error.kind() != ErrorKind::WouldBlock => return Err(error),
                Err(_) => std::thread::sleep(Duration::from_millis(2)),
            }
            if child.try_wait()?.is_some() {
                return Err(ErrorKind::BrokenPipe.into());
            }
            if begin.elapsed() > START {
                let _gone = child.kill().is_err();
                return Err(ErrorKind::TimedOut.into());
            }
        }
    }

    /// The window that has started this keeper.
    pub(crate) fn window() -> Result<Stream> {
        let mut line = String::new();
        BufReader::new(std::io::stdin()).read_line(&mut line)?;
        let way = Way::read(&line).ok_or_else(|| Error::from(ErrorKind::InvalidData))?;
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, way.port))?;
        prove(&stream, Some(&way.keeper_says), &way.window_says, None)?;
        Ok(stream)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_who_knows_the_words_comes_in() {
            let folder = tempfile::tempdir().expect("a folder");
            let place = folder.path().join("door");
            let door = Door::open(&place).expect("a door");
            let port = door.way.port;
            std::thread::scope(|scope| {
                let guest = scope.spawn(|| door.next());
                let mut stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("there");
                stranger.write_all(&[b'0'; 32]).expect("said");
                assert!(guest.join().expect("no fault").is_err());
            });
            assert_eq!(Way::read(&door.way.write()).as_ref(), Some(&door.way));
            assert_eq!(Way::read("7 a b 1"), None);
            // This process is no keeper, so what the file says is of another time.
            assert!(knock(&place).expect("no fault").is_none() && !place.exists());
        }
    }
}

pub(crate) use system::*;
