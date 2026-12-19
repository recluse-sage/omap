//! Windows shell integration: default folders, Explorer, Recycle Bin and
//! message boxes.
//!
//! Every function is non-panicking and converts paths/strings to
//! NUL-terminated UTF-16 explicitly. COM is initialized once by app startup
//! (single-threaded apartment); nothing here calls `CoUninitialize`.

use std::ffi::{c_void, OsString};
use std::path::{Path, PathBuf};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileOperation, IFileOpenDialog, IFileOperation, IShellItem, ILCreateFromPathW,
    ILFree, SHCreateItemFromParsingName, SHGetKnownFolderPath, SHOpenFolderAndSelectItems,
    SHParseDisplayName, ShellExecuteW, FOLDERID_Profile, FOFX_RECYCLEONDELETE, FOF_ALLOWUNDO,
    FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_WANTNUKEWARNING, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST,
    FOS_PICKFOLDERS, KF_FLAG_DEFAULT, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_YESNO, SW_SHOWNORMAL,
};

use crate::platform_win::fs_win::strip_long_prefix_str;

/// NUL-terminated UTF-16 buffer for a string.
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Plain, absolute (when possible) path text with any `\\?\` prefix removed,
/// ready for shell APIs that do not understand verbatim paths.
fn plain_path_text(path: &Path) -> String {
    let plain = strip_long_prefix_str(&path.to_string_lossy()).replace('/', "\\");
    if Path::new(&plain).is_absolute() {
        plain
    } else {
        match std::path::absolute(Path::new(&plain)) {
            Ok(absolute) => strip_long_prefix_str(&absolute.to_string_lossy()),
            Err(_) => plain,
        }
    }
}

/// Take ownership of a COM-allocated wide string, copy it, and free it.
fn take_pwstr(ptr: PWSTR) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let text = unsafe { String::from_utf16_lossy(ptr.as_wide()) };
    unsafe { CoTaskMemFree(Some(ptr.0 as *const c_void)) };
    Some(text)
}

fn error_text(err: &windows::core::Error) -> String {
    let raw = err.message();
    let flattened: String = raw
        .chars()
        .map(|c| if c == '\r' || c == '\n' || c == '\0' { ' ' } else { c })
        .collect();
    let trimmed = flattened.trim();
    if trimmed.is_empty() {
        format!("Windows error 0x{:08X}", err.code().0 as u32)
    } else {
        trimmed.to_string()
    }
}

fn recycle_error(path: &Path, context: &str, err: Option<&windows::core::Error>) -> String {
    let detail = match err {
        Some(err) => format!("{context}: {}", error_text(err)),
        None => context.to_string(),
    };
    format!(
        "Could not move \"{}\" to the Recycle Bin ({detail}). The Recycle Bin may be unavailable or disabled on this drive, or the item may be protected (access denied or blocked by Controlled Folder Access).",
        path.display()
    )
}

pub fn home_dir() -> Option<PathBuf> {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        if !profile.is_empty() {
            return Some(PathBuf::from(profile));
        }
    }

    let drive = std::env::var_os("HOMEDRIVE");
    let path = std::env::var_os("HOMEPATH");
    if let (Some(drive), Some(path)) = (drive, path) {
        if !drive.is_empty() && !path.is_empty() {
            let mut combined = OsString::from(drive);
            combined.push(path);
            return Some(PathBuf::from(combined));
        }
    }

    // Last resort: ask the shell for the profile known folder.
    match unsafe { SHGetKnownFolderPath(&FOLDERID_Profile, KF_FLAG_DEFAULT, None) } {
        Ok(ptr) => take_pwstr(ptr)
            .filter(|text| !text.is_empty())
            .map(PathBuf::from),
        Err(_) => None,
    }
}

pub fn system_drive() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("SystemDrive") {
        let text = value.to_string_lossy();
        let trimmed = text.trim().trim_end_matches(['\\', '/']);
        if !trimmed.is_empty() {
            return Some(PathBuf::from(format!("{trimmed}\\")));
        }
    }

    if let Some(drive) = windows_drive() {
        return Some(drive);
    }

    Some(PathBuf::from(r"C:\"))
}

/// Drive prefix (`C:\`) taken from the Windows directory.
fn windows_drive() -> Option<PathBuf> {
    let mut buffer = [0u16; 260];
    let len = unsafe { GetWindowsDirectoryW(Some(&mut buffer[..])) } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    let text = String::from_utf16_lossy(&buffer[..len]);
    let trimmed = text.trim_end_matches(['\\', '/']);
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Some(PathBuf::from(format!("{}\\", &trimmed[..2])));
    }
    None
}

pub fn open_url(hwnd: HWND, url: &str) {
    if url.is_empty() {
        return;
    }
    let verb = wide("open");
    let target = wide(url);
    unsafe {
        let _ = ShellExecuteW(
            Some(hwnd),
            PCWSTR(verb.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn pick_folder(hwnd: HWND, initial: Option<&Path>) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;

        let options = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)
            .ok()?;

        let title = wide("Choose a folder to scan");
        let _ = dialog.SetTitle(PCWSTR(title.as_ptr()));

        if let Some(initial) = initial {
            let initial_text = plain_path_text(initial);
            if Path::new(&initial_text).is_dir() {
                let initial_wide = wide(&initial_text);
                let folder: windows::core::Result<IShellItem> =
                    SHCreateItemFromParsingName(PCWSTR(initial_wide.as_ptr()), None);
                if let Ok(folder) = folder {
                    let _ = dialog.SetFolder(&folder);
                }
            }
        }

        // Cancellation (or any dialog failure) simply yields no selection.
        if dialog.Show(Some(hwnd)).is_err() {
            return None;
        }

        let item = dialog.GetResult().ok()?;
        let display = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        take_pwstr(display)
            .filter(|text| !text.is_empty())
            .map(PathBuf::from)
    }
}

pub fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    let plain = plain_path_text(path);
    let wide_path = wide(&plain);

    unsafe {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        let parsed = SHParseDisplayName(PCWSTR(wide_path.as_ptr()), None, &mut pidl, 0, None);

        if parsed.is_ok() && !pidl.is_null() {
            let result = SHOpenFolderAndSelectItems(pidl, None, 0);
            CoTaskMemFree(Some(pidl as *const c_void));
            return result
                .map_err(|err| format!("Could not open File Explorer: {}", error_text(&err)));
        }

        // Fall back to the simpler PIDL factory for paths the shell parser refused.
        let pidl = ILCreateFromPathW(PCWSTR(wide_path.as_ptr()));
        if pidl.is_null() {
            return Err(format!(
                "Could not open File Explorer: \"{plain}\" was not found or is not accessible."
            ));
        }
        let result = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl as *const ITEMIDLIST));
        result.map_err(|err| format!("Could not open File Explorer: {}", error_text(&err)))
    }
}

pub fn recycle_path(hwnd: HWND, path: &Path) -> Result<(), String> {
    let plain = plain_path_text(path);
    let wide_path = wide(&plain);

    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).map_err(
            |err| {
                recycle_error(
                    Path::new(&plain),
                    "the shell file operation could not be started",
                    Some(&err),
                )
            },
        )?;

        let _ = operation.SetOwnerWindow(hwnd);

        // Recycle instead of deleting permanently; the app already confirmed.
        // FOF_WANTNUKEWARNING makes the shell warn (overriding NOCONFIRMATION)
        // if the item cannot be recycled and would otherwise be permanently
        // deleted, so we never silently destroy data.
        let flags = FOF_ALLOWUNDO
            | FOF_NOCONFIRMATION
            | FOF_NOERRORUI
            | FOF_WANTNUKEWARNING
            | FOFX_RECYCLEONDELETE;
        operation.SetOperationFlags(flags).map_err(|err| {
            recycle_error(
                Path::new(&plain),
                "the delete operation could not be configured",
                Some(&err),
            )
        })?;

        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide_path.as_ptr()), None)
            .map_err(|err| {
                recycle_error(
                    Path::new(&plain),
                    "the item could not be opened",
                    Some(&err),
                )
            })?;

        operation.DeleteItem(&item, None).map_err(|err| {
            recycle_error(
                Path::new(&plain),
                "the item could not be queued for deletion",
                Some(&err),
            )
        })?;

        operation.PerformOperations().map_err(|err| {
            recycle_error(
                Path::new(&plain),
                "Windows reported an error while moving the item to the Recycle Bin",
                Some(&err),
            )
        })?;

        let aborted = operation
            .GetAnyOperationsAborted()
            .map(|flag| flag.as_bool())
            .unwrap_or(false);

        // Release the COM objects before touching the filesystem.
        drop(item);
        drop(operation);

        if aborted {
            return Err(format!(
                "Moving \"{plain}\" to the Recycle Bin was cancelled or did not complete."
            ));
        }

        // IFileOperation can report success even when a single item failed
        // silently under FOF_NOERRORUI; verify the original entry is gone.
        if std::fs::symlink_metadata(Path::new(&plain)).is_ok() {
            return Err(recycle_error(
                Path::new(&plain),
                "Windows did not remove the item",
                None,
            ));
        }

        Ok(())
    }
}

pub fn confirm(hwnd: HWND, title: &str, text: &str) -> bool {
    let title_wide = wide(title);
    let text_wide = wide(text);
    let result = unsafe {
        MessageBoxW(
            Some(hwnd),
            PCWSTR(text_wide.as_ptr()),
            PCWSTR(title_wide.as_ptr()),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    result == IDYES
}

pub fn error_box(hwnd: HWND, title: &str, text: &str) {
    let title_wide = wide(title);
    let text_wide = wide(text);
    unsafe {
        let _ = MessageBoxW(
            Some(hwnd),
            PCWSTR(text_wide.as_ptr()),
            PCWSTR(title_wide.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}
