# Omap

**See where your disk space went.** Omap is a tiny native macOS disk usage viewer: a folder tree, a sortable list, and a colour-coded treemap in one fast window. No browser, no Electron, no account.

![Omap main window](site/public/screenshot.png)

- **macOS 10.11 El Capitan or later** — universal binary: Intel `x86_64` (10.11+) and Apple silicon `arm64` (11.0+, Big Sur)
- **Native AppKit** — Objective-C, zero third-party dependencies, no Swift runtime, no web view
- **Lightweight** — 489 KB executable (0.5 MB), 976 KB app bundle, 635 KB download; roughly 40–60 MB RAM while scanning hundreds of thousands of files
- **Free and open source** — MIT License

## Features

- Pick any folder (Open panel, **Home Folder** shortcut, or drag a folder onto the window). You can also launch with a folder: `open -a Omap.app ~/Library/Caches`.
- Background scan with live progress and a working **Stop**.
- **Sidebar folder tree**, a **sortable details table** (`Name`, `Size`, `% of Parent`, `Items`) for folders and direct files, and a **squarified treemap** of the selected folder.
- Click a treemap tile to select its row, double-click to drill into a folder (or reveal a file). Hover for the full path and size.
- **Reveal in Finder** (⌘↩) and **Move to Trash** (⌘⌫) with a confirmation sheet. Sizes and counts update immediately, and the item stays recoverable in the Trash.
- **No privacy permission prompts.** Omap never asks for Photos, Contacts, Calendars, Reminders, Notes, Mail, Messages, Safari, iCloud Drive or other apps' data. It simply skips those protected locations, so macOS never has to ask. See [Privacy](#privacy).
- Apple design: system fonts and colours, source-list sidebar, native toolbar and icons, generated app icon, Dark Mode on 10.14+, live resize.

## Requirements

| macOS | Version name | Omap slice |
| --- | --- | --- |
| 10.11 | OS X El Capitan | Intel (`x86_64`), minimum |
| 10.12 – 10.15 | Sierra, High Sierra, Mojave, Catalina | Intel (`x86_64`) |
| 11+ | macOS Big Sur and later | Intel + Apple silicon (`arm64`, minimum 11.0) |

Built for 10.11+: only APIs available on El Capitan are used. The arm64 slice is compiled for 11.0 (the first Apple silicon macOS). The app is ad-hoc signed; it is not notarized.

## Install

