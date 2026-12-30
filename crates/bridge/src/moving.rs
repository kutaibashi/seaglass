//! Brings along what a person has from the time when the program had another
//! name: settings, saved sessions, and those that still run.

use std::fs::rename;
use std::path::{Path, PathBuf};

/// What its folders are called.
const NAME: &str = "seaglass";
/// What they were called until 29 December 2026.
const BEFORE: &str = "arabic-terminal";

/// Where everything of the person is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Places {
    pub(crate) data: PathBuf,
    pub(crate) settings_file: PathBuf,
    /// The program is still open under its old name and has the files, so they
    /// are where they were.
    pub(crate) old_is_open: bool,
}

/// Moves what is at the old places, where nothing is at the new ones. Says where
/// everything is then. What can't be moved is used where it is.
///
/// Every step stands for itself, so one that was cut short is done the next time.
pub(crate) fn bring(data: &Path, settings_file: &Path, runtime: Option<&Path>) -> Places {
    let mut places = Places {
        data: data.to_owned(),
        settings_file: settings_file.to_owned(),
        old_is_open: false,
    };
    let old_data = data.with_file_name(BEFORE);
    let settings = settings_file.parent().unwrap_or(Path::new("/"));
    let old_settings = settings.with_file_name(BEFORE);
    let is_named = |folder: &Path| folder.file_name().is_some_and(|name| name == NAME);
    if !is_named(data) || !is_named(settings) {
        return places;
    }
    if is_folder(&old_data) && !data.exists() {
        if projects::is_open(&old_data) {
            places.old_is_open = true;
        }
        if places.old_is_open || rename(&old_data, data).is_err() {
            places.data = old_data;
            if is_folder(&old_settings) && !settings.exists() {
                places.settings_file = beside(settings_file, &old_settings);
            }
            return places;
        }
    }
    if is_folder(&old_settings) && !settings.exists() && rename(&old_settings, settings).is_err() {
        places.settings_file = beside(settings_file, &old_settings);
    }
    if let Some(runtime) = runtime {
        // Whoever can't be found goes on where they are, and nobody sees them.
        let _lost = bring_running(runtime, &old_data, data).is_err();
    }
    places
}

/// The folder with the sockets of the sessions that are saved in `data`.
pub(crate) fn sockets(runtime: &Path, data: &Path) -> PathBuf {
    sockets_in(&runtime.join(NAME), data)
}

fn sockets_in(folder: &Path, data: &Path) -> PathBuf {
    // The name of a socket has to be short. This is FNV-1a.
    let mut name: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data.as_os_str().as_encoded_bytes() {
        name = (name ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
    }
    folder.join(format!("{name:016x}"))
}

/// Moves the sockets of the sessions that run. Their shells look for a file in
/// the old folder, so that leads to the new one for as long as they may live.
#[cfg(unix)]
fn bring_running(runtime: &Path, old_data: &Path, data: &Path) -> std::io::Result<()> {
    use std::fs::{read_link, remove_file};
    let old_runtime = runtime.join(BEFORE);
    let leads_here = read_link(old_data).is_ok_and(|to| to == data);
    if !old_runtime.exists() {
        // The person has logged out since.
        return if leads_here {
            remove_file(old_data)
        } else {
            Ok(())
        };
    }
    let (from, to) = (sockets_in(&old_runtime, old_data), sockets(runtime, data));
    if from.is_dir() && !to.exists() {
        private::folder(&runtime.join(NAME))?;
        rename(from, to)?;
    }
    if !leads_here && !old_data.exists() && data.exists() {
        std::os::unix::fs::symlink(data, old_data)?;
    }
    Ok(())
}

/// It never had another name there.
#[cfg(windows)]
fn bring_running(_runtime: &Path, _old_data: &Path, _data: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Whether it is a folder, and not only a way to one.
fn is_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|about| about.is_dir())
}

fn beside(file: &Path, folder: &Path) -> PathBuf {
    folder.join(file.file_name().unwrap_or_default())
}

