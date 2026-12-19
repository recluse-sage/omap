//! Windows theme helpers: system light/dark preference and title bar theming.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, ERROR_SUCCESS};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWINDOWATTRIBUTE, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// True when Windows is configured to use dark mode for apps.
/// Reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
/// value `AppsUseLightTheme` (DWORD); missing/error means light.
pub fn is_dark_mode() -> bool {
    let subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut size = size_of::<u32>() as u32;

    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut c_void),
            Some(&mut size as *mut u32),
        )
    };

    status == ERROR_SUCCESS && data == 0
}

/// Apply dark or light title bar theming to a top-level window.
/// Failures (for example on older Windows builds) are ignored.
pub fn apply_window_theme(hwnd: HWND, dark: bool) {
    let value = BOOL::from(dark);
    let ptr = &value as *const BOOL as *const c_void;
    let size = size_of::<BOOL>() as u32;

    unsafe {
        if DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, ptr, size).is_err() {
            // Windows 10 1809-1903 used attribute 19 before it was renamed to 20.
            let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(19), ptr, size);
        }
    }
}
