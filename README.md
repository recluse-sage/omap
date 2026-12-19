# Omap

**See where your disk space went.** Omap is a tiny native macOS disk usage viewer: a folder tree, a sortable list, and a colour-coded treemap in one fast window. No browser, no Electron, no account.

![Omap main window](site/public/screenshot.png)

- **macOS 10.11 El Capitan or later**: universal binary for Intel `x86_64` (10.11+) and Apple silicon `arm64` (11.0+, Big Sur)
- **Native AppKit**: Objective-C, zero third-party dependencies, no Swift runtime, no web view
- **Lightweight**: 489 KB executable (0.5 MB), 976 KB app bundle, 978 KB DMG; roughly 40 to 60 MB RAM while scanning hundreds of thousands of files
- **Free and open source**: MIT License

## Features

- Pick any folder (Open panel, **Home Folder** shortcut, or drag a folder onto the window). You can also launch with a folder: `open -a Omap.app ~/Library/Caches`.
- Background scan with live progress and a working **Stop**.
- **Sidebar folder tree**, a **sortable details table** (`Name`, `Size`, `% of Parent`, `Items`) for folders and direct files, and a **squarified treemap** of the selected folder.
- Click a treemap tile to select its row, double-click to drill into a folder (or reveal a file). Hover for the full path and size.
- **Reveal in Finder** (Cmd+Return) and **Move to Trash** (Cmd+Delete) with a confirmation sheet. Sizes and counts update immediately, and the item stays recoverable in the Trash.
- **No surprise permission prompts.** A normal scan skips Photos, Contacts, Calendars, Reminders, Notes, Mail, Messages, Safari, iCloud Drive, and other apps' private folders, so macOS never has to ask. If you deliberately pick one of those folders yourself, Omap will scan it and macOS may ask for access at that point. See [Privacy](#privacy).
- Apple design: system fonts and colours, source-list sidebar, native toolbar and icons, generated app icon, Dark Mode on 10.14+, live resize.

## Requirements

| macOS | Version name | Omap slice |
| --- | --- | --- |
| 10.11 | OS X El Capitan | Intel (`x86_64`), minimum |
| 10.12 to 10.15 | Sierra, High Sierra, Mojave, Catalina | Intel (`x86_64`) |
| 11+ | macOS Big Sur and later | Intel + Apple silicon (`arm64`, minimum 11.0) |

Built for 10.11+: only APIs available on El Capitan are used. The arm64 slice is compiled for 11.0 (the first Apple silicon macOS). The app is ad-hoc signed; it is not notarized.

## Install

