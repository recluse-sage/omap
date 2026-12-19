//! Windows filesystem backend for Omap.
//!
//! Uses wide Win32 APIs throughout so long paths and non-ASCII names work
//! without lossy round-trips. Paths handed back to core (and used for display)
//! are plain `C:\...` paths; the `\\?\` long-path prefix is only applied at
//! the Win32 call boundary.

use std::collections::HashMap;
use std::ffi::{c_void, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    GetLastError, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, ERROR_PATH_NOT_FOUND, HANDLE,
    WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    FindClose, FindFirstFileExW, FindExInfoBasic, FindExSearchNameMatch, FindNextFileW,
    GetCompressedFileSizeW, GetDiskFreeSpaceW, FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE, FIND_FIRST_EX_LARGE_FETCH,
    INVALID_FILE_SIZE, WIN32_FIND_DATAW,
};

use crate::core::fs::{FileSystem, FsEntry, FsError};

/// Fallback cluster size when the volume geometry cannot be queried.
const DEFAULT_CLUSTER_SIZE: u32 = 4096;

/// Directory names that are never descended into (matched case-insensitively).
const SKIPPED_DIR_NAMES: [&str; 3] = ["System Volume Information", "$WinREAgent", "Config.Msi"];

/// Sub-paths directly under a drive root that must never be offered for recycling.
const PROTECTED_DRIVE_CHILDREN: [&str; 7] = [
    "\\windows",
    "\\program files",
    "\\program files (x86)",
    "\\programdata",
    "\\users",
    "\\$recycle.bin",
    "\\system volume information",
];

/// Well-known folder names directly under a user profile that are protected.
const PROTECTED_PROFILE_CHILDREN: [&str; 6] = [
    "desktop",
    "documents",
    "downloads",
    "pictures",
    "music",
    "videos",
];

/// Windows filesystem backend. Owned by the platform-services lane.
pub struct WinFs;

impl WinFs {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WinFs {
    fn default() -> Self {
        Self::new()
    }
}

impl FileSystem for WinFs {
    fn read_dir(&self, dir: &Path, cancel: &AtomicBool) -> Result<Vec<FsEntry>, FsError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(FsError::Cancelled);
        }

        let pattern = search_pattern(dir);
        let mut data = WIN32_FIND_DATAW::default();
        let first = unsafe {
            FindFirstFileExW(
                PCWSTR(pattern.as_ptr()),
                FindExInfoBasic,
                &mut data as *mut WIN32_FIND_DATAW as *mut c_void,
                FindExSearchNameMatch,
                None,
                FIND_FIRST_EX_LARGE_FETCH,
            )
        };
        let handle = match first {
            Ok(handle) => FindHandle(handle),
            Err(err) => {
                let code = WIN32_ERROR::from_error(&err).map(|c| c.0).unwrap_or(0);
                // An empty directory reports FILE_NOT_FOUND (no entries match).
                if code == ERROR_FILE_NOT_FOUND.0 || code == ERROR_NO_MORE_FILES.0 {
                    return Ok(Vec::new());
                }
                // A directory that vanished (or a missing path) is reported as
                // an empty listing so a scan keeps going; if the directory is
                // actually there, surface the real failure below.
                if code == ERROR_PATH_NOT_FOUND.0 && !dir.is_dir() {
                    return Ok(Vec::new());
                }
                return Err(io_error(dir, &err));
            }
        };

        let base = strip_long_prefix_path(dir);
        let cluster_size = cluster_size_for(&base);
        let mut entries = Vec::new();
        let mut visited: usize = 0;

        loop {
            let name = wide_z_to_string(&data.cFileName);
            if name != "." && name != ".." {
                let attrs = data.dwFileAttributes;
                let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                let entry_path = base.join(&name);
                if is_dir {
                    let is_reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
                    let traversable = !is_reparse && !is_skipped_dir_name(&name);
                    entries.push(FsEntry::dir(name, entry_path, traversable));
                } else {
                    let logical_size =
                        (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow);
                    let allocated =
                        allocated_size_for_file(&entry_path, attrs, logical_size, cluster_size);
                    entries.push(FsEntry::file(name, entry_path, allocated));
                }
            }

            visited += 1;
            if visited % 256 == 0 && cancel.load(Ordering::Relaxed) {
                return Err(FsError::Cancelled);
            }

            if let Err(err) = unsafe { FindNextFileW(handle.0, &mut data) } {
                let code = WIN32_ERROR::from_error(&err).map(|c| c.0).unwrap_or(0);
                if code == ERROR_NO_MORE_FILES.0 {
                    break;
                }
                return Err(io_error(dir, &err));
            }
        }

