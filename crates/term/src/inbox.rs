//! What waits for a session's engine: requests from the window and output from
//! the program. Requests go first, so a flood of output never delays a key.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// The program has to wait once this much of its output is unread.
const FULL: usize = 256 * 1024;

pub(crate) enum Next<R> {
    Request(R),
    Output(Vec<u8>),
    /// Nothing came before the given moment.
    Late,
}

struct Waiting<R> {
    requests: VecDeque<R>,
    output: Vec<u8>,
    closed: bool,
}

pub(crate) struct Inbox<R> {
    waiting: Mutex<Waiting<R>>,
    arrived: Condvar,
    emptied: Condvar,
}

impl<R> Inbox<R> {
    pub(crate) fn new() -> Self {
        Self {
            waiting: Mutex::new(Waiting {
                requests: VecDeque::new(),
                output: Vec::new(),
                closed: false,
            }),
            arrived: Condvar::new(),
            emptied: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Waiting<R>> {
        // No code here can stop halfway through a change, so the data is sound.
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn request(&self, request: R) {
        self.lock().requests.push_back(request);
        self.arrived.notify_one();
    }

    /// Adds program output, waiting while there is too much. Returns `false`
    /// when nobody will read it any more.
    pub(crate) fn output(&self, bytes: &[u8]) -> bool {
        let mut waiting = self
            .emptied
            .wait_while(self.lock(), |waiting| {
                waiting.output.len() >= FULL && !waiting.closed
            })
            .unwrap_or_else(PoisonError::into_inner);
        if waiting.closed {
            return false;
        }
        waiting.output.extend_from_slice(bytes);
        self.arrived.notify_one();
        true
    }

    /// Waits for the next thing to do.
    pub(crate) fn next(&self, until: Option<Instant>) -> Next<R> {
        let mut waiting = self.lock();
        loop {
            if let Some(request) = waiting.requests.pop_front() {
                return Next::Request(request);
            }
            if !waiting.output.is_empty() {
                let output = std::mem::take(&mut waiting.output);
                self.emptied.notify_one();
                return Next::Output(output);
            }
            waiting = match until {
                None => self
                    .arrived
                    .wait(waiting)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(until) => {
                    let left = until.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Next::Late;
                    }
                    self.arrived
                        .wait_timeout(waiting, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
    }

    /// Nobody will call [`Inbox::next`] again.
    pub(crate) fn close(&self) {
        self.lock().closed = true;
        self.emptied.notify_all();
    }
}