1. Download the DMG from [omap.selimabdulsalam.com](https://omap.selimabdulsalam.com/) or `Omap-1.0.0.dmg` from the [Releases](https://github.com/recluse-sage/omap/releases) page.
2. Open the disk image and drag `Omap.app` into Applications.
3. First launch on another Mac: because the build is not notarized, right-click `Omap.app` and choose **Open**, then **Open** again. You can also clear the quarantine flag:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Omap.app
   ```

## Usage

- Launch Omap, then choose **Choose Folder...**, **Home Folder**, or drop a folder onto the window.
- Or scan a folder straight away: `open -a Omap.app ~/Downloads`.

| Action | How |
| --- | --- |
| Scan a folder | Cmd+O, toolbar folder icon, or drop a folder on the window |
| Rescan | Cmd+R |
| Stop scanning | Cmd+. |
| Reveal selection in Finder | Cmd+Return, or double-click a file |
| Move selection to the Trash | Cmd+Delete, or right-click then **Move to Trash...** |
| Drill into a folder | Double-click it in the list, treemap, or expand it in the sidebar |
| Sort the list | Click a column header (`Name`, `Size`, `% of Parent`, `Items`) |

### How sizes are counted

- Sizes are **allocated bytes** (`st_blocks` times 512), matching the space a file really occupies on disk and Finder's totals.
- Units are decimal, like Finder: 1 GB = 1,000,000,000 bytes.
- Hidden files are included. Symlinks are never followed. Other volumes are not crossed. Hard links are counted once.
- Folders are kept in memory during a scan; the files inside the selected folder are read on demand. That keeps memory low even for a million-file home folder.
- Unreadable folders are skipped and counted in the status bar.

## Privacy

Omap has no network code, no analytics, no accounts, and no ads. To stay completely free of macOS privacy prompts during normal use, it never enters these locations (or any folder whose name matches the rules below), and hides them from results:

- `~/Library/Calendars`, `Contacts`, `Reminders`, `Messages`, `Mail`, `Safari`, `Photos`, `Mobile Documents` (iCloud Drive)
- `~/Library/Containers`, `~/Library/Daemon Containers` (other apps' sandbox data)
- `~/Library/Application Support/AddressBook`, `AddressBookSources`, `CallHistoryDB`
- `*.photoslibrary`, `*.photolibrary`, `*.migratedphotolibrary`
- any `group.com.apple.*` container

If you explicitly choose one of those folders as the folder to scan, Omap treats that as your call and scans it; macOS may ask for permission at that point. If you scan Home (or another folder that contains `Desktop`, `Documents`, or `Downloads`), macOS may also show its standard Files-and-Folders prompt for those folders, which is enforced by macOS unless Full Disk Access is granted.

The only links that open a browser are the Help menu items (**Omap Website**, **Support Omap...**), and only when you click them.

## Built on

- **Language and UI:** Objective-C with **AppKit** (programmatic UI, no XIB or storyboard, no SwiftUI, no Swift runtime, no web view, no third-party packages).
- **Scanning:** libc `opendir`, `readdir`, and `lstat` on a fixed pool of 8 background worker blocks. `lstat()` on a full path is used instead of `fstatat(dirfd, ...)` because it is dramatically faster on large APFS directories. Directories-only tree in memory; files are read on demand.
- **Background work:** GCD concurrent queue plus an `NSCondition` worker pool, atomic progress counters, cooperative cancellation.
- **Treemap:** squarified layout implemented in about 70 lines of C and Objective-C, drawn with `NSBezierPath` and system colours; native tooltips via `NSToolTipOwner`.
- **Toolchain:** `clang` from Xcode Command Line Tools, SDK 13.1, deployed to `x86_64-apple-macosx10.11` and `arm64-apple-macosx11.0`, merged with `lipo`, ad-hoc signed with `codesign`.
- **Measured:** scanning `~/Library/Caches` (388,423 files, 6,592 folders, 9.45 GB) took 35.9 s and settled at about 48 MB RSS on a 2015 15-inch MacBook Pro.

### Project layout

```text
src/
  main.m                App delegate, About panel, menu bar
  DMScanner.{h,m}       Worker-pool scanner, directory-only tree, privacy rules, formatters
  DMWindow.{h,m}        Window, toolbar, sidebar, table, selection sync, Trash flow
  DMTreemapView.{h,m}   Squarified layout and drawing, tooltips, click and double-click
  DMWidgets.{h,m}       Cell view, welcome view, status bar, folder drop target
Resources/
  Info.plist            Bundle metadata (LSMinimumSystemVersion 10.11)
  AppIcon.icns          Generated app icon
tools/
  make-icon.swift       Draws the icon (vector to .iconset, then iconutil)
  make-og.swift         Draws the 1200x630 social preview image (og.jpg)
  build_blog.py         Builds the guide pages, blog index, and sitemap.xml from tools/blog/*.html
  blog/                 HTML body fragments for the ten guides
tests/
  selftest.m            Scanner rollups, hard links, symlinks, privacy rules, formatters, squarify checks
site/                   Landing page, guides, legal pages, and Cloudflare Worker config
  public/               index.html, blog.html, blog/*.html, blog.css, privacy.html, terms.html, legal.css, robots.txt, sitemap.xml, _headers, icons, screenshot, og.jpg, Omap DMG
  worker.js             Static assets plus /api/coffee/* proxy
  wrangler.jsonc        Worker name, assets, and custom domain
Makefile                build / run / test / icon / dmg / release / clean
```

## Build from source

Requirements: macOS with Xcode Command Line Tools (`clang`, `xcrun`, `lipo`, `codesign`, `hdiutil`, `iconutil`, `sips`).

```sh
make test      # build and run the self-test (scanner and treemap checks)
make build     # universal build/Omap.app (Intel 10.11 + arm64 11.0), ad-hoc signed
make dmg       # dist/Omap-1.0.0.dmg plus a copy in site/public for the download button
make run       # build and open the app
make release   # build, test, DMG, zip, and SHA-256 files in dist/
make icon      # regenerate Resources/AppIcon.icns from tools/make-icon.swift
make clean     # remove build/ and dist/

python3 tools/build_blog.py   # rebuild site/public/blog/*.html, blog.html, and sitemap.xml
```

Verify the slices and minimum system versions:

```sh
lipo -info build/Omap.app/Contents/MacOS/Omap
otool -l -arch x86_64 build/Omap.app/Contents/MacOS/Omap | grep -A3 LC_VERSION_MIN_MACOSX
otool -l -arch arm64  build/Omap.app/Contents/MacOS/Omap | grep -A3 LC_BUILD_VERSION
```

## Landing page, guides, SEO, and donations

The landing page at **https://omap.selimabdulsalam.com** lives in [`site/`](site/):

- `site/public/` is a static site (`index.html`, `privacy.html`, `terms.html`, `legal.css`, icons, real app screenshot, and the `Omap-1.0.0.dmg` download). No frameworks, no external fonts, no analytics.
- The landing page uses a flat, editorial layout: a left-aligned hero with the real app screenshot, hairline rules instead of card grids, monospace labels, and plain copy.
- Ten guides live under `/blog`, built from HTML fragments in `tools/blog/` by `python3 tools/build_blog.py`. The script also generates the `/blog` index and `site/public/sitemap.xml` with 14 URLs. Each guide has Article and BreadcrumbList JSON-LD, a canonical URL, and a download call to action. Topic coverage includes where Mac storage goes, finding large files, free DaisyDisk alternatives, caches, System Data, small SSDs, the Library folder, and treemaps.
- SEO is in place: descriptive title and meta description, canonical URLs, Open Graph and Twitter cards with a dedicated 1200x630 `og.jpg`, `SoftwareApplication` and `FAQPage` JSON-LD, an on-page FAQ, `robots.txt`, `sitemap.xml`, semantic headings, image dimensions and alt text, and security headers via `_headers`.
- The **Download for macOS** button serves the DMG directly, so the download starts right away. When a download starts, the page opens a small "Enjoying Omap?" donation prompt (once per click). The Support links open the donation form directly.
- Donations are optional and priced in **US dollars** ($2 minimum, $500 maximum, quick picks $2, $5, $10, $25). The form asks for an amount and an email address, then opens Paystack checkout.
- `site/worker.js` serves the static assets and proxies `/api/coffee/*` to the existing `apex-contact.oasishub.workers.dev` Worker on the same Cloudflare account (personal profile). That Worker holds the Paystack keys as encrypted Cloudflare secrets; **no payment secrets live in this repository**.
- The `apex-contact` Worker now accepts both the original Naira checkout flow for `selimabdulsalam.com` and USD donations for Omap. If Paystack rejects a native USD charge for the merchant account, the Worker automatically converts the USD amount to Naira at the current exchange rate through `open.er-api.com` and opens a Naira checkout instead, and the page tells the donor the Naira amount before checkout. Once USD is enabled on the Paystack account, the same form charges in USD with no frontend change.

Deploy the site (needs Wrangler v4 with the `personal` OAuth profile):

```sh
cd site
wrangler deploy --profile personal
```

## Releasing

This repo follows [Conventional Commits](https://www.conventionalcommits.org/) and [Keep a Changelog](https://keepachangelog.com/).

1. `make release`
2. `git tag vX.Y.Z && git push --follow-tags`
3. Create a GitHub Release for the tag and attach `dist/Omap-X.Y.Z.dmg`, `dist/Omap-X.Y.Z-universal.zip`, and both `.sha256` files; paste the matching `CHANGELOG.md` section as notes.

## License

[MIT](LICENSE) Copyright (c) 2026 recluse-sage.
