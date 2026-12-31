//! Voice typing for the window.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use voice::{Fault, Heard, Listening, Models, Tongue, Wishes, Words};

use crate::ffi::{HeardData, HeardKind};

/// Every window has its own voice, but the models are there once.
static MODELS: Mutex<Option<(PathBuf, Models)>> = Mutex::new(None);

fn models_in(folder: &Path) -> Models {
    let mut known = MODELS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((place, models)) = &*known
        && place == folder
    {
        return models.clone();
    }
    let models = Models::new(folder.to_owned());
    *known = Some((folder.to_owned(), models.clone()));
    models
}

pub(crate) struct Voice {
    models: Models,
    listening: Option<Listening>,
}

pub(crate) fn open_voice(folder: &str) -> Box<Voice> {
    Box::new(Voice {
        models: models_in(Path::new(folder)),
        listening: None,
    })
}

impl Voice {
    pub(crate) fn begin(&mut self, english: bool, arabic: bool, words: &str, command: bool) {
        let tongue = match (english, arabic) {
            (true, false) => Some(Tongue::English),
            (false, true) => Some(Tongue::Arabic),
            _ => None,
        };
        let wishes = Wishes {
            tongue,
            words: Words::read(words),
            is_command: command,
        };
        self.listening = Some(Listening::begin(&self.models, wishes));
    }

    pub(crate) fn sound(&self, sound: &[f32]) {
        if let Some(listening) = &self.listening {
            listening.sound(sound);
        }
    }

    pub(crate) fn end(&self) {
        if let Some(listening) = &self.listening {
            listening.end();
        }
    }

    pub(crate) fn give_up(&mut self) {
        self.listening = None;
    }

    pub(crate) fn forget(&self) {
        self.models.forget();
    }

    pub(crate) fn take(&mut self) -> HeardData {
        let heard = self.listening.as_ref().and_then(Listening::heard);
        let data = |kind, sure| HeardData {
            kind,
            arabic: false,
            sure,
            open: String::new(),
        };
        let data = match heard {
            None => return data(HeardKind::Nothing, String::new()),
            Some(Heard::Live { tongue, sure, open }) => {
                return HeardData {
                    kind: HeardKind::Live,
                    arabic: tongue == Tongue::Arabic,
                    sure,
                    open,
                };
            }
            Some(Heard::Done(text)) => data(HeardKind::Done, text),
            Some(Heard::Failed(Fault::Missing(_))) => data(HeardKind::Missing, String::new()),
            Some(Heard::Failed(Fault::Broken(_))) => data(HeardKind::Broken, String::new()),
        };
        self.listening = None;
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_models_it_says_so_and_can_begin_again() {
        let mut voice = open_voice("/nowhere/at/all");
        assert!(voice.take().kind == HeardKind::Nothing);
        for _ in 0..2 {
            voice.begin(true, false, "", false);
            voice.sound(&[0.0; 160]);
            voice.end();
            let mut data = voice.take();
            while data.kind == HeardKind::Nothing {
                std::thread::yield_now();
                data = voice.take();
            }
            assert!(data.kind == HeardKind::Missing && data.sure.is_empty());
        }
        voice.begin(false, false, "", false);
        voice.give_up();
        assert!(voice.take().kind == HeardKind::Nothing);
    }
}
