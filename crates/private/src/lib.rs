//! Folders and files that only the person can read.
//!
//! On Linux their marks say so. On Windows they lie in the person's own folders,
//! which nobody else may open, and what is made there is like them.

use std::fs::{DirBuilder, OpenOptions};
use std::path::Path;

/// Makes a folder, with those above it, unless it is there.
///
/// # Errors
///
/// When the system does not allow it.
pub fn folder(folder: &Path) -> std::io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// How a file is opened that is private if it is made.
#[must_use]
pub fn file() -> OpenOptions {
    #[cfg_attr(windows, expect(unused_mut, reason = "Linux marks it"))]
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn nobody_else_can_read_them() {
        let place = std::env::temp_dir().join(format!("private-{}", std::process::id()));
        folder(&place).expect("a folder");
        folder(&place).expect("it is there already");
        let path = place.join("file");
        let mut new = file().write(true).create(true).open(&path).expect("a file");
        new.write_all(b"x").expect("written");
        let mode = |path: &Path| path.metadata().expect("there").permissions().mode() & 0o777;
        assert_eq!((mode(&place), mode(&path)), (0o700, 0o600));
        std::fs::remove_dir_all(&place).expect("gone");
    }
}
