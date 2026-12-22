<div align="center">
  <img src="docs/readme/hero.jpg" alt="Omap Disk Analyzer: see where your disk space went" width="100%">
  <h1>Omap Disk Analyzer</h1>
  <p><b>See where your disk space went.</b><br>
  Omap Disk Analyzer (also known as OmapDisk) is a tiny native disk usage viewer for macOS and Windows. Folder tree, sortable list and colour-coded treemap in one fast window.</p>
  <p>
    <a href="https://omap.selimabdulsalam.com/download"><img src="https://img.shields.io/badge/Download-free-31C65B?style=for-the-badge&labelColor=1B1B1F" alt="Download Omap Disk Analyzer"></a>
    <a href="https://github.com/recluse-sage/omap/releases"><img src="https://img.shields.io/badge/Releases-macOS%20%2B%20Windows-2F7CF6?style=for-the-badge&labelColor=1B1B1F" alt="Omap Disk Analyzer releases"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-EF2D6E?style=for-the-badge&labelColor=1B1B1F" alt="MIT licence"></a>
  </p>
  <p><sub>About 1 MB on macOS. No Electron. No web view. No account.</sub></p>
</div>

## The short version

Your drive fills up quietly. Omap Disk Analyzer shows you where it went without making you open five folders or install a second operating system inside your operating system. OmapDisk is simply another name for Omap Disk Analyzer, not a separate app or website.

Pick a folder, your Home folder or Local Disk (C:). Omap Disk Analyzer scans in the background, then shows the same data in three ways that actually help:

- **Folder tree** on the left, so you can walk down into the thing that is actually large.
- **Sortable list** of names, sizes, share of parent and item counts.
- **Colour-coded treemap** at the bottom, where the biggest blocks are the biggest problems.

![Omap Disk Analyzer on macOS](site/public/screenshot.png)

*Omap Disk Analyzer on macOS. The Windows app has the same core features.*

## Download

| Platform | Needs | Get it |
| :-- | :-- | :-- |
| macOS | 10.11 El Capitan or later, Intel or Apple silicon | `Omap-1.0.0.dmg` (1.1 MB) or `Omap-1.0.0-universal.zip` (664 KB) |
| Windows x64 | Windows 10 or Windows 11 | `Omap-1.0.0-windows-x64.msi` (635 KB) or `Omap-1.0.0-windows-x64.zip` (330 KB, portable) |
| Windows ARM64 | Windows 11 on ARM | `Omap-1.0.0-windows-arm64.msi` (614 KB) or `Omap-1.0.0-windows-arm64.zip` (314 KB, portable) |

Grab them from [omap.selimabdulsalam.com/download](https://omap.selimabdulsalam.com/download) or the [Releases](https://github.com/recluse-sage/omap/releases) page.

**On macOS:** open the DMG and drag `Omap.app` into Applications. The build is ad-hoc signed, not notarized. On macOS 15 or later, open Omap from Applications; if macOS says it cannot verify the app, click **Done**, open **System Settings > Privacy & Security**, click **Open Anyway** next to Omap, and authenticate. On macOS 14 or earlier, Control-click `Omap.app` in Applications, choose **Open**, then click **Open** again. Or clear the quarantine flag on a copy you trust:

```sh
xattr -dr com.apple.quarantine /Applications/Omap.app
```

**On Windows:** open the MSI for a per-account install with no admin prompt. It puts `Omap.exe` and `LICENSE.txt` in `%LOCALAPPDATA%\Programs\Omap`, adds a Start Menu shortcut, and registers in Apps & Features. Prefer no install? Unzip the matching ZIP and run `Omap.exe` from anywhere. The builds and MSIs are new and unsigned, so SmartScreen may warn about an unrecognised app: choose **More info**, then **Run anyway**.

## What it does

- Folder tree, sortable details list (name, size, percent of parent with a visual bar, items) and a squarified treemap in one window.
- Back, Forward and Up folder navigation in the toolbar (Alt+Left, Alt+Right, Alt+Up on Windows; Cmd+[ , Cmd+] , Cmd+Up on macOS).
- Scanning state in the main window with the selected folder, live file and byte counts, and a working **Stop** button.
- **Reveal in Finder** on macOS and **Reveal in Explorer** on Windows.
- **Move to Trash** on macOS and **Move to Recycle Bin** on Windows, with a confirmation first.
- Light and dark appearance follows the system.
- Native and small: Objective-C and AppKit on macOS, Rust and Win32 on Windows. No third-party runtime dependencies.
- No ads, no telemetry, no accounts.

## Privacy

The Omap Disk Analyzer apps have no analytics, telemetry, accounts or ads. They do not upload file names or sizes anywhere. Scans stay on your machine. The website counts aggregate, cookieless page views and downloads on its server; see the [privacy page](site/public/privacy.html) for how unique daily visits are estimated without storing raw IP addresses.

On macOS, a normal scan skips Photos, Contacts, Mail, Messages, Safari, iCloud Drive and other apps' private data, so macOS does not ask for permission. If you pick one of those folders explicitly as the scan root, macOS may ask only then. On Windows, a normal user scan skips folders Windows denies access to. The [privacy page](site/public/privacy.html) has the longer version.

## Under the hood

- `src/`, `Resources/`, `tests/`: the macOS app and its self-tests.
- `windows/`: the Windows app in Rust and Win32. See [windows/README.md](windows/README.md) for build notes, behaviour and current limits.
- `tools/`: icon, social image and website build scripts.
- `site/`: the site and download page for omap.selimabdulsalam.com.

### Build and test on macOS

You need the Xcode Command Line Tools.

```sh
make test      # scanner and treemap self-tests
make build     # build/Omap.app, universal and ad-hoc signed
make dmg       # dist/Omap-1.0.0.dmg
make release   # tests, DMG, universal ZIP and SHA-256 files in dist/
```

Rebuild the site pages and sitemap with `python3 tools/build_blog.py`. The script and its guide fragments live in [tools/build_blog.py](tools/build_blog.py).

### Build on Windows

You need Rust stable.

```sh
cd windows
cargo test
cargo build --release    # windows/target/release/Omap.exe
```

CI runs the core tests and packages the Windows x64 and ARM64 portable ZIPs and per-user MSI installers with [`.github/workflows/windows.yml`](.github/workflows/windows.yml), along with SHA-256 checksums and an x64 MSI install/uninstall smoke test. The full release history is in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE), copyright 2026 recluse-sage.
