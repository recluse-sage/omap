# Omap for Windows

A tiny native Windows disk space analyzer: a folder tree, a sortable details list, and a colour-coded treemap in one window. Rust and Win32 only. No Electron, no web view, no runtime to install.

This is the native Windows port of [Omap](../../README.md) for macOS. It is a separate implementation built for Windows 10 and Windows 11 (x64 and ARM64).

## Status

Version 1.0.0. Windows x64 and ARM64 portable builds and per-user MSI installers ship in release v1.0.0. The x64 MSI install and uninstall are smoke-tested in CI. Real Windows visual and shell QA and code signing are still pending.

## Features

- Pick a folder, scan Home, scan Local Disk (C:), or drag a folder onto the window.
- Background scan with live file/byte progress and a working Stop button.
- Sidebar folder tree with sizes and lazy expansion.
- Folder history: Back, Forward and Up toolbar buttons, wired to `Alt+Left`, `Alt+Right` and `Alt+Up`.
- Sortable table of direct folders and files: **Name**, **Size**, **% of Parent** (with a horizontal percentage bar, accent for folders), **Items**. Click a column header to sort; ties fall back to name ascending.
- Squarified treemap of the selected folder: up to 48 tiles plus a "smaller items" aggregate; click a tile to select its row, double-click to open a folder or reveal a file.
- **Reveal in Explorer** (`Ctrl+Enter`) and **Move to Recycle Bin** (`Delete`) with confirmation. After a successful recycle, the in-memory sizes update without a rescan. Drive roots, system folders, the user profile root, and known folders themselves are protected from the Recycle action.
- Light and dark appearance follows Windows. Per-Monitor V2 DPI aware.
- **Support Omap**: the heart button in the top-right corner (shown on every screen) or `F1` opens Support Omap at `omap.selimabdulsalam.com/#support` in your default browser.
- Keyboard shortcuts: `Alt+Left` back, `Alt+Right` forward, `Alt+Up` up a folder, `F1` support Omap, `Ctrl+O` choose folder, `F5` / `Ctrl+R` rescan, `Esc` stop, `Ctrl+Enter` reveal, `Delete` recycle, `Tab` switch sidebar/table focus, arrows/Home/End/PageUp/PageDown navigate, `Enter` opens a folder.
- Single portable executable with no installer or runtime requirements. The Windows x64 and ARM64 MSIs install the same executable for the current account, with no admin prompt, plus a Start Menu shortcut and an Apps & Features entry.

## Requirements

- Windows 10 (version 1809 or later), 64-bit, or Windows 11, x64.
- Windows 11 on ARM (ARM64). The x64 build also runs under Windows emulation on ARM.
- No runtime or redistributable. The only DLLs loaded are Windows components.

## Build

All commands run from this `windows/` directory.

```sh
cargo test
cargo build --release
```

The executable is `target/release/Omap.exe` (Windows). For a static-CRT release build, the repository's `.cargo/config.toml` sets `+crt-static` for `x86_64-pc-windows-msvc`.

Cross-compiling from macOS/Linux:

```sh
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
cargo xwin build --release --target x86_64-pc-windows-msvc
```

The output is `target/x86_64-pc-windows-msvc/release/Omap.exe`. The GitHub Actions workflow `.github/workflows/windows.yml` runs the tests, builds both x64 and ARM64 release executables, creates the portable ZIPs and per-user MSI installers with WiX Toolset 5.0.2, generates SHA-256 files, and smoke-tests the x64 MSI install and uninstall.

The MSI source is in `installer/Omap.wxs`. It installs under `%LOCALAPPDATA%\Programs\Omap` for the current user and does not require admin rights.

## How sizes are counted

- Sizes are allocated bytes on disk: ordinary files are rounded up to the volume's cluster size. Compressed and sparse files use `GetCompressedFileSizeW`.
- Cloud placeholders (OneDrive Files On-Demand and similar) report 0 local bytes and are never opened or hydrated.
- Directory symlinks, junctions, mount points, and other directory reparse points are not traversed. `System Volume Information`, `$WinREAgent`, and `Config.Msi` are skipped.
- Hidden files are included. Unreadable folders are counted as errors and skipped.
- Hard-link deduplication is deferred for this first release: each hard-linked name is charged its allocated size. This can overstate folders such as `C:\Windows\WinSxS`.
- A fast NTFS MFT scan (which needs administrator rights) is intentionally not part of v1.

There is no Windows equivalent of the macOS privacy prompt list. A normal user-level Win32 scan does not trigger consent dialogs; access-denied folders are simply skipped.

## Layout

- `src/core/` - platform-independent Rust: directory tree and parallel scanner engine, squarified treemap layout, table row building and sorting, formatters, and 49 unit tests.
- `src/platform_win/` - Windows backend: wide-API filesystem scanner (`fs_win.rs`), shell integration (`shell.rs`: folder picker, Reveal in Explorer, Recycle Bin via `IFileOperation`, open URL, message boxes), system theme/title bar (`theme.rs`), window and controller (`app.rs`), and GDI layout/painting (`paint.rs`).
- `assets/omap.ico` - embedded application icon.

## Recycle Bin safety

`Move to Recycle Bin` uses `IFileOperation` with `FOF_ALLOWUNDO` and `FOFX_RECYCLEONDELETE`; it never falls back to permanent deletion. Omap asks for confirmation first. If the Recycle Bin is unavailable, the item is too large for it, or Windows blocks the change through ACLs or Controlled Folder Access, Omap reports the error and leaves the file in place.

## Known limitations

- Real Windows visual and shell QA is still pending. The x64 MSI install and uninstall are smoke-tested in CI; ARM64 builds and the ARM64 MSI are built in CI but were not run on ARM64 hardware here.
- The Support heart / `F1` hands the URL to the shell's default browser; if Windows has no default browser or handler configured, nothing opens.
- Hard links are counted per name; optional NTFS MFT scanning is not included.
- Scrollbars are visual indicators only; use the mouse wheel, keyboard, or selection to scroll.
- The executables, ZIPs, and MSIs are unsigned, so SmartScreen may warn until a signed release is published.
- No winget, Chocolatey, or Scoop package yet.

## License

MIT. Omap is free and open source.
