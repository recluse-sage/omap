use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// One direct entry returned by a directory listing.
#[derive(Clone, Debug)]
pub struct FsEntry {
    /// Display name only (no path separators).
    pub name: String,
    /// Full path to the entry.
    pub path: PathBuf,
    pub is_dir: bool,
    /// Directories only: true when the scanner may descend into this directory.
    /// Reparse points, junctions, system metadata directories, etc. should be false.
    pub traversable: bool,
    /// Files only: allocated bytes on disk (0 for directories).
    pub allocated_size: u64,
}

impl FsEntry {
    pub fn file(name: impl Into<String>, path: PathBuf, allocated_size: u64) -> Self {
        Self {
            name: name.into(),
            path,
            is_dir: false,
            traversable: false,
            allocated_size,
        }
    }

    pub fn dir(name: impl Into<String>, path: PathBuf, traversable: bool) -> Self {
        Self {
            name: name.into(),
            path,
            is_dir: true,
            traversable,
            allocated_size: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FsError {
    Cancelled,
    Io(String),
}

/// Filesystem operations the scanner and UI need. Implemented per platform.
pub trait FileSystem: Send + Sync {
    /// Enumerate direct children of `dir`.
    ///
    /// The implementation should:
    /// - Return only direct children (no recursion).
    /// - List regular files with allocated bytes on disk.
    /// - List directories, marking `traversable = false` for reparse points,
    ///   junctions, symlinks, and system metadata directories that must not be descended.
    /// - Check `cancel` periodically and return `FsError::Cancelled` if set.
    fn read_dir(&self, dir: &Path, cancel: &AtomicBool) -> Result<Vec<FsEntry>, FsError>;

    /// List direct regular files for the details table/treemap.
    /// Default implementation filters `read_dir`.
    fn list_files(&self, dir: &Path, cancel: &AtomicBool) -> Result<Vec<FsEntry>, FsError> {
        let mut entries = self.read_dir(dir, cancel)?;
        entries.retain(|entry| !entry.is_dir);
        Ok(entries)
    }

    /// Human label for the scan root node (for example "C:" or "Users").
    fn root_label(&self, root: &Path) -> String {
        if let Some(name) = root.file_name() {
            let text = name.to_string_lossy();
            if !text.is_empty() {
                return text.into_owned();
            }
        }
        root.display().to_string()
    }

    /// True for roots that must never be offered Move to Recycle Bin (drive roots,
    /// Windows directory, Program Files, user profile roots, known folders, etc.).
    fn is_protected_root(&self, _root: &Path) -> bool {
        false
    }
}
