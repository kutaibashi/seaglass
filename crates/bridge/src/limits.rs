//! How much of its limits each AI has used. Claude Code and Antigravity are asked,
//! Codex writes it down. A thread of its own does that, because an answer takes
//! seconds.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistants::Assistant;
use claude::Asker;
use talks::{Window, ask_antigravity, limits_of_codex};

use crate::post::lock;

/// How often it is looked whether something is to be asked.
const OFTEN: Duration = Duration::from_secs(2);
/// How often a program is asked while it runs.
const SELDOM: Duration = Duration::from_secs(5 * 60);
/// How often the records of Codex are looked at.
const LOOK: Duration = Duration::from_secs(60);
/// An older answer says nothing any more.
const STALE: Duration = Duration::from_secs(30 * 60);
/// What Codex wrote down before that is of no use.
const LONG_AGO: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// A program, and the folder where it keeps its things.
pub(crate) type Account = (Assistant, PathBuf);

/// How much of one limit is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Share {
    /// `session`, or something with `week`.
    pub(crate) name: String,
    /// In percent.
    pub(crate) used: u8,
    /// When it begins anew, in the program's words. Empty when it doesn't say.
    pub(crate) resets: String,
    /// The same in seconds since 1970, or 0.
    pub(crate) renews: i64,
    /// When that was true, in seconds since 1970. 0 where it was asked.
    pub(crate) told: i64,
}

impl From<claude::Limit> for Share {
    fn from(limit: claude::Limit) -> Self {
        Self {
            name: limit.name,
            used: limit.used,
            resets: limit.resets,
            renews: 0,
            told: 0,
        }
    }
}

fn shares(limits: Vec<talks::Limit>, told: i64) -> Vec<Share> {
    let share = |limit: talks::Limit| Share {
        name: match limit.window {
            Window::Session => "session",
            Window::Week => "week",
        }
        .to_owned(),
        used: limit.used,
        resets: String::new(),
        renews: limit.renews,
        told,
    };
    limits.into_iter().map(share).collect()
}

/// What is known of each account.
pub(crate) type Shares = BTreeMap<Account, Vec<Share>>;

/// The programs that can be asked, where they are installed.
#[derive(Default)]
pub(crate) struct Askers {
    pub(crate) claude: Option<Asker>,
    pub(crate) antigravity: Option<Asker>,
}

#[derive(Default)]
struct Wishes {
    accounts: Vec<Account>,
    /// The person wants to know them now.
    fresh: bool,
    changed: bool,
    over: bool,
}

struct Shared {
    wishes: Mutex<Wishes>,
    called: Condvar,
    known: Mutex<Shares>,
}

pub(crate) struct Meters {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Meters {
    /// Begins with nothing to ask.
    pub(crate) fn start(askers: Askers) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            wishes: Mutex::default(),
            called: Condvar::new(),
            known: Mutex::default(),
        });
        let thread = std::thread::Builder::new().name("limits".into()).spawn({
            let shared = Arc::clone(&shared);
            move || work(&shared, &askers)
        })?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Says whose limits are wanted from now on.
    pub(crate) fn watch(&self, accounts: &[Account]) {
        let mut wishes = lock(&self.shared.wishes);
        if wishes.accounts != accounts {
            wishes.accounts = accounts.to_vec();
            wishes.changed = true;
            self.shared.called.notify_one();
        }
    }

    /// Asks again.
    pub(crate) fn refresh(&self) {
        let mut wishes = lock(&self.shared.wishes);
        wishes.fresh = true;
        wishes.changed = true;
        self.shared.called.notify_one();
    }

    pub(crate) fn known(&self) -> Shares {
        lock(&self.shared.known).clone()
    }
}

impl Drop for Meters {
    fn drop(&mut self) {
        lock(&self.shared.wishes).over = true;
        self.shared.called.notify_one();
        if let Some(thread) = self.thread.take() {
            // It has nothing to say when it broke.
            let _broke = thread.join().is_err();
        }
    }
}

impl Shared {
    fn is_over(&self) -> bool {
        lock(&self.wishes).over
    }

    /// Waits for something new, or for the time to look again. Gives whose limits are
    /// wanted, and whether that is now, or nothing when it is over.
    fn next(&self) -> Option<(Vec<Account>, bool)> {
        let idle = |wishes: &mut Wishes| !wishes.changed && !wishes.over;
        let (mut wishes, _) = (self.called)
            .wait_timeout_while(lock(&self.wishes), OFTEN, idle)
            .unwrap_or_else(PoisonError::into_inner);
        wishes.changed = false;
        let fresh = std::mem::take(&mut wishes.fresh);
        (!wishes.over).then(|| (wishes.accounts.clone(), fresh))
    }
}

