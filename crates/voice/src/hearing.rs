//! One time that somebody speaks, from the press of the key to the text.

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Instant;

use tinyasr::{Event, Options, Session, Transcription, Word};

use crate::{Fault, Models, RATE, Tongue, Words, as_command};

/// What the text is for.
#[derive(Clone, Debug, Default)]
pub struct Wishes {
    /// The language that is spoken. Without one, it is found out.
    pub tongue: Option<Tongue>,
    pub words: Words,
    /// It goes to a shell that waits for a command.
    pub is_command: bool,
}

/// What was made of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// While somebody speaks: what won't change any more, and what may.
    Live {
        tongue: Tongue,
        sure: String,
        open: String,
    },
    /// The whole text. It is empty when there were no words.
    Done(String),
    Failed(Fault),
}

enum Piece {
    Sound(Vec<f32>),
    End,
}

/// Listens until it is told to end. Without that, it is as if nothing was said.
pub struct Listening {
    pieces: Sender<Piece>,
    heard: Receiver<Heard>,
}

const fn seconds(count: usize) -> usize {
    count * RATE as usize
}

/// So much speech tells one language from the other for the first time.
const ENOUGH: usize = seconds(3) / 2;
/// How much of the last sound is looked through for it.
const RECENT: usize = seconds(6);
/// After that much more sound it is asked again, as the first answer can be
/// wrong.
const AGAIN: [usize; 3] = [seconds(2), seconds(5), seconds(10)];
/// The language is known from the first minute.
const FIRST: usize = seconds(60);
/// What is longer isn't read a second time: what was read meanwhile is good.
const LONG: usize = seconds(60);
/// Shorter than any word.
const SHORTEST: usize = seconds(1) / 5;
/// The last word is read better with a pause after it.
const PAUSE: usize = seconds(2) / 5;

impl Listening {
    /// Begins at once. The models are read meanwhile, and no sound is lost.
    #[must_use]
    pub fn begin(models: &Models, wishes: Wishes) -> Self {
        let (pieces, sounds) = mpsc::channel();
        let (tell, heard) = mpsc::channel();
        let models = models.clone();
        std::thread::spawn(move || {
            let mut ear = Ear {
                models,
                wishes,
                sounds,
                tell,
                all: Vec::new(),
            };
            let last = match ear.listen() {
                Ok(Some(text)) => Heard::Done(text),
                Ok(None) => return,
                Err(fault) => Heard::Failed(fault),
            };
            // Whoever began it may be gone.
            drop(ear.tell.send(last));
        });
        Self { pieces, heard }
    }

    /// Takes more sound, of one ear and [`RATE`] values a second.
    pub fn sound(&self, sound: &[f32]) {
        // After a fault nobody takes it.
        drop(self.pieces.send(Piece::Sound(sound.to_vec())));
    }

    /// That was all. The text comes as [`Heard::Done`].
    pub fn end(&self) {
        drop(self.pieces.send(Piece::End));
    }

    /// The next thing that is known by now. Should the listening have broken
    /// off, there were no words.
    #[must_use]
    pub fn heard(&self) -> Option<Heard> {
        match self.heard.try_recv() {
            Ok(heard) => Some(heard),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Heard::Done(String::new())),
        }
    }

    /// Waits for the next thing. `None` when nothing more comes.
    #[must_use]
    pub fn wait(&self) -> Option<Heard> {
        self.heard.recv().ok()
    }
}

/// How the sound goes on.
enum Next {
    More,
    End,
    /// Nobody wants to know any more.
    Gone,
}

struct Ear {
    models: Models,
    wishes: Wishes,
    sounds: Receiver<Piece>,
    tell: Sender<Heard>,
    all: Vec<f32>,
}

impl Ear {
    /// Waits for sound and takes all there is.
    fn take(&mut self) -> Next {
        let Ok(mut piece) = self.sounds.recv() else {
            return Next::Gone;
        };
        loop {
            match piece {
                Piece::Sound(sound) => self.all.extend(sound),
                Piece::End => return Next::End,
            }
            piece = match self.sounds.try_recv() {
                Ok(piece) => piece,
                Err(TryRecvError::Empty) => return Next::More,
                Err(TryRecvError::Disconnected) => return Next::Gone,
            };
        }
    }

    /// Which language this is.
    fn tongue_of(&self, sound: &[f32]) -> Result<Option<Tongue>, Fault> {
        let tongues = self.models.tongues()?;
        let found = tongues.detect(sound, &[Tongue::English.code(), Tongue::Arabic.code()]);
        Ok(found.and_then(|(code, _)| Tongue::of(&code)))
    }

