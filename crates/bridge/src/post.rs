//! How a thread hands its newest answer to the window. An older one that nobody
//! took is forgotten.

use std::io::{PipeReader, PipeWriter, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What both sides hold. Were the pipe only the window's, an answer that comes
/// after it would end the program, whose main part leaves that rule in place.
struct Shared<T> {
    slot: Mutex<Option<T>>,
    wake: PipeReader,
}

/// Where a thread leaves it.
pub(crate) struct Sender<T> {
    shared: Arc<Shared<T>>,
    bell: PipeWriter,
}

/// Where the window finds it.
pub(crate) struct Receiver<T> {
    shared: Arc<Shared<T>>,
}

pub(crate) fn post<T>() -> std::io::Result<(Sender<T>, Receiver<T>)> {
    let (wake, bell) = std::io::pipe()?;
    let slot = Mutex::default();
    let shared = Arc::new(Shared { slot, wake });
    let sender = Sender {
        shared: Arc::clone(&shared),
        bell,
    };
    Ok((sender, Receiver { shared }))
}

impl<T> Sender<T> {
    pub(crate) fn send(&self, answer: T) {
        if lock(&self.shared.slot).replace(answer).is_none() {
            // Nobody would hear of it then.
            let _broke = (&self.bell).write_all(&[1]).is_err();
        }
    }
}

impl<T> Receiver<T> {
    /// Readable when there is an answer to take.
    pub(crate) fn wake(&self) -> BorrowedFd<'_> {
        self.shared.wake.as_fd()
    }

    pub(crate) fn take(&mut self) -> Option<T> {
        let answer = lock(&self.shared.slot).take()?;
        // One byte waits for each answer nobody has taken.
        let _broke = (&self.shared.wake).read(&mut [0]).is_err();
        Some(answer)
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_killed_by_an_answer_that_comes_too_late() {
        let (sender, mut receiver) = post().expect("a pipe");
        sender.send(1);
        sender.send(2);
        assert_eq!(receiver.take(), Some(2));
        assert_eq!(receiver.take(), None);
        drop(receiver);
        // A broken pipe ends a program whose main part is C++.
        assert!((&sender.bell).write_all(&[1]).is_ok());
    }
}
