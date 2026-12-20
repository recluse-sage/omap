# Changelog

All notable changes to Omap are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Conventional Commits](https://www.conventionalcommits.org/).

## [1.0.0] - 2026-12-20

### Added

- Omap for Windows (Rust and Win32): portable x64 and ARM64 builds with the native folder tree, sortable details list, and colour-coded treemap, background scan with Stop, Reveal in Explorer, Move to Recycle Bin with confirmation, and a heart Support button plus F1 shortcut. Light and dark appearance follows Windows, with Per-Monitor V2 DPI awareness.
- Folder navigation on macOS and Windows: Back, Forward and Up toolbar buttons with folder history, plus keyboard shortcuts (`Cmd+[`, `Cmd+]`, `Cmd+Up` on macOS; `Alt+Left`, `Alt+Right`, `Alt+Up` on Windows).
- Horizontal percentage bars in the selectable list's `% of Parent` column for folders and files, on both macOS and Windows.
- Per-user Windows MSI installers for x64 and ARM64 (WiX Toolset 5): no admin prompt, installs to `%LOCALAPPDATA%\Programs\Omap` with a Start Menu shortcut, `LICENSE.txt`, and an Apps & Features entry. CI builds both MSIs with SHA-256 checksums and smoke-tests the x64 install and uninstall.
- Cross-platform download page with an OS-aware download button for macOS, Windows x64, and Windows ARM64. Windows leads with the MSI installer and offers the portable ZIP as an alternative.
- Cookieless aggregate site analytics in the Omap Cloudflare Worker and D1: page views, daily unique visits via a 48-hour keyed hash, and official downloads, exposed at a bearer-protected `/api/stats/omap` endpoint for the Oasis studio dashboard.
- Five Windows storage guides under `/blog`.
- Ten macOS storage guides under `/blog`, plus a `/blog` index. Covers where Mac storage goes, finding large files, free DaisyDisk alternatives, caches, System Data, memory cleaners, small SSDs, the Library folder, and treemaps. Each guide has a download call to action and Article plus BreadcrumbList structured data.
- `tools/build_blog.py` generates the guide pages and `site/public/sitemap.xml` from HTML fragments in `tools/blog/`.
- Native AppKit disk usage viewer for macOS: source-list folder tree, sortable details table (`Name`, `Size`, `% of Parent`, `Items`), and a squarified colour-coded treemap in one window.
- Background scanning on an 8-worker I/O pool with atomic live progress, cooperative **Stop**, Rescan, and folder selection via Open panel, **Home Folder**, drag and drop, or `open -a Omap.app <folder>`.
- **Reveal in Finder** (Cmd+Return) and **Move to Trash** (Cmd+Delete) with a confirmation sheet; sizes and counts update immediately and the item stays in the Trash.
- Accurate accounting: allocated bytes (`st_blocks` times 512), decimal Finder-style units, hidden files included, symlinks never followed, volumes not crossed, hard links counted once, unreadable folders reported.
- Privacy-first scanning: Photos libraries, Contacts, Calendars, Reminders, Notes, Mail, Messages, Safari, iCloud Drive, app sandbox containers, and Apple private group containers are skipped automatically so macOS never shows privacy permission prompts during normal scans. Picking one of those folders explicitly as the scan root is allowed, and macOS may ask for access only then.
- Universal macOS build: Intel `x86_64` for macOS 10.11 El Capitan and Apple silicon `arm64` for macOS 11 Big Sur and later; Dark Mode on 10.14+.
- Generated app icon, native toolbar icons, welcome screen, status bar, and About panel.
- Direct DMG download (`Omap-1.0.0.dmg`, 984 KB) with an app bundle and Applications shortcut inside.
- Self-test target covering scanner rollups, hard-link de-duplication, symlink skipping, protected paths, explicit protected-root scanning, size/count formatters, and treemap layout invariants.
- Landing page for `omap.selimabdulsalam.com` served by a Cloudflare Worker: direct DMG download, FAQ, concise boilerplate Privacy Policy and Terms of Use, robots.txt, sitemap.xml, security headers, Open Graph image, and SoftwareApplication/FAQPage structured data.
- Donation modal priced in US dollars ($2 to $500, quick picks $2, $5, $10, $25) with plain wording. Clicking a download opens the "Enjoying Omap?" prompt as the download starts; Support buttons open the form directly.
- Paystack integration accepts USD donations for Omap and keeps the existing Naira flow for `selimabdulsalam.com` working. If native USD is not enabled on the merchant account yet, it falls back to a Naira charge at the current exchange rate and tells the donor the converted amount. No payment secrets are stored in this repository.
- Documentation: README covering platforms, features, privacy, repository layout, and build steps; MIT License.

### Changed

- Website copy updated across the landing page and guides for macOS and Windows, with SEO refinements to the ten macOS storage guides.
- Landing page refreshed with a flatter editorial layout: left-aligned hero with the real app screenshot, hairline section rules, monospace labels, plain copy, a flat support panel, and links to the guides. Removed decorative glows, gradient headline text, centred section headings, and pill navigation.
- "Star on GitHub" links and an IndexNow key file for Bing indexing.
- Sitemap now lists the home page, guides index, all guides, privacy, and terms.

### Known limitations

- Ad-hoc signed only (not notarized), so macOS shows the standard unidentified-developer warning on first launch; right-click and choose Open.
- The `arm64` slice is compiled and linked here but was only exercised on an Intel Mac.
- Scanning Home may still trigger macOS's standard Files-and-Folders prompt for `Desktop`, `Documents`, or `Downloads`, since those contain the files you asked to measure.
- Paystack USD charges depend on multi-currency being enabled for the merchant account. Until then, Omap donations fall back to a Naira charge for the converted amount.
- The Windows builds and MSIs are unsigned: there is no code signing yet, so SmartScreen may warn on first launch. Real Windows visual and shell QA is still in progress. ARM64 builds and the ARM64 MSI are compiled and packaged in CI but were not run on ARM64 hardware here. No winget, Chocolatey, or Scoop package yet.
- Windows counts hard links per name and does not include an NTFS MFT scan in this release.

[1.0.0]: https://github.com/recluse-sage/omap/releases/tag/v1.0.0
