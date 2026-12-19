# Changelog

All notable changes to Omap are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Conventional Commits](https://www.conventionalcommits.org/).

## [1.0.0] - 2026-12-19

### Added

- Native AppKit disk usage viewer for macOS: source-list folder tree, sortable details table (`Name`, `Size`, `% of Parent`, `Items`), and a squarified colour-coded treemap in one window.
- Background scanning on an 8-worker I/O pool with atomic live progress, cooperative **Stop**, Rescan, and folder selection via Open panel, **Home Folder**, drag & drop, or `open -a Omap.app <folder>`.
- **Reveal in Finder** (⌘↩) and **Move to Trash** (⌘⌫) with a confirmation sheet; sizes and counts update immediately and the item stays in the Trash.
- Accurate accounting: allocated bytes (`st_blocks × 512`), decimal Finder-style units, hidden files included, symlinks never followed, volumes not crossed, hard links counted once, unreadable folders reported.
- Privacy-first scanning: Photos libraries, Contacts, Calendars, Reminders, Notes, Mail, Messages, Safari, iCloud Drive, app sandbox containers and Apple private group containers are skipped automatically so macOS never shows privacy permission prompts.
- Universal macOS build: Intel `x86_64` for macOS 10.11 El Capitan and Apple silicon `arm64` for macOS 11 Big Sur and later; Dark Mode on 10.14+.
- Generated app icon, native toolbar icons, welcome screen, status bar and About panel.
- Self-test target covering scanner rollups, hard-link de-duplication, symlink skipping, protected paths, size/count formatters and treemap layout invariants.
- Landing page for `omap.selimabdulsalam.com` served by a Cloudflare Worker, including an Objective-See-style donation popup and a Berry Blast Paystack checkout proxied to the existing `apex-contact` Worker (no payment secrets in this repo).
- Documentation: README covering usage, privacy, architecture, build and release steps; MIT License.

### Known limitations

- Ad-hoc signed only (not notarized), so macOS shows the standard unidentified-developer warning on first launch; right-click → Open.
- The `arm64` slice is compiled and linked here but was only exercised on an Intel Mac.
- Scanning Home may still trigger macOS's standard Files-and-Folders prompt for `Desktop`, `Documents` or `Downloads`, since those contain the files you asked to measure.

[1.0.0]: https://github.com/recluse-sage/omap/releases/tag/v1.0.0
