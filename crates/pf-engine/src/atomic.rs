//! Crash-safe file writes for backups and exports.
//!
//! The bytes go to a hidden temporary file beside the target, are flushed to the disk, and the file
//! is then renamed over the target, so a crash or a full disk never leaves a truncated file: the
//! target holds either its old bytes or all the new ones. On macOS `File::sync_all` issues
//! `F_FULLFSYNC`, which also empties the drive's write cache. (The approach follows craft-libs'
//! `craft-atomic`.)

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Writes `bytes` to `path` all at once (see the module docs). On an error the target is unchanged
/// and the temporary file is removed.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = temp_path(path)?;
    let written = write_synced(&tmp, bytes).and_then(|()| fs::rename(&tmp, path));
    if let Err(err) = written {
        // Best effort: the temporary file may never have been created.
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    // Best effort: flush the folder so the rename itself survives a power loss. The new file is
    // already in place, so a failure here changes nothing.
    if let Ok(dir) = File::open(folder_of(path)) {
        let _ = dir.sync_all();
    }
    Ok(())
}

/// The folder holding `path` (`.` for a bare file name).
fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

/// `.{name}.{pid}.tmp` beside `path`: hidden, on the same volume (so the rename is atomic), and
/// apart from any other process writing the same file.
fn temp_path(path: &Path) -> io::Result<PathBuf> {
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("not a file path: {}", path.display()),
        )
    })?;
    let tmp = format!(".{}.{}.tmp", name.to_string_lossy(), std::process::id());
    Ok(folder_of(path).join(tmp))
}

/// Creates `path`, writes `bytes` and flushes them to the disk.
fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names in `dir`, sorted.
    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("read the folder")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    /// A new file gets the bytes, and no temporary file is left.
    fn writes_a_new_file() {
        let dir = tempfile::TempDir::new().expect("temp folder");
        let path = dir.path().join("out.md");
        write_atomic(&path, b"hello").expect("write");
        assert_eq!(fs::read(&path).expect("read"), b"hello");
        assert_eq!(names(dir.path()), ["out.md"]);
    }

    #[test]
    /// An existing file is replaced whole.
    fn replaces_an_existing_file() {
        let dir = tempfile::TempDir::new().expect("temp folder");
        let path = dir.path().join("out.md");
        fs::write(&path, b"old and longer").expect("write");
        write_atomic(&path, b"new").expect("write");
        assert_eq!(fs::read(&path).expect("read"), b"new");
        assert_eq!(names(dir.path()), ["out.md"]);
    }

    #[test]
    /// A failed rename (the target is a folder) leaves the target alone and no temporary file.
    fn a_failure_leaves_the_target_and_no_temp_file() {
        let dir = tempfile::TempDir::new().expect("temp folder");
        let path = dir.path().join("taken");
        fs::create_dir(&path).expect("make a folder");
        fs::write(path.join("inside"), b"kept").expect("write");
        assert!(write_atomic(&path, b"new").is_err());
        assert!(path.is_dir(), "the folder is still there");
        assert_eq!(names(dir.path()), ["taken"]);
    }

    #[test]
    /// A missing folder is an error, not a panic.
    fn a_missing_folder_is_an_error() {
        let dir = tempfile::TempDir::new().expect("temp folder");
        let path = dir.path().join("gone").join("out.md");
        assert!(write_atomic(&path, b"x").is_err());
        assert!(names(dir.path()).is_empty());
    }

    #[test]
    /// The temporary file is hidden, beside the target, and named for it.
    fn the_temp_file_is_hidden_beside_the_target() {
        let tmp = temp_path(Path::new("/a/b/out.md")).expect("a path");
        assert_eq!(tmp.parent(), Some(Path::new("/a/b")));
        let name = tmp
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        assert!(
            name.starts_with(".out.md.") && name.ends_with(".tmp"),
            "{name}"
        );
        assert_eq!(folder_of(Path::new("out.md")), Path::new("."));
        assert!(temp_path(Path::new("/")).is_err());
    }
}