        Ok(entries)
    }

    fn root_label(&self, root: &Path) -> String {
        root_label_for(root)
    }

    fn is_protected_root(&self, root: &Path) -> bool {
        let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);
        is_protected_root_with_profile(root, profile.as_deref())
    }
}

/// RAII guard that always closes the `FindFirstFileExW` handle.
struct FindHandle(HANDLE);

impl Drop for FindHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = FindClose(self.0);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Path helpers
// ---------------------------------------------------------------------------

/// Convert any path to a NUL-terminated wide string for Win32 file APIs.
/// Absolute `C:\...` becomes `\\?\C:\...`, UNC `\\server\share` becomes
/// `\\?\UNC\server\share`; already-prefixed `\\?\` / `\\.\` paths pass through.
fn wide_long_path(path: &Path) -> Vec<u16> {
    let raw: Vec<u16> = path.as_os_str().encode_wide().collect();
    let mut out = long_path_units(&raw);
    out.push(0);
    out
}

fn long_path_units(raw: &[u16]) -> Vec<u16> {
    const BACKSLASH: u16 = b'\\' as u16;
    const SLASH: u16 = b'/' as u16;
    const QUESTION: u16 = b'?' as u16;
    const DOT: u16 = b'.' as u16;
    const COLON: u16 = b':' as u16;

    // Win32 disables separator normalisation for verbatim/device paths, so
    // make every separator a backslash on a private copy first.
    let normalized: Vec<u16> = raw
        .iter()
        .map(|&unit| if unit == SLASH { BACKSLASH } else { unit })
        .collect();

    // Already `\\?\...` or `\\.\...`: keep verbatim.
    if normalized.len() >= 4
        && normalized[0] == BACKSLASH
        && normalized[1] == BACKSLASH
        && (normalized[2] == QUESTION || normalized[2] == DOT)
        && normalized[3] == BACKSLASH
    {
        return normalized;
    }

    // UNC: `\\server\share...` -> `\\?\UNC\server\share...`
    if normalized.len() >= 2 && normalized[0] == BACKSLASH && normalized[1] == BACKSLASH {
        let mut out = Vec::with_capacity(normalized.len() + 6);
        out.extend_from_slice(&[BACKSLASH, BACKSLASH, QUESTION, BACKSLASH]);
        out.extend("UNC\\".encode_utf16());
        out.extend_from_slice(&normalized[2..]);
        return out;
    }

    // Drive-absolute: `C:\...` -> `\\?\C:\...`
    if normalized.len() >= 3 && normalized[1] == COLON && normalized[2] == BACKSLASH {
        let mut out = Vec::with_capacity(normalized.len() + 4);
        out.extend_from_slice(&[BACKSLASH, BACKSLASH, QUESTION, BACKSLASH]);
        out.extend_from_slice(&normalized);
        return out;
    }

    normalized
}

/// Build the `dir\*` search pattern for `FindFirstFileExW`.
fn search_pattern(dir: &Path) -> Vec<u16> {
    let mut pattern = wide_long_path(dir);
    pattern.pop(); // drop the trailing NUL
    if pattern.last().copied() != Some(b'\\' as u16) {
        pattern.push(b'\\' as u16);
    }
    pattern.push(b'*' as u16);
    pattern.push(0);
    pattern
}

/// Remove a `\\?\` (or `\\?\UNC\`) prefix so the path can be shown/joined as a
/// plain path. Non-prefixed strings are returned unchanged.
pub(crate) fn strip_long_prefix_str(input: &str) -> String {
    if input.len() >= 8
        && input.is_char_boundary(8)
        && input[..8].eq_ignore_ascii_case(r"\\?\UNC\")
    {
        return format!(r"\\{}", &input[8..]);
    }
    if input.len() >= 4 && input.is_char_boundary(4) {
        let head = &input[..4];
        if head == r"\\?\" || head == r"\\.\" {
            return input[4..].to_string();
        }
    }
    input.to_string()
}

