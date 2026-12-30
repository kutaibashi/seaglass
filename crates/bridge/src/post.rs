//! How a thread hands its newest answer to the window. An older one that nobody
//! took is forgotten.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use term::Bell;

/// What both sides hold.
struct Shared<T> {
    slot: Mutex<Option<T>>,
    bell: Bell,
}

/// Where a thread leaves it.
pub(crate) struct Sender<T> {
    shared: Arc<Shared<T>>,
}

/// Where the window finds it.
pub(crate) struct Receiver<T> {
    shared: Arc<Shared<T>>,
}

pub(crate) fn post<T>() -> std::io::Result<(Sender<T>, Receiver<T>)> {
    let shared = Arc::new(Shared {
        slot: Mutex::default(),
        bell: Bell::new()?,
    });
    let sender = Sender {
        shared: Arc::clone(&shared),
    };
    Ok((sender, Receiver { shared }))
}

impl<T> Sender<T> {
    pub(crate) fn send(&self, answer: T) {
        if lock(&self.shared.slot).replace(answer).is_none() {
            // Nobody would hear of it then.
            let _broke = !self.shared.bell.ring();
        }
    }
}

impl<T> Receiver<T> {
    /// Rings when there is an answer to take. The window waits by this number.
    pub(crate) fn wake(&self) -> i32 {
        self.shared.bell.number()
    }

    pub(crate) fn take(&mut self) -> Option<T> {
        let answer = lock(&self.shared.slot).take()?;
        // It has rung once for an answer nobody has taken.
        let _broke = !self.shared.bell.hush();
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
        assert!(sender.shared.bell.ring());
    }
}
