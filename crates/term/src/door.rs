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

    use hmac::{Hmac, Mac};
    use sha2::Sha256;

    use crate::pty::secret;

    pub(crate) type Stream = TcpStream;

    /// The first byte of a keeper whose program runs.
    pub(crate) const STARTED: u8 = 1;
    /// How long a key is, and what one side asks the other.
    const LETTERS: usize = 32;
    /// How long the other side may take to prove who it is.
    const PATIENCE: Duration = Duration::from_secs(3);
    /// How long a new keeper may take, on a computer that is just starting.
    const START: Duration = Duration::from_secs(20);

    /// The number of a door, and the key with which both sides prove who they
    /// are. It stands in a file in the person's own folder, which nobody else can
    /// read, and never goes over the connection.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Way {
        port: u16,
        key: String,
        process: u32,
    }

    impl Way {
        fn to(door: &TcpListener) -> Result<Self> {
            Ok(Self {
                port: door.local_addr()?.port(),
                key: secret()? + &secret()?,
                process: std::process::id(),
            })
        }

        fn write(&self) -> String {
            let Self { port, key, process } = self;
            format!("{port} {key} {process}\n")
        }

        fn read(line: &str) -> Option<Self> {
            let mut words = line.split_ascii_whitespace();
            let way = Self {
                port: words.next()?.parse().ok()?,
                key: words.next()?.to_owned(),
                process: words.next()?.parse().ok()?,
            };
            (way.key.len() == LETTERS).then_some(way)
        }
    }

    /// Which side proves something. One can't be sent back what it said itself.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Side {
        Window,
        Keeper,
    }

    impl Side {
        /// What only this side of this one connection can say.
        fn proof(self, key: &str, of_window: &[u8], of_keeper: &[u8]) -> Result<Hmac<Sha256>> {
            let mut proof = Hmac::new_from_slice(key.as_bytes()).map_err(Error::other)?;
            proof.update(match self {
                Self::Window => b"window",
                Self::Keeper => b"keeper",
            });
            proof.update(of_window);
            proof.update(of_keeper);
            Ok(proof)
        }
    }

    /// Proves who we are, and lets the other side prove it. Each asks something
    /// new every time, so what is heard once is of no use later.
    fn prove(mut stream: &Stream, side: Side, key: &str) -> Result<()> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        let ours = secret()? + &secret()?;
        stream.write_all(ours.as_bytes())?;
        let mut theirs = [0; LETTERS];
        stream.read_exact(&mut theirs)?;
        let (of_window, of_keeper, other) = match side {
            Side::Window => (ours.as_bytes(), &theirs[..], Side::Keeper),
            Side::Keeper => (&theirs[..], ours.as_bytes(), Side::Window),
        };
        let says = side.proof(key, of_window, of_keeper)?.finalize();
        // The window begins: a keeper says nothing to a stranger.
        if side == Side::Window {
            stream.write_all(&says.clone().into_bytes())?;
        }
        let mut heard = [0; 32];
        stream.read_exact(&mut heard)?;
        other
            .proof(key, of_window, of_keeper)?
            .verify_slice(&heard)
            .map_err(|_| Error::from(ErrorKind::PermissionDenied))?;
        if side == Side::Keeper {
            stream.write_all(&says.into_bytes())?;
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
            prove(&stream, Side::Keeper, &self.way.key)?;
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
        match prove(&stream, Side::Window, &way.key) {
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
                    if prove(&stream, Side::Window, &way.key).is_ok() {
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
        prove(&stream, Side::Keeper, &way.key)?;
        Ok(stream)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_window_trusts_nobody_who_sends_its_own_words_back() {
            let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a door");
            let port = door.local_addr().expect("a number").port();
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    let (mut stream, _) = door.accept().expect("a guest");
                    let mut heard = [0; LETTERS + 32];
                    stream.read_exact(&mut heard[..LETTERS]).expect("asked");
                    stream.write_all(&heard[..LETTERS]).expect("said");
                    stream.read_exact(&mut heard[LETTERS..]).expect("proved");
                    stream.write_all(&heard[LETTERS..]).expect("said");
                });
                let window = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("there");
                let key = "k".repeat(LETTERS);
                let told = prove(&window, Side::Window, &key).expect_err("no keeper");
                assert_eq!(told.kind(), ErrorKind::PermissionDenied);
            });
        }

        #[test]
        fn only_who_knows_the_words_comes_in() {
            let folder = tempfile::tempdir().expect("a folder");
            let place = folder.path().join("door");
            let door = Door::open(&place).expect("a door");
            let port = door.way.port;
            std::thread::scope(|scope| {
                let guest = scope.spawn(|| door.next());
                let mut stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("there");
                stranger.write_all(&[b'0'; LETTERS + 32]).expect("said");
                assert!(guest.join().expect("no fault").is_err());
                // It asked something, and then said no more.
                let mut heard = Vec::new();
                let _reset = stranger.read_to_end(&mut heard).is_err();
                assert!(heard.len() <= LETTERS);
                assert!(!String::from_utf8_lossy(&heard).contains(&door.way.key));

                let guest = scope.spawn(|| door.next());
                let friend = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("there");
                prove(&friend, Side::Window, &door.way.key).expect("the keeper is one");
                guest.join().expect("no fault").expect("the window is one");
            });
            assert_eq!(Way::read(&door.way.write()).as_ref(), Some(&door.way));
            assert_eq!(Way::read("7 a 1"), None);
            // This process is no keeper, so what the file says is of another time.
            assert!(knock(&place).expect("no fault").is_none() && !place.exists());
        }
    }
}

pub(crate) use system::*;