fn strip_long_prefix_units(raw: &[u16]) -> Vec<u16> {
    const BACKSLASH: u16 = b'\\' as u16;
    const QUESTION: u16 = b'?' as u16;
    const DOT: u16 = b'.' as u16;
    if raw.len() >= 4
        && raw[0] == BACKSLASH
        && raw[1] == BACKSLASH
        && (raw[2] == QUESTION || raw[2] == DOT)
        && raw[3] == BACKSLASH
    {
        let rest = &raw[4..];
        let is_unc = raw[2] == QUESTION
            && rest.len() >= 4
            && (rest[0] == b'U' as u16 || rest[0] == b'u' as u16)
            && (rest[1] == b'N' as u16 || rest[1] == b'n' as u16)
            && (rest[2] == b'C' as u16 || rest[2] == b'c' as u16)
            && rest[3] == BACKSLASH;
        if is_unc {
            let mut out = Vec::with_capacity(rest.len());
            out.push(BACKSLASH);
            out.push(BACKSLASH);
            out.extend_from_slice(&rest[4..]);
            return out;
        }
        return rest.to_vec();
    }
    raw.to_vec()
}

fn strip_long_prefix_path(path: &Path) -> PathBuf {
    let raw: Vec<u16> = path.as_os_str().encode_wide().collect();
    let stripped = strip_long_prefix_units(&raw);
    PathBuf::from(OsString::from_wide(&stripped))
}

fn wide_z_to_string(units: &[u16]) -> String {
    let len = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..len])
}

// ---------------------------------------------------------------------------
// Directory listing details
// ---------------------------------------------------------------------------

fn is_skipped_dir_name(name: &str) -> bool {
    SKIPPED_DIR_NAMES
        .iter()
        .any(|skip| name.eq_ignore_ascii_case(skip))
}

fn is_cloud_placeholder(attrs: u32) -> bool {
    attrs
        & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0
            | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
            | FILE_ATTRIBUTE_OFFLINE.0)
        != 0
}

/// Bytes a file occupies on disk.
///
/// Hard-link deduplication is intentionally deferred for v1: each directory
/// entry is charged its full allocated size even when several names share one
/// underlying file record.
fn allocated_size_for_file(
    entry_path: &Path,
    attrs: u32,
    logical_size: u64,
    cluster_size: u32,
) -> u64 {
    // Cloud placeholders: report zero local bytes and never open the file
    // (opening could trigger a download / hydration).
    if is_cloud_placeholder(attrs) {
        return 0;
    }

    // An empty file (including an empty compressed/sparse/reparse file) has no
    // allocated bytes.
    if logical_size == 0 {
        return 0;
    }

    // File reparse points (symlinks etc.): use the link's own metadata size,
    // rounded up; never query or open the target.
    if attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return round_up_to_cluster(logical_size, cluster_size);
    }

    // Compressed / sparse files: ask NTFS for the real on-disk allocation.
    if attrs & (FILE_ATTRIBUTE_COMPRESSED.0 | FILE_ATTRIBUTE_SPARSE_FILE.0) != 0 {
        let long = wide_long_path(entry_path);
        let mut high: u32 = 0;
        let low =
            unsafe { GetCompressedFileSizeW(PCWSTR(long.as_ptr()), Some(&mut high as *mut u32)) };
        let last = unsafe { GetLastError() };
        if low != INVALID_FILE_SIZE || last.0 == 0 {
            return (u64::from(high) << 32) | u64::from(low);
        }
        // Query failed (permissions, unusual filesystem): fall through to
        // rounding the logical size.
    }

    round_up_to_cluster(logical_size, cluster_size)
}

fn round_up_to_cluster(size: u64, cluster_size: u32) -> u64 {
    if size == 0 {
        return 0;
    }
    let cluster = u64::from(cluster_size.max(1));
    match size.checked_add(cluster - 1) {
        Some(rounded) => (rounded / cluster).saturating_mul(cluster),
        None => size,
    }
}

fn cluster_cache() -> &'static Mutex<HashMap<String, u32>> {
    static CACHE: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Cached cluster size for the volume that contains `entry_path`.
fn cluster_size_for(entry_path: &Path) -> u32 {
    let Some(root_key) = volume_root_key(&entry_path.to_string_lossy()) else {
        return DEFAULT_CLUSTER_SIZE;
    };
    let cache = cluster_cache();
    {
        let map = cache.lock().unwrap_or_else(|poison| poison.into_inner());
        if let Some(&size) = map.get(&root_key) {
            return size;
        }
    }
    let size = query_cluster_size(&root_key);
    let mut map = cache.lock().unwrap_or_else(|poison| poison.into_inner());
    map.insert(root_key, size);
    size
}

