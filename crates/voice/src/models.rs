//! The files that know the languages. Each is read when it is needed first.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use flate2::bufread::GzDecoder;
use tinyasr::lid;

use crate::Tongue;

/// Why nothing can be written down.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// A file of the models isn't there.
    #[error("{0} is missing")]
    Missing(PathBuf),
    /// It is there but can't be used.
    #[error("{0} is broken")]
    Broken(PathBuf),
}

/// Tells speech from silence, and one language from the other.
const PAUSES: &str = "pauses.onnx.gz";
const TONGUES: &str = "tongues.bin.gz";

/// No model is larger, so a file that says so is broken.
const LARGEST: u64 = 200 << 20;

/// More don't make it faster: the steps are small.
const MOST_THREADS: usize = 4;

/// The models that were read so far. They take about 120 MB for each language.
#[derive(Default)]
struct Kept {
    pauses: Option<Arc<Vec<u8>>>,
    tongues: Option<Arc<lid::Model>>,
    english: Option<Arc<tinyasr::Models>>,
    arabic: Option<Arc<tinyasr::Models>>,
}

/// The models in one folder.
#[derive(Clone)]
pub struct Models {
    folder: PathBuf,
    kept: Arc<Mutex<Kept>>,
}

impl Models {
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            kept: Arc::default(),
        }
    }

    fn file_of(tongue: Tongue) -> &'static str {
        match tongue {
            Tongue::English => "english.tzf.gz",
            Tongue::Arabic => "arabic.tzf.gz",
        }
    }

    /// Whether all of them are there.
    #[must_use]
    pub fn are_there(&self) -> bool {
        let all = [
            PAUSES,
            TONGUES,
            Self::file_of(Tongue::English),
            Self::file_of(Tongue::Arabic),
        ];
        all.iter().all(|name| self.folder.join(name).is_file())
    }

    /// Gives their memory back. Whoever still uses one keeps it until then.
    pub fn forget(&self) {
        *self.kept() = Kept::default();
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn pauses(&self, kept: &mut Kept) -> Result<Arc<Vec<u8>>, Fault> {
        if let Some(pauses) = &kept.pauses {
            return Ok(pauses.clone());
        }
        let pauses = Arc::new(unpacked(&self.folder.join(PAUSES))?);
        Ok(kept.pauses.insert(pauses).clone())
    }

    /// The one that tells the languages apart.
    pub(crate) fn tongues(&self) -> Result<Arc<lid::Model>, Fault> {
        let mut kept = self.kept();
        if let Some(tongues) = &kept.tongues {
            return Ok(tongues.clone());
        }
        let pauses = self.pauses(&mut kept)?;
        let file = self.folder.join(TONGUES);
        let model = lid::Model::from_bytes(&unpacked(&file)?);
        let mut model = model.map_err(|_| Fault::Broken(file))?;
        model
            .set_vad(&pauses)
            .map_err(|_| Fault::Broken(self.folder.join(PAUSES)))?;
        model.set_threads(threads());
        Ok(kept.tongues.insert(Arc::new(model)).clone())
    }

    /// The one that writes a language.
    pub(crate) fn writer(&self, tongue: Tongue) -> Result<Arc<tinyasr::Models>, Fault> {
        let mut kept = self.kept();
        let place = |kept: &mut Kept| match tongue {
            Tongue::English => kept.english.clone(),
            Tongue::Arabic => kept.arabic.clone(),
        };
        if let Some(writer) = place(&mut kept) {
            return Ok(writer);
        }
        let pauses = self.pauses(&mut kept)?;
        let file = self.folder.join(Self::file_of(tongue));
        let asr = unpacked(&file)?;
        let files = tinyasr::Files {
            asr: &asr,
            vad: &pauses,
        };
        let models = tinyasr::Models::load(files);
        let mut models = models.map_err(|_| Fault::Broken(file))?;
        models.set_threads(threads());
        let models = Arc::new(models);
        match tongue {
            Tongue::English => kept.english = Some(models.clone()),
            Tongue::Arabic => kept.arabic = Some(models.clone()),
        }
        Ok(models)
    }
}

fn threads() -> usize {
    let all = std::thread::available_parallelism().map_or(1, usize::from);
    (all / 2).clamp(1, MOST_THREADS)
}

fn unpacked(file: &Path) -> Result<Vec<u8>, Fault> {
    let packed = File::open(file).map_err(|_| Fault::Missing(file.to_owned()))?;
    let mut bytes = Vec::new();
    let mut whole = GzDecoder::new(BufReader::new(packed)).take(LARGEST);
    whole
        .read_to_end(&mut bytes)
        .map_err(|_| Fault::Broken(file.to_owned()))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn a_missing_or_broken_file_is_named() {
        let folder = std::env::temp_dir().join(format!("voice-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let models = Models::new(folder.clone());
        assert!(!models.are_there());
        let pauses = folder.join(PAUSES);
        assert_eq!(models.tongues().err(), Some(Fault::Missing(pauses.clone())));
        std::fs::write(&pauses, "no archive").expect("written");
        assert_eq!(
            models.writer(Tongue::Arabic).err(),
            Some(Fault::Broken(pauses.clone()))
        );
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        packed.write_all(b"no model").expect("packed");
        let packed = packed.finish().expect("packed");
        for name in [PAUSES, TONGUES, "english.tzf.gz", "arabic.tzf.gz"] {
            std::fs::write(folder.join(name), &packed).expect("written");
        }
        assert!(models.are_there());
        assert!(matches!(models.tongues(), Err(Fault::Broken(_))));
        assert!(matches!(
            models.writer(Tongue::English),
            Err(Fault::Broken(_))
        ));
        std::fs::remove_dir_all(&folder).expect("removed");
    }
}