/// Puts everything where the program had it under its old name.
#[cfg(all(test, unix))]
pub(crate) fn as_before(data: &Path, settings_file: &Path, runtime: &Path) {
    let old_data = data.with_file_name(BEFORE);
    let settings = settings_file.parent().expect("a folder");
    let old_sockets = sockets_in(&runtime.join(BEFORE), &old_data);
    std::fs::create_dir_all(runtime.join(BEFORE)).expect("a folder");
    if sockets(runtime, data).exists() {
        rename(sockets(runtime, data), old_sockets).expect("moved");
    }
    rename(data, old_data).expect("moved");
    rename(settings, settings.with_file_name(BEFORE)).expect("moved");
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs::{create_dir_all, read_to_string, write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::time::SystemTime;

    use tempfile::TempDir;

    use super::*;

    struct Home {
        folder: TempDir,
    }

    impl Home {
        /// With settings and a saved file, as the old program left them.
        fn new() -> Self {
            let home = Self {
                folder: tempfile::tempdir().expect("a folder"),
            };
            create_dir_all(home.at("share/arabic-terminal/output/1")).expect("a folder");
            create_dir_all(home.at("config/arabic-terminal")).expect("a folder");
            create_dir_all(home.at("run")).expect("a folder");
            write(home.at("share/arabic-terminal/layout.json"), "saved").expect("written");
            write(home.at("config/arabic-terminal/settings.toml"), "mine").expect("written");
            home
        }
        fn at(&self, path: &str) -> PathBuf {
            self.folder.path().join(path)
        }
        fn bring(&self) -> Places {
            bring(
                &self.at("share/seaglass"),
                &self.at("config/seaglass/settings.toml"),
                Some(&self.at("run")),
            )
        }
        fn new_places(&self) -> Places {
            Places {
                data: self.at("share/seaglass"),
                settings_file: self.at("config/seaglass/settings.toml"),
                old_is_open: false,
            }
        }
    }

    #[test]
    fn settings_and_sessions_come_along_once() {
        let home = Home::new();
        assert_eq!(home.bring(), home.new_places());
        let read = |path: &str| read_to_string(home.at(path)).expect("it is there");
        assert_eq!(read("share/seaglass/layout.json"), "saved");
        assert_eq!(read("config/seaglass/settings.toml"), "mine");
        // Nobody runs from before, so nothing stays there.
        assert!(!home.at("share/arabic-terminal").exists());
        assert!(!home.at("config/arabic-terminal").exists());

        write(home.at("share/seaglass/layout.json"), "newer").expect("written");
        assert_eq!(home.bring(), home.new_places());
        assert_eq!(read("share/seaglass/layout.json"), "newer");
    }

    #[test]
    fn nothing_is_written_over() {
        let home = Home::new();
        create_dir_all(home.at("share/seaglass")).expect("a folder");
        create_dir_all(home.at("config/seaglass")).expect("a folder");
        write(home.at("share/seaglass/layout.json"), "new").expect("written");
        assert_eq!(home.bring(), home.new_places());
        let read = |path: &str| read_to_string(home.at(path)).expect("it is there");
        assert_eq!(read("share/seaglass/layout.json"), "new");
        assert_eq!(read("share/arabic-terminal/layout.json"), "saved");
        assert_eq!(read("config/arabic-terminal/settings.toml"), "mine");
    }

    #[test]
    fn a_new_person_has_nothing_to_bring() {
        let home = Home {
            folder: tempfile::tempdir().expect("a folder"),
        };
        assert_eq!(home.bring(), home.new_places());
        assert!(!home.at("share").exists());
    }

    #[test]
    fn while_the_old_program_is_open_everything_stays() {
        let home = Home::new();
        // The store sets aside what it can't read.
        std::fs::remove_file(home.at("share/arabic-terminal/layout.json")).expect("deleted");
        let old = projects::Store::open(&home.at("share/arabic-terminal"), SystemTime::now());
        let places = home.bring();
        assert!(places.old_is_open);
        assert_eq!(places.data, home.at("share/arabic-terminal"));
        let settings = home.at("config/arabic-terminal/settings.toml");
        assert_eq!(places.settings_file, settings);
        assert!(!home.at("share/seaglass").exists() && !home.at("config/seaglass").exists());

        drop(old);
        assert_eq!(home.bring(), home.new_places());
        assert!(home.at("share/seaglass/output/1").exists());
    }

    #[test]
    fn sessions_that_run_are_found_until_the_person_logs_out() {
        let home = Home::new();
        let old_data = home.at("share/arabic-terminal");
        let old = sockets_in(&home.at("run/arabic-terminal"), &old_data);
        create_dir_all(&old).expect("a folder");
        let session = UnixListener::bind(old.join("3")).expect("a socket");
        let places = home.bring();
        let socket = sockets(&home.at("run"), &places.data).join("3");
        let _window = UnixStream::connect(socket).expect("it answers");
        session.accept().expect("it was asked");
        // What its shell reads under the old name is the new file.
        write(places.data.join("told"), "account").expect("written");
        let told = read_to_string(old_data.join("told"));
        assert_eq!(told.expect("it is there"), "account");

        assert_eq!(home.bring(), home.new_places());
        assert!(old_data.exists());
        std::fs::remove_dir_all(home.at("run/arabic-terminal")).expect("deleted");
        assert_eq!(home.bring(), home.new_places());
        assert!(old_data.symlink_metadata().is_err());
        assert!(home.at("share/seaglass/layout.json").exists());
    }
}
