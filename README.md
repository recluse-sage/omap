# Omap

**See where your disk space went.** Omap is a tiny native disk usage viewer for macOS and Windows: a folder tree, a sortable list, and a colour-coded treemap in one fast window. No Electron, no web view, no account.

![Omap on macOS](site/public/screenshot.png)

*Omap on macOS. The Windows app has the same core features.*

## Platforms

| Platform | Requirements | Downloads |
| --- | --- | --- |
| macOS | 10.11 El Capitan or later, Intel or Apple silicon | `Omap-1.0.0.dmg` (978 KB) or `Omap-1.0.0-universal.zip` |
| Windows x64 | Windows 10 or Windows 11 | `Omap-1.0.0-windows-x64.zip` (portable `Omap.exe`) |
| Windows ARM64 | Windows 11 on ARM | `Omap-1.0.0-windows-arm64.zip` (portable `Omap.exe`) |

The macOS build is universal and ad-hoc signed, not notarized. The Windows builds are unsigned and new, and there is no Windows installer yet: unzip `Omap.exe` and run it from any folder.

## Features

- Folder tree, sortable details list (name, size, percent of parent, items), and a colour-coded treemap in one window.
- Background scanning with live progress and a working **Stop** button.
- **Reveal in Finder** on macOS and **Reveal in Explorer** on Windows.
- **Move to Trash** on macOS and **Move to Recycle Bin** on Windows, with a confirmation first.
- Light and dark appearance follows the system. No ads, no telemetry, no accounts.
- Native and small: Objective-C and AppKit on macOS, Rust and Win32 on Windows. No third-party runtime dependencies.

## Download and install

Get the latest builds from [omap.selimabdulsalam.com/download](https://omap.selimabdulsalam.com/download) or the [Releases](https://github.com/recluse-sage/omap/releases) page.

**macOS:** open the DMG and drag `Omap.app` into Applications. On first launch, right-click `Omap.app` and choose **Open**, then **Open** again. Or clear the quarantine flag:

```sh
xattr -dr com.apple.quarantine /Applications/Omap.app
```

**Windows:** unzip the archive for your PC and run `Omap.exe`. SmartScreen may warn about an unrecognized app: choose **More info**, then **Run anyway**.

## Privacy

Omap has no analytics, no telemetry, no accounts, and no ads, and it does not upload your file names or sizes anywhere. Scans stay on your machine. On macOS, a normal scan skips Photos, Contacts, Mail, Messages, Safari, iCloud Drive, and other apps' private data so macOS does not ask for permission; choosing one of those folders explicitly scans it. On Windows, a normal user scan skips folders Windows denies access to. See the [privacy page](site/public/privacy.html) for details.

## Repository layout

- `src/`, `Resources/`, `tests/` - macOS app and self-tests.
- `windows/` - Windows app (Rust and Win32). See [windows/README.md](windows/README.md) for its build, behavior, and current limitations.
- `tools/` - icon, social image, and website build scripts.
- `site/` - website and download page for omap.selimabdulsalam.com.

## Build and test

macOS, with Xcode Command Line Tools:

```sh
make test      # scanner and treemap self-tests
make build     # build/Omap.app, universal and ad-hoc signed
make dmg       # dist/Omap-1.0.0.dmg
make release   # tests, DMG, universal ZIP, and SHA-256 files in dist/
```

Rebuild the site pages and sitemap with `python3 tools/build_blog.py` (see [tools/build_blog.py](tools/build_blog.py)).

Windows, with Rust stable:

```sh
cd windows
cargo test
cargo build --release    # windows/target/release/Omap.exe
```

CI runs the core tests and packages Windows x64 and ARM64 release archives with [`.github/workflows/windows.yml`](.github/workflows/windows.yml).

## License

[MIT](LICENSE), copyright 2026 recluse-sage.