/// Volume root used as cache key for `GetDiskFreeSpaceW` (`C:\`, `\\server\share\`).
fn volume_root_key(path: &str) -> Option<String> {
    let plain = strip_long_prefix_str(path);
    let normalized = plain.replace('/', "\\");
    let bytes = normalized.as_bytes();

    // Drive path: `C:\...` (or `C:` itself)
    if bytes.len() >= 2
        && bytes[1] == b':'
        && bytes[0].is_ascii_alphabetic()
        && (bytes.len() == 2 || bytes[2] == b'\\')
    {
        let letter = (bytes[0] as char).to_ascii_uppercase();
        return Some(format!("{letter}:\\"));
    }

    // UNC path: `\\server\share\...`
    if let Some(rest) = normalized.strip_prefix(r"\\") {
        let server_end = rest.find('\\')?;
        if server_end == 0 {
            return None;
        }
        let server = &rest[..server_end];
        let after_server = &rest[server_end + 1..];
        let share = match after_server.find('\\') {
            Some(end) => &after_server[..end],
            None => after_server,
        };
        if share.is_empty() {
            return None;
        }
        return Some(format!(r"\\{}\{}\", server, share));
    }

    None
}

fn query_cluster_size(root_key: &str) -> u32 {
    let root: Vec<u16> = root_key.encode_utf16().chain(std::iter::once(0)).collect();
    let mut sectors_per_cluster: u32 = 0;
    let mut bytes_per_sector: u32 = 0;
    let result = unsafe {
        GetDiskFreeSpaceW(
            PCWSTR(root.as_ptr()),
            Some(&mut sectors_per_cluster as *mut u32),
            Some(&mut bytes_per_sector as *mut u32),
            None,
            None,
        )
    };
    if result.is_err() {
        return DEFAULT_CLUSTER_SIZE;
    }
    let cluster = u64::from(sectors_per_cluster).saturating_mul(u64::from(bytes_per_sector));
    if cluster > 0 && cluster <= u64::from(u32::MAX) {
        cluster as u32
    } else {
        DEFAULT_CLUSTER_SIZE
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

fn clean_error_text(message: &str) -> String {
    let flattened: String = message
        .chars()
        .map(|c| if c == '\r' || c == '\n' || c == '\0' { ' ' } else { c })
        .collect();
    let trimmed = flattened.trim();
    if trimmed.is_empty() {
        "Windows reported an error".to_string()
    } else {
        trimmed.to_string()
    }
}

fn io_error(dir: &Path, err: &windows::core::Error) -> FsError {
    let detail = clean_error_text(&err.message());
    let display = strip_long_prefix_str(&dir.to_string_lossy());
    FsError::Io(format!("{detail} ({display})"))
}

// ---------------------------------------------------------------------------
// Root label / protection
// ---------------------------------------------------------------------------

fn root_label_for(root: &Path) -> String {
    let plain = strip_long_prefix_path(root);
    let text = plain.to_string_lossy();
    let normalized = text.replace('/', "\\");
    let trimmed = normalized.trim_end_matches('\\');

    // Drive root: "C:\" (or "C:/", "C:") -> "C:".
    let bytes = trimmed.as_bytes();
    if bytes.len() == 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return trimmed.to_string();
    }

    if let Some(name) = plain.file_name() {
        let label = name.to_string_lossy();
        if !label.is_empty() {
            return label.into_owned();
        }
    }

    // UNC roots and anything else without a file name: keep the trimmed path.
    if trimmed.is_empty() {
        normalized
    } else {
        trimmed.to_string()
    }
}

/// Canonical lowercase, backslash-only form used for protection comparisons.
fn canonical_for_compare(path: &Path) -> Option<String> {
    let plain = strip_long_prefix_str(&path.to_string_lossy());
    let mut text = plain.replace('/', "\\");
    while text.ends_with('\\') {
        text.pop();
    }
    if text.is_empty() {
        return None;
    }
    Some(text.to_lowercase())
}

fn split_drive(canonical: &str) -> Option<(&str, &str)> {
    let bytes = canonical.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'\\'
    {
        Some((&canonical[..2], &canonical[2..]))
    } else {
        None
    }
}

fn is_protected_root_with_profile(root: &Path, profile: Option<&Path>) -> bool {
    let Some(canonical) = canonical_for_compare(root) else {
        return false;
    };

    // Drive roots ("C:\" -> "c:") and bare drive prefixes ("C:").
    let bytes = canonical.as_bytes();
    if bytes.len() == 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return true;
    }

    // Exact protected directories directly under any drive root.
    if let Some((_drive, rest)) = split_drive(&canonical) {
        if PROTECTED_DRIVE_CHILDREN.iter().any(|name| rest == *name) {
            return true;
        }
    }

    // The current user's profile root and known folders themselves (never their contents).
    if let Some(profile) = profile {
        if let Some(profile_canonical) = canonical_for_compare(profile) {
            if canonical == profile_canonical {
                return true;
            }
            if let Some(rest) = canonical
                .strip_prefix(&profile_canonical)
                .and_then(|tail| tail.strip_prefix('\\'))
            {
                if PROTECTED_PROFILE_CHILDREN.iter().any(|name| rest == *name) {
                    return true;
                }
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_path_prefixes_drive_and_unc_paths() {
        let drive: Vec<u16> = r"C:\Users\alice".encode_utf16().collect();
        assert_eq!(
            String::from_utf16(&long_path_units(&drive)).unwrap(),
            r"\\?\C:\Users\alice"
        );

        let unc: Vec<u16> = r"\\server\share\dir".encode_utf16().collect();
        assert_eq!(
            String::from_utf16(&long_path_units(&unc)).unwrap(),
            r"\\?\UNC\server\share\dir"
        );

        let already: Vec<u16> = r"\\?\C:\Windows".encode_utf16().collect();
        assert_eq!(long_path_units(&already), already);
    }

    #[test]
    fn strips_long_prefix_for_display() {
        assert_eq!(strip_long_prefix_str(r"\\?\C:\Windows"), r"C:\Windows");
        assert_eq!(
            strip_long_prefix_str(r"\\?\UNC\server\share\dir"),
            r"\\server\share\dir"
        );
        assert_eq!(strip_long_prefix_str(r"C:\Windows"), r"C:\Windows");
    }

    #[test]
    fn rounds_sizes_up_to_cluster() {
        assert_eq!(round_up_to_cluster(0, 4096), 0);
        assert_eq!(round_up_to_cluster(1, 4096), 4096);
        assert_eq!(round_up_to_cluster(4096, 4096), 4096);
        assert_eq!(round_up_to_cluster(4097, 4096), 8192);
    }

    #[test]
    fn volume_root_keys() {
        assert_eq!(volume_root_key(r"\\?\C:\Users\x").as_deref(), Some(r"C:\"));
        assert_eq!(volume_root_key(r"D:/data").as_deref(), Some(r"D:\"));
        assert_eq!(
            volume_root_key(r"\\?\UNC\srv\share\deep\path").as_deref(),
            Some(r"\\srv\share\")
        );
        assert_eq!(volume_root_key(r"C:").as_deref(), Some(r"C:\"));
    }

    #[test]
    fn root_labels() {
        assert_eq!(root_label_for(Path::new(r"C:\")), "C:");
        assert_eq!(root_label_for(Path::new(r"\\?\C:\")), "C:");
        assert_eq!(root_label_for(Path::new(r"C:\Users")), "Users");
        assert_eq!(root_label_for(Path::new(r"\\server\share")), r"\\server\share");
    }

    #[test]
    fn protects_roots_and_known_folders() {
        let profile = Path::new(r"C:\Users\alice");
        let check = |p: &str| is_protected_root_with_profile(Path::new(p), Some(profile));

        assert!(check(r"C:\"));
        assert!(check(r"\\?\C:\"));
        assert!(check(r"C:\Windows"));
        assert!(check(r"c:\windows\"));
        assert!(check(r"d:\Program Files"));
        assert!(check(r"D:\Program Files (x86)"));
        assert!(check(r"E:\ProgramData"));
        assert!(check(r"C:\Users"));
        assert!(check(r"C:\$Recycle.Bin"));
        assert!(check(r"C:\System Volume Information"));
        assert!(check(r"C:\Users\alice"));
        assert!(check(r"C:\Users\Alice\Desktop"));
        assert!(check(r"C:\Users\alice\Documents"));
        assert!(check(r"C:\Users\alice\Downloads"));
        assert!(check(r"C:\Users\alice\Pictures"));
        assert!(check(r"C:\Users\alice\Music"));
        assert!(check(r"C:\Users\alice\Videos"));

        assert!(!check(r"C:\Windows\System32"));
        assert!(!check(r"C:\Users\alice\Documents\project"));
        assert!(!check(r"C:\Users\alice\AppData"));
        assert!(!check(r"C:\Users\bob"));
        assert!(!check(r"C:\Temp"));
    }

    #[test]
    fn skipped_dirs_are_case_insensitive() {
        assert!(is_skipped_dir_name("system volume information"));
        assert!(is_skipped_dir_name("$WinREAgent"));
        assert!(is_skipped_dir_name("config.msi"));
        assert!(!is_skipped_dir_name("Documents"));
    }
}
