<div align="center">
  <img src="docs/readme/hero.jpg" alt="Omap: see where your disk space went" width="100%">
  <h1>Omap</h1>
  <p><b>See where your disk space went.</b><br>
  A tiny native disk usage viewer for macOS and Windows. Folder tree, sortable list and colour-coded treemap in one fast window.</p>
  <p>
    <a href="https://omap.selimabdulsalam.com/download"><img src="https://img.shields.io/badge/Download-free-31C65B?style=for-the-badge&labelColor=1B1B1F" alt="Download Omap"></a>
    <a href="https://github.com/recluse-sage/omap/releases"><img src="https://img.shields.io/badge/Releases-macOS%20%2B%20Windows-2F7CF6?style=for-the-badge&labelColor=1B1B1F" alt="Omap releases"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-EF2D6E?style=for-the-badge&labelColor=1B1B1F" alt="MIT licence"></a>
  </p>
  <p><sub>About 1 MB on macOS. No Electron. No web view. No account.</sub></p>
</div>

## The short version

Your drive fills up quietly. Omap shows you where it went without making you open five folders or install a second operating system inside your operating system.

Pick a folder, your Home folder or Local Disk (C:). Omap scans in the background, then shows the same data in three ways that actually help:

- **Folder tree** on the left, so you can walk down into the thing that is actually large.
- **Sortable list** of names, sizes, share of parent and item counts.
- **Colour-coded treemap** at the bottom, where the biggest blocks are the biggest problems.

![Omap on macOS](site/public/screenshot.png)

*Omap on macOS. The Windows app has the same core features.*

## Download

| Platform | Needs | Get it |
| :-- | :-- | :-- |
| macOS | 10.11 El Capitan or later, Intel or Apple silicon | `Omap-1.0.0.dmg` (978 KB) or `Omap-1.0.0-universal.zip` |
| Windows x64 | Windows 10 or Windows 11 | `Omap-1.0.0-windows-x64.zip`, with a portable `Omap.exe` inside |
| Windows ARM64 | Windows 11 on ARM | `Omap-1.0.0-windows-arm64.zip`, with a portable `Omap.exe` inside |

Grab them from [omap.selimabdulsalam.com/download](https://omap.selimabdulsalam.com/download) or the [Releases](https://github.com/recluse-sage/omap/releases) page.

**On macOS:** open the DMG and drag `Omap.app` into Applications. The build is ad-hoc signed, not notarized, so the first launch needs a right-click and **Open** (then **Open** again). Or clear the quarantine flag:

```sh
xattr -dr com.apple.quarantine /Applications/Omap.app
```

**On Windows:** unzip the archive for your PC and run `Omap.exe` from anywhere. There is no installer yet. SmartScreen may complain about an unrecognised app; choose **More info**, then **Run anyway**.

## What it does

- Folder tree, sortable details list (name, size, percent of parent, items) and a squarified treemap in one window.
- Background scanning with live progress and a **Stop** button that works.
- **Reveal in Finder** on macOS and **Reveal in Explorer** on Windows.
- **Move to Trash** on macOS and **Move to Recycle Bin** on Windows, with a confirmation first.
- Light and dark appearance follows the system.
- Native and small: Objective-C and AppKit on macOS, Rust and Win32 on Windows. No third-party runtime dependencies.
- No ads, no telemetry, no accounts.

## What it does not do yet

I would rather tell you plainly than have you find out after installing.

- Omap is not a cleaner. It shows what is using space and lets you reveal or trash an item. It does not auto-delete caches or "optimise" anything behind your back.
- The macOS app is not notarized yet, so Gatekeeper will ask nicely the first time.
- The Windows builds are unsigned and new. There is no installer, winget package or code signing yet, and real Windows visual and shell QA is still in progress.
- Windows counts hard links per name and does not scan the NTFS MFT in 1.0.0.

## Privacy

Omap has no analytics, no telemetry, no accounts and no ads. It does not upload file names or sizes anywhere. Scans stay on your machine.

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

CI runs the core tests and packages the Windows x64 and ARM64 release archives with [`.github/workflows/windows.yml`](.github/workflows/windows.yml). The full release history is in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE), copyright 2026 recluse-sage.