fn work(shared: &Shared, askers: &Askers) {
    // When each was asked last, and when it answered.
    let mut asked: HashMap<Account, (Instant, Instant)> = HashMap::new();
    while let Some((accounts, fresh)) = shared.next() {
        for account in accounts {
            let often = match account.0 {
                Assistant::Codex => LOOK,
                _ => SELDOM,
            };
            let last = asked.get(&account).copied();
            if last.is_some_and(|(asked, _)| asked.elapsed() < often && !fresh) {
                continue;
            }
            let found = askers.look(&account, || !shared.is_over());
            if shared.is_over() {
                return;
            }
            let now = Instant::now();
            if !found.is_empty() {
                lock(&shared.known).insert(account.clone(), found);
                asked.insert(account, (now, now));
                continue;
            }
            // Perhaps there is no network at this moment.
            let answered = last.map_or(now, |(_, answered)| answered);
            if account.0 == Assistant::Codex || answered.elapsed() > STALE {
                lock(&shared.known).remove(&account);
            }
            asked.insert(account, (now, answered));
        }
        forget(&mut lock(&shared.known), now());
    }
}

impl Share {
    /// It has not begun anew by then.
    fn is_of(&self, now: i64) -> bool {
        self.renews == 0 || self.renews > now
    }
}

/// Whatever has begun anew since is not known any more.
fn forget(known: &mut Shares, now: i64) {
    known.retain(|_, shares| {
        shares.retain(|share| share.is_of(now));
        !shares.is_empty()
    });
}

fn now() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs().cast_signed())
}

impl Askers {
    /// What counts now. Nothing when there is no answer.
    fn look(&self, account: &Account, goes_on: impl Fn() -> bool) -> Vec<Share> {
        let mut found = self.ask(account, goes_on);
        let now = now();
        found.retain(|share| share.is_of(now));
        found
    }

    fn ask(&self, (assistant, home): &Account, goes_on: impl Fn() -> bool) -> Vec<Share> {
        match assistant {
            Assistant::Claude => {
                let asker = self.claude.as_ref();
                let answer = asker.and_then(|asker| asker.ask(home, &["/usage"], goes_on));
                let limits = claude::limits(&answer.unwrap_or_default());
                limits.into_iter().map(Share::from).collect()
            }
            Assistant::Codex => {
                let since = SystemTime::now().checked_sub(LONG_AGO);
                let found = limits_of_codex(home, since.unwrap_or(UNIX_EPOCH));
                found.map_or_else(Vec::new, |(limits, at)| shares(limits, at))
            }
            Assistant::Antigravity => {
                let asker = self.antigravity.as_ref();
                let limits = asker.and_then(|asker| ask_antigravity(asker, goes_on));
                shares(limits.unwrap_or_default(), 0)
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_codex_said_before_it_began_anew_is_no_answer() {
        let home = tempfile::tempdir().expect("a folder");
        let folder = home.path().join("sessions/2027/01/01");
        std::fs::create_dir_all(&folder).expect("made");
        let line = format!(
            r#"{{"timestamp":"2027-01-01T10:00:00Z","type":"event_msg","payload":{{"type":"token_count","rate_limits":{{"limit_id":"codex","primary":{{"used_percent":95.0,"window_minutes":300,"resets_at":{}}},"secondary":{{"used_percent":40.0,"window_minutes":10080,"resets_at":{}}}}}}}}}"#,
            now() - 60,
            now() + 86_400
        );
        let name = "rollout-2027-01-01T10-00-00-0199c001-0000-7000-8000-000000000001.jsonl";
        std::fs::write(folder.join(name), line + "\n").expect("written");
        let askers = Askers {
            claude: None,
            antigravity: None,
        };
        let found = askers.look(&(Assistant::Codex, home.path().into()), || true);
        let found: Vec<_> = found.iter().map(|one| (&*one.name, one.used)).collect();
        assert_eq!(found, [("week", 40)]);
    }

    #[test]
    fn what_has_begun_anew_is_not_known_any_more() {
        let share = |name: &str, renews| Share {
            name: name.into(),
            used: 3,
            resets: String::new(),
            renews,
            told: 0,
        };
        let account = |assistant| (assistant, PathBuf::from("/home/me/x"));
        let mut known = Shares::from([
            (
                account(Assistant::Codex),
                vec![share("session", 99), share("week", 101)],
            ),
            (
                account(Assistant::Antigravity),
                vec![share("session", 100), share("week", 100)],
            ),
            // It says that only in words.
            (account(Assistant::Claude), vec![share("session", 0)]),
        ]);
        forget(&mut known, 100);
        assert_eq!(known.len(), 2);
        assert_eq!(known[&account(Assistant::Codex)], [share("week", 101)]);
        assert_eq!(known[&account(Assistant::Claude)], [share("session", 0)]);
    }
}