1. Download `Omap-1.0.0-universal.zip` from the [Releases](https://github.com/recluse-sage/omap/releases) page.
2. Unzip and drag `Omap.app` into Applications (or run it from anywhere).
3. First launch on another Mac: because the build is not notarized, right-click `Omap.app` → **Open** → **Open**. You can also clear the quarantine flag:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Omap.app
   ```

## Usage

- Launch Omap, then choose **Choose Folder…**, **Home Folder**, or drop a folder onto the window.
- Or scan a folder straight away: `open -a Omap.app ~/Downloads`.

| Action | How |
| --- | --- |
| Scan a folder | ⌘O, toolbar folder icon, or drop a folder on the window |
| Rescan | ⌘R |
| Stop scanning | ⌘. |
| Reveal selection in Finder | ⌘↩, or double-click a file |
| Move selection to the Trash | ⌘⌫, or right-click → **Move to Trash…** |
| Drill into a folder | Double-click it in the list, treemap, or expand it in the sidebar |
| Sort the list | Click a column header (`Name`, `Size`, `% of Parent`, `Items`) |

### How sizes are counted

- Sizes are **allocated bytes** (`st_blocks × 512`), matching the space a file really occupies on disk and Finder's totals.
- Units are decimal, like Finder: 1 GB = 1,000,000,000 bytes.
- Hidden files are included. Symlinks are never followed. Other volumes are not crossed. Hard links are counted once.
- Folders are kept in memory during a scan; the files inside the selected folder are read on demand. That keeps memory low even for a million-file home folder.
- Unreadable folders are skipped and counted in the status bar.

## Privacy

Omap has no network code, no analytics, no accounts, and no ads. To stay completely free of macOS privacy prompts, it never enters these locations (or any folder whose name matches the rules below), and hides them from results:

- `~/Library/Calendars`, `Contacts`, `Reminders`, `Messages`, `Mail`, `Safari`, `Photos`, `Mobile Documents` (iCloud Drive)
- `~/Library/Containers`, `~/Library/Daemon Containers` (other apps' sandbox data)
- `~/Library/Application Support/AddressBook`, `AddressBookSources`, `CallHistoryDB`
- `*.photoslibrary`, `*.photolibrary`, `*.migratedphotolibrary`
- any `group.com.apple.*` container

Choosing one of those folders directly shows a short explanation instead of scanning it. If you scan Home (or another folder that contains `Desktop`, `Documents` or `Downloads`), macOS may still show its standard Files-and-Folders prompt for those folders — that is enforced by macOS for any app and cannot be skipped without hiding the files.

The only links that open a browser are the Help menu items (**Omap Website**, **Support Omap…**), and only when you click them.

## Built on

- **Language and UI:** Objective-C with **AppKit** (programmatic UI — no XIB/storyboard, no SwiftUI, no Swift runtime, no web view, no third-party packages).
- **Scanning:** libc `opendir`/`readdir`/`lstat` on a fixed pool of 8 background worker blocks. `lstat()` on a full path is used instead of `fstatat(dirfd, …)` because it is dramatically faster on large APFS directories. Directories-only tree in memory; files read on demand.
- **Background work:** GCD concurrent queue + `NSCondition` worker pool, atomic progress counters, cooperative cancellation.
- **Treemap:** squarified layout implemented in ~70 lines of C/Objective-C, drawn with `NSBezierPath` and system colours; native tooltips via `NSToolTipOwner`.
- **Toolchain:** `clang` from Xcode Command Line Tools, SDK 13.1, deployed to `x86_64-apple-macosx10.11` and `arm64-apple-macosx11.0`, merged with `lipo`, ad-hoc signed with `codesign`.
- **Measured:** scanning `~/Library/Caches` (388,423 files, 6,592 folders, 9.45 GB) took 35.9 s and settled at ~48 MB RSS on a 2015 15-inch MacBook Pro.

### Project layout

```text
src/
  main.m                App delegate, About panel, menu bar
  DMScanner.{h,m}       Worker-pool scanner, directory-only tree, privacy rules, formatters
  DMWindow.{h,m}        Window, toolbar, sidebar, table, selection sync, Trash flow
  DMTreemapView.{h,m}   Squarified layout + drawing, tooltips, click/double-click
  DMWidgets.{h,m}       Cell view, welcome view, status bar, folder drop target
Resources/
  Info.plist            Bundle metadata (LSMinimumSystemVersion 10.11)
  AppIcon.icns          Generated app icon
tools/
  make-icon.swift       Draws the icon (vector → .iconset → iconutil)
tests/
  selftest.m            Scanner rollups, hard links, symlinks, privacy rules, formatters, squarify checks
site/                   Landing page Worker + static assets (omap.selimabdulsalam.com)
Makefile                build / run / test / icon / release / clean
```

## Build from source

Requirements: macOS with Xcode Command Line Tools (`clang`, `xcrun`, `lipo`, `codesign`, `iconutil`, `sips`).

```sh
make test      # build & run the self-test (scanner + treemap checks)
make build     # universal build/Omap.app (Intel 10.11 + arm64 11.0), ad-hoc signed
make run       # build and open the app
make release   # build + test + dist/Omap-1.0.0-universal.zip and .sha256
make icon      # regenerate Resources/AppIcon.icns from tools/make-icon.swift
make clean     # remove build/ and dist/
```

Verify the slices and minimum system versions:

```sh
lipo -info build/Omap.app/Contents/MacOS/Omap
otool -l -arch x86_64 build/Omap.app/Contents/MacOS/Omap | grep -A3 LC_VERSION_MIN_MACOSX
otool -l -arch arm64  build/Omap.app/Contents/MacOS/Omap | grep -A3 LC_BUILD_VERSION
```

## Landing page and donations

The landing page at **https://omap.selimabdulsalam.com** lives in [`site/`](site/):

- `site/public/` — static single-page site (`index.html`, favicon, touch icon, real app screenshot), no frameworks, no external fonts, no analytics.
- `site/worker.js` + `site/wrangler.jsonc` — Cloudflare Worker `omap` on the personal profile. It serves the static assets and proxies `/api/coffee/*` to the existing `apex-contact.oasishub.workers.dev` Worker (same account), which runs the Berry Blast Paystack flow for `selimabdulsalam.com`.
- **No payment secrets live in this repository.** Paystack keys remain encrypted Cloudflare Worker secrets on `apex-contact`; the repo only references the public API endpoint through the same-origin proxy.
- A soft **donation popup** appears once per browser session after a short delay (Objective-See style). Explicit **Support** buttons and `#support` open the checkout directly. The modal validates the amount (₦100–₦100,000) and email, lazy-loads Paystack's inline script only when someone actually donates, starts a Paystack transaction through the Worker, verifies it, and confirms the Berry Blast.

Deploy the site (needs Wrangler v4 with the `personal` OAuth profile):

```sh
cd site
wrangler deploy --profile personal
```

## Releasing

This repo follows [Conventional Commits](https://www.conventionalcommits.org/) and [Keep a Changelog](https://keepachangelog.com/).

1. `make release`
2. `git tag vX.Y.Z && git push --follow-tags`
3. Create a GitHub Release for the tag and attach `dist/Omap-X.Y.Z-universal.zip` plus `dist/Omap-X.Y.Z-universal.zip.sha256`; paste the matching `CHANGELOG.md` section as notes.

## License

[MIT](LICENSE) © 2026 recluse-sage.