    fn listen(&mut self) -> Result<Option<String>, Fault> {
        let mut tongue = match self.wishes.tongue {
            Some(tongue) => tongue,
            None => match self.find_tongue()? {
                (Next::More, Some(tongue)) => tongue,
                (Next::Gone, _) => return Ok(None),
                (_, tongue) => return self.read_all(tongue).map(Some),
            },
        };
        let first = self.all.len();
        let mut again = AGAIN.iter().map(|more| first + more).peekable();
        // Once for each language it is taken for.
        loop {
            let writer = self.models.writer(tongue)?;
            let began = Instant::now();
            let options = Options {
                clock: Some(Box::new(move || began.elapsed().as_secs_f64())),
                ..Options::default()
            };
            let Ok(mut session) = Session::new(&writer, tongue.code(), options) else {
                return Ok(Some(String::new()));
            };
            session.set_context(&[(&self.wishes.words.hint(), 1.0)], 0.0);
            let mut live = Live::default();
            let mut told = 0;
            let end = loop {
                live.take(session.push(&self.all[told..]));
                told = self.all.len();
                self.show(tongue, &live);
                if self.wishes.tongue.is_none() && again.next_if(|at| told >= *at).is_some() {
                    let other = self.tongue_of(&self.all[..told.min(FIRST)])?;
                    if let Some(other) = other.filter(|other| *other != tongue) {
                        break Err(other);
                    }
                }
                match self.take() {
                    Next::More => {}
                    Next::End => break Ok(()),
                    Next::Gone => return Ok(None),
                }
            };
            if let Err(other) = end {
                tongue = other;
                continue;
            }
            let last = match self.wishes.tongue {
                Some(tongue) => Some(tongue),
                None => self.tongue_of(&self.all[..self.all.len().min(FIRST)])?,
            };
            if self.all.len() < LONG || last != Some(tongue) {
                return self.read_all(last).map(Some);
            }
            live.take(session.push(&self.all[told..]));
            live.take(session.finish());
            return Ok(Some(self.finished(&live.whole())));
        }
    }

    /// Listens until the language is known, or until the end.
    fn find_tongue(&mut self) -> Result<(Next, Option<Tongue>), Fault> {
        let tongues = self.models.tongues()?;
        let mut asked = 0;
        loop {
            let next = self.take();
            let count = self.all.len();
            match next {
                Next::More if count < asked + seconds(1) / 4 => {}
                Next::More => {
                    asked = count;
                    let recent = &self.all[count.saturating_sub(RECENT)..];
                    let speech = tongues.speech(recent).unwrap_or_default();
                    if speech.len() >= ENOUGH
                        && let Some(tongue) = self.tongue_of(recent)?
                    {
                        return Ok((Next::More, Some(tongue)));
                    }
                }
                Next::End => {
                    return Ok((Next::End, self.tongue_of(&self.all[..count.min(FIRST)])?));
                }
                Next::Gone => return Ok((Next::Gone, None)),
            }
        }
    }

    /// Reads the whole recording in one go, which is more exact than what was
    /// read while it came.
    fn read_all(&self, tongue: Option<Tongue>) -> Result<String, Fault> {
        let Some(tongue) = tongue.filter(|_| self.all.len() >= SHORTEST) else {
            return Ok(String::new());
        };
        let writer = self.models.writer(tongue)?;
        let Ok(mut reading) = Transcription::new(&writer, tongue.code(), tinyasr::DEFAULT_BEAM)
        else {
            return Ok(String::new());
        };
        reading.set_context(&[(&self.wishes.words.hint(), 1.0)], 0.0);
        reading.push(&self.all);
        reading.push(&[0.0; PAUSE]);
        reading.finish();
        let words: Vec<Word> = reading.flatten().collect();
        Ok(self.finished(&joined(&words)))
    }

    fn show(&self, tongue: Tongue, live: &Live) {
        let heard = Heard::Live {
            tongue,
            sure: joined(&live.sure),
            open: joined(&live.open),
        };
        drop(self.tell.send(heard));
    }

    fn finished(&self, text: &str) -> String {
        let text = self.wishes.words.fixed(text);
        if self.wishes.is_command {
            as_command(&text)
        } else {
            text
        }
    }
}

/// The words so far.
#[derive(Default)]
struct Live {
    sure: Vec<Word>,
    open: Vec<Word>,
}

impl Live {
    fn take(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    self.sure.extend(words);
                    self.open.clear();
                }
                Event::Replace(words) => self.sure = words,
                Event::Partial { open, tail } => {
                    self.open = open;
                    self.open.extend(tail);
                }
                Event::Eou { .. } => {}
            }
        }
    }

    fn whole(&self) -> String {
        let all = [self.sure.as_slice(), self.open.as_slice()].concat();
        joined(&all)
    }
}

fn joined(words: &[Word]) -> String {
    let mut text = String::new();
    for word in words {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    text
}
