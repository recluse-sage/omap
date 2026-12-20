# Omap 1.0.0

Omap shows you where your disk space went. One tiny native window holds a folder tree, a sortable list, and a colour-coded treemap. Version 1.0.0 is available for macOS and, for the first time, Windows.

## Downloads

| Platform | Files | Requirements |
| --- | --- | --- |
| macOS | `Omap-1.0.0.dmg`, `Omap-1.0.0-universal.zip` | macOS 10.11 or later, Intel or Apple silicon |
| Windows x64 | `Omap-1.0.0-windows-x64.msi`, `Omap-1.0.0-windows-x64.zip` | Windows 10 or Windows 11 |
| Windows ARM64 | `Omap-1.0.0-windows-arm64.msi`, `Omap-1.0.0-windows-arm64.zip` | Windows 11 on ARM |

The Windows ZIPs contain `Omap.exe` at the top level. The Windows MSIs install Omap for the current Windows account, with no admin prompt: `Omap.exe` and `LICENSE.txt` go under `%LOCALAPPDATA%\Programs\Omap`, with a Start Menu shortcut and an Apps & Features entry. The macOS universal ZIP contains `Omap.app`. Every download has a matching `.sha256` file in `sha256sum` format (`<hash>  <filename>`).

## First launch

- **macOS:** the app is ad-hoc signed, not notarized. Right-click `Omap.app` and choose **Open**, then **Open** again.
- **Windows:** the builds and MSIs are new and unsigned, so SmartScreen or Windows may warn about an unrecognized app. For the MSI, choose **More info**, then **Run anyway**, and follow the installer. For the portable ZIP, unzip `Omap.exe` and run it from any folder.

## Features

- Folder tree, sortable details list (Name, Size, % of Parent with a visual bar, Items), and a colour-coded treemap in one window.
- Back, Forward and Up navigation buttons in the toolbar (Alt+Left, Alt+Right, Alt+Up), plus the same history on macOS.
- Background scan with live progress and a working Stop button.
- Reveal in Finder on macOS and Reveal in Explorer on Windows.
- Move to Trash on macOS and Move to Recycle Bin on Windows, with a confirmation first.
- Light and dark appearance follows the system. Per-Monitor V2 DPI aware on Windows.
- Tiny and native: Objective-C and AppKit on macOS, Rust and Win32 on Windows. No Electron, no web view, no runtime to install, no account.
- Free and open source under the MIT License.

## Notes

The Windows app is a new native port. Feedback and bug reports are welcome on GitHub.

## Links

- Download page: https://omap.selimabdulsalam.com/download
- Source and issues: https://github.com/recluse-sage/omap
