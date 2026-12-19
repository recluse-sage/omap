#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    omap_win::platform_win::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Omap for Windows must be built for a Windows target.");
}
