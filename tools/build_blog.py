#!/usr/bin/env python3
"""Build the Omap guides: article pages, the /blog index, /download, and sitemap.xml.

Article bodies live in tools/blog/<slug>.html as plain HTML fragments.
Run from the repo root: python3 tools/build_blog.py
"""
import datetime
import hashlib
import html
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent
PUBLIC = ROOT / "site" / "public"
BLOG_DIR = PUBLIC / "blog"
SRC_DIR = ROOT / "tools" / "blog"
BASE = "https://omap.selimabdulsalam.com"
DATE_ORIGINAL = "2026-12-19"
DATE_NEW = "2026-12-20"
DATE_UPDATED = "2026-12-22"
AUTHOR = "Selim Abdulsalam"
AUTHOR_URL = "https://selimabdulsalam.com"
REPO_URL = "https://github.com/recluse-sage/omap"
LICENSE_URL = REPO_URL + "/blob/main/LICENSE"
RELEASES_URL = REPO_URL + "/releases"
DMG_NAME = "Omap-1.0.0.dmg"
MAC_ZIP_NAME = "Omap-1.0.0-universal.zip"
WIN_X64_NAME = "Omap-1.0.0-windows-x64.zip"
WIN_ARM64_NAME = "Omap-1.0.0-windows-arm64.zip"
WIN_X64_MSI_NAME = "Omap-1.0.0-windows-x64.msi"
WIN_ARM64_MSI_NAME = "Omap-1.0.0-windows-arm64.msi"
DMG = "/" + DMG_NAME
DOWNLOAD_PATH = "/download"
DOWNLOAD_URL = BASE + DOWNLOAD_PATH
THEME_LIGHT = "#f4f3ef"
THEME_DARK = "#0c0c0e"
OG_ALT = "Omap Disk Analyzer app icon and a treemap window on a dark field with the words: See where your disk space went."
COVER_W = 1400
COVER_H = 840

BLOG_TITLE = "Omap Disk Analyzer Guides | Mac and Windows Storage"
BLOG_DESC = "Practical Mac and Windows storage guides from Omap Disk Analyzer (OmapDisk): find large files, clear caches, understand System Data and reserved storage, and free up space."
DOWNLOAD_TITLE = "Download Omap Disk Analyzer (OmapDisk) for Mac and Windows"
DOWNLOAD_DESC = "Download Omap Disk Analyzer (OmapDisk) 1.0.0 for macOS (Intel and Apple silicon) or Windows (x64 and ARM64), with an MSI installer or portable ZIP. Tiny native disk space analyzer, free and open source."

# Runs before first paint: sets the colour scheme from the stored choice or
# the system preference and keeps the browser chrome colour in step.
THEME_SCRIPT = (
    "(function(){var d=document.documentElement;d.classList.add('js');"
    "var ok=window.CSS&&CSS.supports&&CSS.supports('color','light-dark(#fff, #000)');"
    "if(!ok){d.classList.add('no-light-dark');return;}"
    "var t=null;try{t=localStorage.getItem('omap-theme');}catch(e){}"
    "if(t!=='light'&&t!=='dark'){t=window.matchMedia&&window.matchMedia('(prefers-color-scheme: dark)').matches?'dark':'light';}"
    "d.dataset.theme=t;var m=document.querySelector('meta[name=\"theme-color\"]');"
    "if(m){m.setAttribute('content',t==='dark'?'" + THEME_DARK + "':'" + THEME_LIGHT + "');}})();"
)

POSTS = [
    # --- macOS guides (published 2026-12-19, refreshed for the cross-platform site) ---
    {
        "slug": "mac-storage-full-where-space-went",
        "title": "Mac Storage Full? How to Free Up Space on a Mac | OmapDisk",
        "h1": "Mac storage full? Where your space went and how to free it up",
        "desc": "Mac storage full or startup disk almost full? See where the space went on macOS, what is safe to clear, and how to free up storage space.",
        "tag": "Storage basics",
        "read": "7 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/mac-storage-full-where-space-went.jpg",
        "cover_alt": "Cover illustration: a treemap of proportional blocks sized by disk usage, led by Photo Library at 1.21 GB, Client Work at 650 MB, Design Assets at 357 MB, and Archive at 199 MB.",
    },
    {
        "slug": "how-to-see-whats-taking-up-space-on-mac",
        "title": "How to See What Is Taking Up Space on a Mac | OmapDisk",
        "desc": "See what is taking up space on a Mac: check Storage settings, sort folders in Finder, use Terminal, or scan a folder with a free visual disk map.",
        "tag": "How to",
        "read": "6 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/how-to-see-whats-taking-up-space-on-mac.jpg",
        "cover_alt": "Cover illustration: a sketch of the Omap Disk Analyzer window with its tree sidebar, sortable list, and treemap linked and labelled Tree, List, and Map.",
    },
    {
        "slug": "free-daisydisk-alternatives-mac",
        "title": "Free Mac Disk Space Analyzer and DaisyDisk Alternatives | OmapDisk",
        "h1": "Free Mac disk space analyzers and DaisyDisk alternatives, compared",
        "desc": "Compare free Mac disk space analyzers: Omap Disk Analyzer (OmapDisk), OmniDiskSweeper, GrandPerspective, and Finder, plus WinDirStat and WizTree for Windows.",
        "tag": "Comparison",
        "read": "7 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/free-daisydisk-alternatives-mac.jpg",
        "cover_alt": "Cover illustration: four comparison tiles for Omap Disk Analyzer, OmniDiskSweeper, GrandPerspective, and Finder, with the Omap Disk Analyzer tile highlighted in cobalt.",
        "table_label": "Quick comparison of free Mac disk analyzers",
    },
    {
        "slug": "how-to-find-large-files-on-mac",
        "title": "How to Find Large Files on a Mac Without Guessing | OmapDisk",
        "desc": "Find large files on a Mac with Finder, Terminal, or a free disk map. See the largest files and folders, then check each one before you delete it.",
        "tag": "How to",
        "read": "5 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/how-to-find-large-files-on-mac.jpg",
        "cover_alt": "Cover illustration: file size bars sorted largest first beside a terminal snippet searching for files over 500 MB.",
    },
    {
        "slug": "what-is-other-storage-on-mac",
        "title": "Other or System Data on Mac: What It Is and How to Clear It | OmapDisk",
        "h1": "Other storage or System Data on a Mac: what it is and how to clear it",
        "desc": "What Other storage or System Data means in Mac storage settings, why it grows, and how to clear or reduce it safely without deleting the wrong files.",
        "tag": "Explainer",
        "read": "6 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/what-is-other-storage-on-mac.jpg",
        "cover_alt": "Cover illustration: a storage bar with one segment labelled Other expanded into labelled blocks for Caches, Logs, Backups, and App Support.",
    },
    {
        "slug": "is-it-safe-to-delete-caches-on-mac",
        "title": "Is It Safe to Clear Cache on a Mac? What You Can Delete | OmapDisk",
        "h1": "Is it safe to clear cache on a Mac? What you can safely delete",
        "desc": "Which Mac caches are safe to clear, how to clear user caches on a MacBook Air or Pro, and which files to leave alone in ~/Library/Caches.",
        "tag": "Cleanup",
        "read": "6 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/is-it-safe-to-delete-caches-on-mac.jpg",
        "cover_alt": "Cover illustration: a stack of folders under ~/Library/Caches split into what is safe to clear and what to keep.",
    },
    {
        "slug": "mac-memory-cleaner-vs-disk-space",
        "title": "Mac Memory Cleaner Apps Won't Fix a Full Disk | OmapDisk",
        "desc": "RAM and disk space are different. Why freeing memory will not create storage, how to tell a full disk from low memory, and what to check when a Mac feels slow.",
        "tag": "Explainer",
        "read": "5 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/mac-memory-cleaner-vs-disk-space.jpg",
        "cover_alt": "Cover illustration: two separate panels labelled RAM and Disk, showing that memory and storage are different resources.",
    },
    {
        "slug": "free-space-on-small-ssd-mac",
        "title": "How to Free Up Space on a MacBook Air or Pro (128 or 256 GB) | OmapDisk",
        "h1": "How to free up space on a 128 GB or 256 GB MacBook Air or Pro",
        "desc": "A practical routine for 128 GB and 256 GB MacBook Air and MacBook Pro models: find the hogs, clear safe files, move media off, and keep free space.",
        "tag": "Routine",
        "read": "7 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/free-space-on-small-ssd-mac.jpg",
        "cover_alt": "Cover illustration: drive capacity bars for 128 GB and 256 GB Macs with a clearly marked block of free space kept aside.",
    },
    {
        "slug": "what-is-taking-up-space-in-library-folder-mac",
        "title": "Mac Library Folder Taking Up Space? What to Keep and Delete | OmapDisk",
        "desc": "A tour of the hidden ~/Library folder on a Mac: which folders get big, which caches and app data are safe to clear, and which to leave alone.",
        "tag": "Explainer",
        "read": "6 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/what-is-taking-up-space-in-library-folder-mac.jpg",
        "cover_alt": "Cover illustration: a folder tree of the hidden ~/Library folder branching into Caches, Application Support, Containers, Group Containers, and Logs, with size bars.",
    },
    {
        "slug": "visual-disk-usage-treemap-mac",
        "title": "Disk Usage Treemap on Mac: How to Read a Disk Space Map | OmapDisk",
        "h1": "Disk usage treemap on a Mac: how to read a disk space map",
        "desc": "What a disk usage treemap shows on a Mac, how to read the blocks, and how a visual disk map helps you find large folders before you delete anything.",
        "tag": "How to",
        "read": "5 min read",
        "date": DATE_ORIGINAL,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/visual-disk-usage-treemap-mac.jpg",
        "cover_alt": "Cover illustration: a close-up treemap with one selected block outlined and linked to its row, with the note that area equals disk usage.",
    },
    # --- Windows guides (published 2026-12-20) ---
    {
        "slug": "c-drive-full-windows-11",
        "title": "C Drive Full on Windows 11? See What Is Using Space | OmapDisk",
        "h1": "C drive full on Windows 11: what is taking up space and how to fix it",
        "desc": "Find out what is filling the C drive on Windows 11, what is safe to remove, and how to free space with Storage, Disk Cleanup, and Storage Sense.",
        "tag": "Windows",
        "read": "7 min read",
        "date": DATE_NEW,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/c-drive-full-windows-11.jpg",
        "cover_alt": "Cover illustration: a full C: drive diagram with System and reserved, apps, and personal folder blocks, and a folder tree finding the biggest space users.",
    },
    {
        "slug": "free-up-disk-space-windows-11-safely",
        "title": "How to Free Up Disk Space on Windows 11 Safely | OmapDisk",
        "h1": "How to free up disk space on Windows 11 safely",
        "desc": "Free up disk space on Windows 11 without deleting the wrong files. Safe steps with Storage, Cleanup recommendations, Storage Sense, Disk Cleanup, and OneDrive.",
        "tag": "Windows",
        "read": "7 min read",
        "date": DATE_NEW,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/free-up-disk-space-windows-11-safely.jpg",
        "cover_alt": "Cover illustration: a Windows 11 storage checklist showing temporary files, apps, Downloads, and OneDrive blocks being cleared safely.",
    },
    {
        "slug": "what-is-taking-up-space-on-my-pc-windows",
        "title": "What Is Taking Up Space on My PC? How to See It on Windows | OmapDisk",
        "h1": "What is taking up space on my PC? How to see it on Windows 11 and 10",
        "desc": "See what is taking up space on your PC in Windows 11 and 10. Use Storage settings, File Explorer, and a folder-size map to find large files and folders.",
        "tag": "Windows",
        "read": "6 min read",
        "date": DATE_NEW,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/what-is-taking-up-space-on-my-pc-windows.jpg",
        "cover_alt": "Cover illustration: a Windows PC folder map with large blocks for Windows, apps, games, and media, shown as a tree, list, and treemap.",
    },
    {
        "slug": "system-reserved-storage-windows-11",
        "title": "System and Reserved Storage on Windows 11: What It Is | OmapDisk",
        "h1": "System and reserved storage on Windows 11: what it is and how to reduce it",
        "desc": "Learn what System & reserved storage means on Windows 11, what is safe to reduce, and which system files you should never delete.",
        "tag": "Windows",
        "read": "6 min read",
        "date": DATE_NEW,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/system-reserved-storage-windows-11.jpg",
        "cover_alt": "Cover illustration: a layered System and reserved storage stack showing Windows, reserved space, update files, and restore points, with a lock.",
    },
    {
        "slug": "disk-cleanup-vs-storage-sense-windows-11",
        "title": "Disk Cleanup vs Storage Sense on Windows 11 | OmapDisk",
        "h1": "Disk Cleanup vs Storage Sense on Windows 11: what each clears and what it misses",
        "desc": "Disk Cleanup vs Storage Sense on Windows 11: what each tool removes, when to use Clean up system files, and what both tools miss.",
        "tag": "Windows",
        "read": "6 min read",
        "date": DATE_NEW,
        "modified": DATE_UPDATED,
        "cover": "/images/blog/disk-cleanup-vs-storage-sense-windows-11.jpg",
        "cover_alt": "Cover illustration: a side-by-side comparison of Disk Cleanup as a manual tool and Storage Sense as an automatic tool on Windows 11.",
        "table_label": "Disk Cleanup and Storage Sense compared",
    },
]

SPRITE = """<svg class="sprite" xmlns="http://www.w3.org/2000/svg" aria-hidden="true" focusable="false">
  <symbol id="i-home" viewBox="0 0 24 24"><path d="M3.5 11.2 12 4l8.5 7.2"/><path d="M5.8 9.6v9.4a1 1 0 0 0 1 1h3.4v-5.6h3.6V20h3.4a1 1 0 0 0 1-1V9.6"/></symbol>
  <symbol id="i-book" viewBox="0 0 24 24"><path d="M12 6.6C10.4 5.2 8.2 4.6 4.5 4.6v13.2c3.7 0 5.9.6 7.5 2 1.6-1.4 3.8-2 7.5-2V4.6c-3.7 0-5.9.6-7.5 2Z"/><path d="M12 6.6v13.2"/></symbol>
  <symbol id="i-download" viewBox="0 0 24 24"><path d="M12 4v11"/><path d="m7.5 10.6 4.5 4.5 4.5-4.5"/><path d="M4.5 19.5h15"/></symbol>
  <symbol id="i-star" viewBox="0 0 24 24"><path d="m12 3.8 2.5 5.2 5.7.75-4.2 4 1.05 5.65L12 16.65 6.95 19.4 8 13.75l-4.2-4 5.7-.75L12 3.8Z"/></symbol>
  <symbol id="i-heart" viewBox="0 0 24 24"><path d="M12 20 4.9 13.2a4.55 4.55 0 0 1 0-6.55 4.75 4.75 0 0 1 6.65 0l.45.45.45-.45a4.75 4.75 0 0 1 6.65 0 4.55 4.55 0 0 1 0 6.55L12 20Z"/></symbol>
  <symbol id="i-arrow-right" viewBox="0 0 24 24"><path d="M4.5 12h15"/><path d="m13.5 6 6 6-6 6"/></symbol>
  <symbol id="i-arrow-up-right" viewBox="0 0 24 24"><path d="M7 17 17 7"/><path d="M8.5 7H17v8.5"/></symbol>
  <symbol id="i-sun" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3.9"/><path d="M12 3v2.1M12 18.9V21M3 12h2.1M18.9 12H21M5.6 5.6l1.5 1.5M16.9 16.9l1.5 1.5M18.4 5.6l-1.5 1.5M7.1 16.9l-1.5 1.5"/></symbol>
  <symbol id="i-moon" viewBox="0 0 24 24"><path d="M20 14.4A8.3 8.3 0 0 1 9.6 4 8.3 8.3 0 1 0 20 14.4Z"/></symbol>
  <symbol id="i-chevron-down" viewBox="0 0 24 24"><path d="m6 9.5 6 6 6-6"/></symbol>
  <symbol id="i-check-circle" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.6"/><path d="m8.2 12.3 2.6 2.6 5-5.4"/></symbol>
  <symbol id="i-check" viewBox="0 0 24 24"><path d="m5.5 12.5 4.2 4.2L18.5 7.5"/></symbol>
  <symbol id="i-x" viewBox="0 0 24 24"><path d="m6 6 12 12M18 6 6 18"/></symbol>
  <symbol id="i-lock" viewBox="0 0 24 24"><rect x="5" y="10.5" width="14" height="9.5" rx="2.2"/><path d="M8 10.5V8a4 4 0 0 1 8 0v2.5"/><path d="M12 14.4v2"/></symbol>
  <symbol id="i-shield" viewBox="0 0 24 24"><path d="M12 3.6 5.2 6.1v5.3c0 4.2 2.7 7.3 6.8 9 4.1-1.7 6.8-4.8 6.8-9V6.1L12 3.6Z"/><path d="m9.1 12 2.1 2.1 3.9-4"/></symbol>
  <symbol id="i-treemap" viewBox="0 0 24 24"><rect x="3.5" y="4.5" width="17" height="15" rx="2.2"/><path d="M10.5 4.5v15M10.5 11.5h10M3.5 13.5h7"/></symbol>
  <symbol id="i-layers" viewBox="0 0 24 24"><path d="m12 4 8.5 4.4L12 12.8 3.5 8.4 12 4Z"/><path d="m3.5 12.2 8.5 4.4 8.5-4.4"/><path d="m3.5 16 8.5 4.4 8.5-4.4"/></symbol>
  <symbol id="i-feather" viewBox="0 0 24 24"><path d="M12.7 19a2 2 0 0 0 1.4-.6l6.1-6.2a6 6 0 0 0-8.5-8.5L5.6 9.9A2 2 0 0 0 5 11.3V18a1 1 0 0 0 1 1h6.7Z"/><path d="M16 8 2.8 21.2"/><path d="M17.5 15H9"/></symbol>
  <symbol id="i-folder" viewBox="0 0 24 24"><path d="M3.5 7.2A2.2 2.2 0 0 1 5.7 5h3.1c.6 0 1.2.3 1.6.8l.9 1.2h7a2.2 2.2 0 0 1 2.2 2.2v7.6a2.2 2.2 0 0 1-2.2 2.2H5.7a2.2 2.2 0 0 1-2.2-2.2V7.2Z"/></symbol>
  <symbol id="i-scan" viewBox="0 0 24 24"><path d="M4 8.5V6.2A2.2 2.2 0 0 1 6.2 4h2.3M15.5 4h2.3A2.2 2.2 0 0 1 20 6.2v2.3M20 15.5v2.3a2.2 2.2 0 0 1-2.2 2.2h-2.3M8.5 20H6.2A2.2 2.2 0 0 1 4 17.8v-2.3"/><circle cx="12" cy="12" r="2.6"/></symbol>
  <symbol id="i-trash" viewBox="0 0 24 24"><path d="M4.5 7h15"/><path d="M9.5 7V5.4a1.2 1.2 0 0 1 1.2-1.2h2.6a1.2 1.2 0 0 1 1.2 1.2V7"/><path d="m6.6 7 .8 11.1a2 2 0 0 0 2 1.9h5.2a2 2 0 0 0 2-1.9L17.4 7"/><path d="M10.2 11v5M13.8 11v5"/></symbol>
  <symbol id="i-clock" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.5"/><path d="M12 7.4V12l3 1.8"/></symbol>
  <symbol id="i-code" viewBox="0 0 24 24"><path d="m8.5 8-4 4 4 4M15.5 8l4 4-4 4"/><path d="m13.4 5.5-2.8 13"/></symbol>
  <symbol id="i-doc" viewBox="0 0 24 24"><path d="M6.5 3.8h7.1l4.4 4.4v10.6a1.4 1.4 0 0 1-1.4 1.4H6.5a1.4 1.4 0 0 1-1.4-1.4V5.2a1.4 1.4 0 0 1 1.4-1.4Z"/><path d="M13.5 3.8v4.6h4.5"/><path d="M8.6 12.4h6.8M8.6 15.8h4.8"/></symbol>
  <symbol id="i-mail" viewBox="0 0 24 24"><rect x="3.5" y="5.5" width="17" height="13" rx="2.2"/><path d="m4.6 7.4 7.4 5.4 7.4-5.4"/></symbol>
  <symbol id="i-calendar" viewBox="0 0 24 24"><rect x="4" y="5.5" width="16" height="14" rx="2.2"/><path d="M4 10h16M8.5 3.5v4M15.5 3.5v4"/></symbol>
  <symbol id="i-chip" viewBox="0 0 24 24"><rect x="7" y="7" width="10" height="10" rx="2"/><path d="M10 3.5V7M14 3.5V7M10 17v3.5M14 17v3.5M3.5 10H7M3.5 14H7M17 10h3.5M17 14h3.5"/></symbol>
  <symbol id="i-laptop" viewBox="0 0 24 24"><rect x="4.5" y="4.5" width="15" height="10.5" rx="1.8"/><path d="M2.2 18.6h19.6l-2.3-3.6H4.5l-2.3 3.6Z"/></symbol>
  <symbol id="i-windows" viewBox="0 0 24 24"><path d="M4 6.3 11 5.3v6.1H4V6.3ZM12.5 5.1 20 4v7.4h-7.5V5.1ZM4 12.7h7v6.1l-7-1V12.7ZM12.5 12.7H20V20l-7.5-1.1V12.7Z"/></symbol>
</svg>"""


def icon(name, extra=""):
    cls = ("icon " + extra).strip()
    return f'<svg class="{cls}" viewBox="0 0 24 24" aria-hidden="true"><use href="#i-{name}"/></svg>'


DONATE_MODAL = """<div class="modal" id="donate-modal" hidden>
  <div class="modal__backdrop" data-donate-close></div>
  <div class="modal__card" role="dialog" aria-modal="true" aria-label="Omap Disk Analyzer download and support" tabindex="-1">
    <button class="modal__x" type="button" data-donate-close aria-label="Close dialog">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><use href="#i-x"/></svg>
    </button>

    <div class="modal__step" data-step="download" hidden>
      <img class="modal__icon" src="/favicon.svg" width="56" height="56" alt="">
      <h2>Download started</h2>
      <p>Your download has started. Here is how to open Omap.</p>
      <div class="modal-install" data-install-os="mac">
        <h3>On macOS</h3>
        <ol>
          <li>Open the DMG and drag <strong>Omap</strong> to <strong>Applications</strong>.</li>
          <li>Open Omap from Applications.</li>
          <li>If macOS says it can’t verify Omap, click <strong>Done</strong>, open <strong>System Settings &rarr; Privacy &amp; Security</strong>, click <strong>Open Anyway</strong> next to Omap, and authenticate.</li>
        </ol>
        <p class="modal-install__note">On macOS 14 or earlier, Control-click Omap in Applications, choose Open, then click Open again.</p>
      </div>
      <div class="modal-install" data-install-os="windows" hidden>
        <h3>On Windows</h3>
        <ol>
          <li>Open the downloaded MSI and follow the installer. For the portable ZIP, unzip it and run <strong>Omap.exe</strong>.</li>
          <li>If Windows SmartScreen appears, click <strong>More info</strong>, then <strong>Run anyway</strong>.</li>
        </ol>
        <p class="modal-install__note">The MSI installs for your account only and needs no admin prompt.</p>
      </div>
      <div class="modal__support">
        <p><strong>Omap Disk Analyzer is free and open source.</strong> If it saves you time, you can chip in to support its development.</p>
        <div class="modal__actions">
          <button class="key key--primary" type="button" data-go-pay>
            <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><use href="#i-heart"/></svg>
            <span>Donate</span>
          </button>
          <button class="key key--neutral" type="button" data-donate-close>Maybe later</button>
        </div>
      </div>
    </div>

    <div class="modal__step" data-step="prompt" hidden>
      <img class="modal__icon" src="/favicon.svg" width="56" height="56" alt="">
      <h2>Enjoying Omap Disk Analyzer?</h2>
      <p>Omap Disk Analyzer is free and open source. If it saved you time, would you like to support its development with a small donation?</p>
      <div class="modal__actions">
        <button class="key key--primary" type="button" data-go-pay>
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><use href="#i-heart"/></svg>
          <span>Donate</span>
        </button>
        <button class="key key--neutral" type="button" data-donate-close>Maybe later</button>
      </div>
    </div>

    <form class="modal__step" data-step="pay" id="donate-form" novalidate hidden>
      <img class="modal__icon modal__icon--sm" src="/favicon.svg" width="44" height="44" alt="">
      <h2>Make a donation</h2>
      <p>Choose an amount in US dollars. Payments are handled securely by Paystack, and your receipt will be emailed to you.</p>
      <div class="field">
        <label for="donate-amount">Amount (USD)</label>
        <div class="input-wrap" id="amount-wrap">
          <span class="input-prefix" aria-hidden="true">$</span>
          <input id="donate-amount" name="amount" type="number" inputmode="numeric" min="2" max="500" step="1" value="5" autocomplete="off" aria-label="Amount in US dollars" aria-describedby="amount-hint">
        </div>
        <div class="presets" role="group" aria-label="Quick amounts">
          <button class="preset" type="button" data-amount="2" aria-pressed="false">$2</button>
          <button class="preset" type="button" data-amount="5" aria-pressed="true">$5</button>
          <button class="preset" type="button" data-amount="10" aria-pressed="false">$10</button>
          <button class="preset" type="button" data-amount="25" aria-pressed="false">$25</button>
        </div>
        <p class="hint" id="amount-hint">From $2 to $500.</p>
      </div>
      <div class="field">
        <label for="donate-email">Email for receipt</label>
        <div class="input-wrap" id="email-wrap">
          <input id="donate-email" name="email" type="email" inputmode="email" autocomplete="email" placeholder="you@example.com" aria-label="Email for receipt" required>
        </div>
      </div>
      <p class="status" id="donate-status" role="status" aria-live="polite"></p>
      <div class="modal__actions row">
        <button class="key key--primary" type="submit" id="donate-submit">Donate $5</button>
        <button class="key key--neutral" type="button" data-donate-close>Not now</button>
      </div>
      <p class="modal__note"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><use href="#i-lock"/></svg><span>Payments are processed by Paystack. Omap Disk Analyzer never sees your card details.</span></p>
    </form>

    <div class="modal__step" data-step="done" hidden>
      <span class="modal__done-icon" aria-hidden="true"><svg class="icon" viewBox="0 0 24 24"><use href="#i-check-circle"/></svg></span>
      <h2>Thank you for your support.</h2>
      <p id="done-text">Your donation is confirmed.</p>
      <div class="modal__actions">
        <button class="key key--primary" type="button" data-donate-close>Close</button>
      </div>
    </div>
  </div>
</div>"""


def heading(post):
    """Visible heading: the dedicated h1 when present, otherwise the title
    without the search suffix."""
    return post.get("h1") or re.sub(r"\s*\|\s*OmapDisk\s*$", "", post["title"])


def cover_picture(cover, alt, *, loading=None, fetchpriority=None):
    """Responsive-format picture for a guide cover, with the JPG/PNG fallback."""
    base = re.sub(r"\.(?:jpe?g|png)$", "", cover, flags=re.I)
    for ext in (".avif", ".webp"):
        if not (PUBLIC / (base.lstrip("/") + ext)).exists():
            raise SystemExit(f"missing {base + ext} for {cover}")
    attrs = [f'src="{cover}"', f'width="{COVER_W}"', f'height="{COVER_H}"']
    if loading:
        attrs.append(f'loading="{loading}"')
    attrs.append('decoding="async"')
    if fetchpriority:
        attrs.append(f'fetchpriority="{fetchpriority}"')
    attrs.append(f'alt="{html.escape(alt, quote=True)}"')
    return (
        '<picture>'
        f'<source type="image/avif" srcset="{base}.avif">'
        f'<source type="image/webp" srcset="{base}.webp">'
        f'<img {" ".join(attrs)}>'
        '</picture>'
    )


MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]


def date_label(iso):
    year, month, day = (int(part) for part in iso.split("-"))
    return f"{MONTHS[month - 1]} {day}, {year}"


def nav(current=None):
    def cur(name):
        return ' aria-current="page"' if current == name else ""

    return f"""<header class="site-header">
  <div class="wrap nav-in">
    <a class="brand" href="/" aria-label="Omap Disk Analyzer home">
      <img src="/favicon.svg" width="27" height="27" alt="">
      <span class="brand-lockup"><span class="brand-name">Omap</span><span class="brand-sub">Disk Analyzer</span></span>
    </a>
    <nav class="nav-menu" aria-label="Main">
      <a class="nav-item nav-item--home" href="/"{cur("home")}>{icon("home")}<span>Home</span></a>
      <a class="nav-item nav-item--guides" href="/blog"{cur("guides")} aria-label="Guides">{icon("book")}<span>Guides</span></a>
      <a class="nav-item nav-item--download" href="/download"{cur("download")} aria-label="Download Omap Disk Analyzer">{icon("download")}<span>Download</span></a>
      <a class="nav-item hide-md" href="/#features">Features</a>
      <a class="nav-item hide-md" href="/#faq">FAQ</a>
      <a class="nav-item nav-item--support" href="/#support">Support</a>
    </nav>
    <div class="nav-actions">
      <button class="theme-toggle" type="button" data-theme-toggle aria-label="Switch to dark theme">
        {icon("moon", "icon-moon")}
        {icon("sun", "icon-sun")}
      </button>
      <a class="key key--star key--sm nav-star" href="{REPO_URL}" rel="noopener" aria-label="Star on GitHub">
        {icon("star")}<span class="nav-star-label">Star on GitHub</span>
      </a>
    </div>
  </div>
</header>"""


def footer(current=""):
    def cur(name):
        return ' aria-current="page"' if current == name else ""

    return f"""<footer class="site-footer">
  <div class="wrap">
    <div class="footer-top">
      <div class="footer-about">
        <a class="brand" href="/" aria-label="Omap Disk Analyzer home">
          <img src="/favicon.svg" width="27" height="27" alt="">
          <span class="brand-lockup"><span class="brand-name">Omap</span><span class="brand-sub">Disk Analyzer</span></span>
        </a>
        <p>&copy; 2026 <a href="{AUTHOR_URL}" rel="noopener">{AUTHOR}</a>. Omap Disk Analyzer, also known as OmapDisk, is built natively for macOS and Windows. No cookies, no ads, no telemetry.</p>
      </div>
      <nav class="footer-keys" aria-label="Footer actions">
        <a class="key key--neutral key--sm" href="/"{cur("home")}>{icon("home")}<span>Home</span></a>
        <a class="key key--neutral key--sm" href="/blog"{cur("guides")}>{icon("book")}<span>Guides</span></a>
        <a class="key key--neutral key--sm" href="{DOWNLOAD_PATH}"{cur("download")}>{icon("download")}<span>Download</span></a>
        <a class="key key--neutral key--sm" href="/#support">{icon("heart")}<span>Support</span></a>
        <a class="key key--star key--sm" href="{REPO_URL}" rel="noopener" aria-label="Star on GitHub">{icon("star")}<span>Star on GitHub</span></a>
      </nav>
    </div>
    <div class="footer-bottom">
      <p class="footer-facts"><span>macOS 10.11 or later</span><span>Windows 10 or 11</span><span>Intel, Apple silicon, x64 &amp; ARM64</span><span>MIT licence</span></p>
      <nav class="footer-legal" aria-label="Legal and source">
        <a href="{LICENSE_URL}" rel="noopener">{icon("doc")}License</a>
        <a href="/privacy"{cur("privacy")}>{icon("shield")}Privacy</a>
        <a href="/terms"{cur("terms")}>{icon("doc")}Terms</a>
      </nav>
    </div>
  </div>
</footer>"""


CTA = f"""<section class="article-cta panel" aria-label="Download Omap Disk Analyzer">
  <h2>See what is actually using your disk.</h2>
  <p>Omap Disk Analyzer is a tiny native disk analyzer for macOS and Windows: a folder tree, a sortable list, and a colour-coded treemap in one window. Free, open source, and under a megabyte.</p>
  <a class="key key--paper key--lg" href="{DOWNLOAD_PATH}">{icon("download")}<span>Download Omap Disk Analyzer</span></a>
  <p class="cta-fine">macOS 10.11+ or Windows 10/11 &middot; Intel, Apple silicon, x64 &amp; ARM64 &middot; MIT licence</p>
</section>"""


def head(
    title,
    desc,
    canonical,
    jsonld,
    og_type="article",
    extra_meta="",
    og_image=None,
    og_w=1200,
    og_h=630,
    og_alt=OG_ALT,
    og_mime="image/jpeg",
):
    og_image = og_image or (BASE + "/og.jpg")
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(title)}</title>
<meta name="description" content="{html.escape(desc)}">
<meta name="author" content="{AUTHOR}">
<meta name="application-name" content="Omap Disk Analyzer">
<meta name="robots" content="index,follow">
<meta name="color-scheme" content="light dark">
<meta name="theme-color" content="{THEME_LIGHT}">
<script>{THEME_SCRIPT}</script>
<link rel="canonical" href="{canonical}">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="icon" href="/favicon-32.png" sizes="32x32" type="image/png">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="preload" href="/fonts/bricolage-grotesque-latin.woff2" as="font" type="font/woff2" crossorigin>
<link rel="preload" href="/fonts/instrument-sans-latin.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/site.css">
<meta property="og:type" content="{og_type}">
<meta property="og:site_name" content="Omap Disk Analyzer">
<meta property="og:locale" content="en_US">
<meta property="og:title" content="{html.escape(title)}">
<meta property="og:description" content="{html.escape(desc)}">
<meta property="og:url" content="{canonical}">
<meta property="og:image" content="{og_image}">
<meta property="og:image:type" content="{og_mime}">
<meta property="og:image:width" content="{og_w}">
<meta property="og:image:height" content="{og_h}">
<meta property="og:image:alt" content="{html.escape(og_alt, quote=True)}">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="{html.escape(title)}">
<meta name="twitter:description" content="{html.escape(desc)}">
<meta name="twitter:image" content="{og_image}">
{extra_meta}<script type="application/ld+json">
{json.dumps(jsonld, separators=(",", ":"), ensure_ascii=False)}
</script>
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
{SPRITE}
"""


def plain_words(fragment):
    text = re.sub(r"<[^>]+>", " ", fragment)
    return len(text.split())


def wrap_tables(fragment, label):
    """Give wide tables their own focusable scroll area so the page never
    scrolls sideways on narrow screens."""
    def repl(match):
        return (
            f'<div class="table-wrap" role="region" aria-label="{html.escape(label, quote=True)}" tabindex="0">'
            f"<table>{match.group(1)}</table></div>"
        )

    return re.sub(r"<table>(.*?)</table>", repl, fragment, flags=re.S)


def format_size(count):
    if count >= 1_000_000:
        value = f"{count / 1_000_000:.1f}".rstrip("0").rstrip(".")
        return f"{value} MB"
    if count >= 1000:
        return f"{round(count / 1000)} KB"
    return f"{count} bytes"


def file_facts(name):
    """Size and SHA-256 of a file actually present in site/public, else None."""
    path = PUBLIC / name
    if not path.is_file():
        return None
    digest = hashlib.sha256()
    size = 0
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
            size += len(block)
    return {"name": name, "size": format_size(size), "sha256": digest.hexdigest()}


def download_page():
    files = {
        "dmg": file_facts(DMG_NAME),
        "mac_zip": file_facts(MAC_ZIP_NAME),
        "win_x64_msi": file_facts(WIN_X64_MSI_NAME),
        "win_x64": file_facts(WIN_X64_NAME),
        "win_arm64_msi": file_facts(WIN_ARM64_MSI_NAME),
        "win_arm64": file_facts(WIN_ARM64_NAME),
    }

    def facts_line(facts, kind):
        if not facts:
            return ""
        return (
            f'\n        <p class="dl-files"><span>{kind}</span><span>{facts["size"]}</span>'
            '<a href="#checksums">SHA-256</a></p>'
        )

    def recommended(label):
        return (
            '<p class="dl-rec" data-recommended-label>'
            + icon("check-circle")
            + f"<span>{label}</span></p>"
        )

    def reqs(items):
        rows = "".join(f"<li>{icon('check')}<span>{item}</span></li>" for item in items)
        return f'<ul class="dl-reqs">{rows}</ul>'

    mac_zip = files["mac_zip"]
    alt_zip = (
        '<p class="dl-alt">Prefer a plain archive? '
        f'<a href="/{MAC_ZIP_NAME}" download="{MAC_ZIP_NAME}">Universal ZIP</a>'
        + (f' ({mac_zip["size"]})' if mac_zip else "")
        + "</p>"
    )

    mac_card = f"""<section class="dl-card" data-download-card="mac" aria-labelledby="dl-mac-title">
      {recommended("Recommended for your Mac")}
      <div class="dl-card-head">
        <h2 id="dl-mac-title">{icon("laptop")}<span>macOS</span></h2>
        <p class="dl-sub">Universal: Intel + Apple silicon</p>
      </div>
      {reqs(["macOS 10.11 El Capitan or later on Intel", "macOS 11 Big Sur or later on Apple silicon"])}
      <div class="dl-actions">
        <a class="key key--primary key--lg" href="{DMG}" download="{DMG_NAME}">{icon("download")}<span>Download for macOS</span></a>{facts_line(files["dmg"], "DMG")}
      </div>
      {alt_zip}
      <div class="dl-note">
        <h3>Install</h3>
        <p>Open the DMG and drag Omap to Applications. Omap is ad-hoc signed and not notarized. On macOS 15 or later, open Omap from Applications; if macOS says it can’t verify the app, click <strong>Done</strong>, open <strong>System Settings &rarr; Privacy &amp; Security</strong>, click <strong>Open Anyway</strong> next to Omap, and authenticate. On macOS 14 or earlier, Control-click Omap in Applications, choose Open, then click Open again.</p>
      </div>
    </section>"""

    win_x64_msi = files["win_x64_msi"]
    win_x64_zip = files["win_x64"]
    win_arm64_msi = files["win_arm64_msi"]
    win_arm64_zip = files["win_arm64"]

    x64_primary_name = WIN_X64_MSI_NAME if win_x64_msi else WIN_X64_NAME
    x64_primary_facts = win_x64_msi or win_x64_zip
    x64_primary_kind = "MSI" if win_x64_msi else "ZIP"
    x64_alt = (
        '<p class="dl-alt">Prefer portable? '
        f'<a href="/{WIN_X64_NAME}" download="{WIN_X64_NAME}">Windows x64 ZIP</a>'
        + (f' ({win_x64_zip["size"]})' if win_x64_zip else "")
        + "</p>"
        if win_x64_msi and win_x64_zip
        else ""
    )
    x64_note = (
        "Run the MSI and follow the installer. It installs for your Windows account only, with no admin prompt: "
        "<code>Omap.exe</code> and <code>LICENSE.txt</code> go in <code>%LOCALAPPDATA%\\Programs\\Omap</code>, "
        "with a Start Menu shortcut and an Apps &amp; Features entry. Unsigned for now, so SmartScreen may show "
        "<strong>More info</strong>, then <strong>Run anyway</strong>."
        if win_x64_msi
        else "Portable app. Unzip <code>Omap.exe</code> and run it. Unsigned for now, so SmartScreen may show More info, then Run anyway."
    )

    arm64_primary_name = WIN_ARM64_MSI_NAME if win_arm64_msi else WIN_ARM64_NAME
    arm64_primary_facts = win_arm64_msi or win_arm64_zip
    arm64_primary_kind = "MSI" if win_arm64_msi else "ZIP"
    arm64_alt = (
        '<p class="dl-alt">Prefer portable? '
        f'<a href="/{WIN_ARM64_NAME}" download="{WIN_ARM64_NAME}">Windows ARM64 ZIP</a>'
        + (f' ({win_arm64_zip["size"]})' if win_arm64_zip else "")
        + "</p>"
        if win_arm64_msi and win_arm64_zip
        else ""
    )
    arm64_note = (
        "Use the MSI for a per-account install with a Start Menu shortcut, or the ZIP for portable. No admin prompt. "
        "Native ARM64 build; the x64 downloads also run under Windows emulation on ARM. Unsigned for now, so "
        "SmartScreen may show <strong>More info</strong>, then <strong>Run anyway</strong>."
        if win_arm64_msi
        else "Native ARM64 build. The x64 build also runs under Windows emulation on ARM."
    )

    win_x64_card = f"""<section class="dl-card" data-download-card="windows-x64" aria-labelledby="dl-win-x64-title">
      {recommended("Recommended for your Windows PC")}
      <div class="dl-card-head">
        <h2 id="dl-win-x64-title">{icon("windows")}<span>Windows x64</span></h2>
        <p class="dl-sub">Intel and AMD</p>
      </div>
      {reqs(["64-bit Windows 10 or Windows 11"])}
      <div class="dl-actions">
        <a class="key key--primary key--lg" href="/{x64_primary_name}" download="{x64_primary_name}">{icon("download")}<span>Download for Windows (x64)</span></a>{facts_line(x64_primary_facts, x64_primary_kind)}
      </div>
      {x64_alt}
      <div class="dl-note">
        <h3>Install</h3>
        <p>{x64_note}</p>
      </div>
    </section>"""

    win_arm64_card = f"""<section class="dl-card" data-download-card="windows-arm64" aria-labelledby="dl-win-arm64-title">
      {recommended("Recommended for your Windows PC")}
      <div class="dl-card-head">
        <h2 id="dl-win-arm64-title">{icon("windows")}<span>Windows ARM64</span></h2>
        <p class="dl-sub">Snapdragon and similar</p>
      </div>
      {reqs(["Windows 11 on ARM"])}
      <div class="dl-actions">
        <a class="key key--primary key--lg" href="/{arm64_primary_name}" download="{arm64_primary_name}">{icon("download")}<span>Download for Windows (ARM64)</span></a>{facts_line(arm64_primary_facts, arm64_primary_kind)}
      </div>
      {arm64_alt}
      <div class="dl-note">
        <h3>Install</h3>
        <p>{arm64_note}</p>
      </div>
    </section>"""

    present = [facts for facts in files.values() if facts]
    missing = [name for name, facts in (
        (DMG_NAME, files["dmg"]),
        (MAC_ZIP_NAME, files["mac_zip"]),
        (WIN_X64_MSI_NAME, files["win_x64_msi"]),
        (WIN_X64_NAME, files["win_x64"]),
        (WIN_ARM64_MSI_NAME, files["win_arm64_msi"]),
        (WIN_ARM64_NAME, files["win_arm64"]),
    ) if not facts]

    if present:
        rows = "\n".join(
            f'        <tr><td><code>{item["name"]}</code></td><td class="num">{item["size"]}</td>'
            f'<td><code class="hash">{item["sha256"]}</code></td></tr>'
            for item in present
        )
        tail = (
            f'\n  <p class="dl-checksum-note">Every build and its checksums are also listed on the '
            f'<a href="{RELEASES_URL}" rel="noopener">GitHub releases page</a>.</p>'
            if missing else ""
        )
        checksums = f"""<p class="dl-checksum-note">SHA-256 checksums for version 1.0.0, computed from the files served on this page. Each Windows MSI installs the same unsigned <code>Omap.exe</code> as its matching ZIP. Windows may warn because the build is new and not code-signed yet; use these hashes or the <a href="{REPO_URL}" rel="noopener">source on GitHub</a> to check it.</p>
  <div class="table-wrap" role="region" aria-label="Download file sizes and SHA-256 checksums" tabindex="0">
    <table class="checksum-table">
      <thead>
        <tr><th scope="col">File</th><th scope="col">Size</th><th scope="col">SHA-256</th></tr>
      </thead>
      <tbody>
{rows}
      </tbody>
    </table>
  </div>{tail}"""
    else:
        checksums = (
            '<p class="dl-checksum-note">File sizes and SHA-256 checksums are published with each release. '
            f'<a href="{RELEASES_URL}" rel="noopener">See the Omap Disk Analyzer releases on GitHub</a> for the current builds.</p>'
        )

    ld = {
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "WebPage",
                "@id": DOWNLOAD_URL + "#webpage",
                "url": DOWNLOAD_URL,
                "name": DOWNLOAD_TITLE,
                "description": DOWNLOAD_DESC,
                "inLanguage": "en",
                "isPartOf": {"@type": "WebSite", "@id": BASE + "/#website", "name": "Omap Disk Analyzer", "url": BASE + "/"},
                "about": {
                    "@type": "SoftwareApplication",
                    "@id": BASE + "/#app",
                    "name": "Omap Disk Analyzer",
                    "alternateName": ["OmapDisk", "Omap"],
                    "operatingSystem": "macOS 10.11 or later, Windows 10 or 11",
                    "applicationCategory": "UtilitiesApplication",
                    "softwareVersion": "1.0.0",
                    "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
                    "license": "https://opensource.org/licenses/MIT",
                    "author": {"@type": "Person", "name": AUTHOR, "url": AUTHOR_URL},
                },
                "breadcrumb": {"@id": DOWNLOAD_URL + "#breadcrumb"},
            },
            {
                "@type": "BreadcrumbList",
                "@id": DOWNLOAD_URL + "#breadcrumb",
                "itemListElement": [
                    {"@type": "ListItem", "position": 1, "name": "Omap Disk Analyzer", "item": BASE + "/"},
                    {"@type": "ListItem", "position": 2, "name": "Download", "item": DOWNLOAD_URL},
                ],
            },
        ],
    }

    page = head(DOWNLOAD_TITLE, DOWNLOAD_DESC, DOWNLOAD_URL, ld, "website")
    page += nav("download")
    page += f"""<main id="main">
  <div class="wrap download-head">
    <h1>Download Omap Disk Analyzer.</h1>
    <p class="lede">Omap Disk Analyzer, also known as OmapDisk, is the same tiny native app on your Mac or PC. Pick the version for your machine; Windows comes as an installer or a portable ZIP.</p>
    <p class="download-version"><span>Version 1.0.0</span><span>Free and open source</span><span>MIT licence</span></p>
  </div>

  <div class="wrap download-grid">
    {mac_card}
    {win_x64_card}
    {win_arm64_card}
  </div>

  <div class="wrap download-info">
    <section class="download-choose" aria-labelledby="which-file-title">
      <h2 id="which-file-title">Which file do I need?</h2>
      <dl class="choose-list">
        <div><dt>Mac</dt><dd>Always the universal macOS DMG. One download covers Intel and Apple silicon; there is no separate Apple silicon build.</dd></div>
        <div><dt>Windows on Intel or AMD</dt><dd>Use the x64 MSI for a standard install, or the x64 ZIP if you prefer a portable app.</dd></div>
        <div><dt>Windows on ARM</dt><dd>Use the ARM64 MSI or ZIP for a native build. The x64 downloads also run under Windows emulation on ARM.</dd></div>
      </dl>
    </section>

    <section class="download-checksums" id="checksums" aria-labelledby="checksums-title">
      <h2 id="checksums-title">Checksums</h2>
      {checksums}
    </section>
  </div>

  <section class="wrap download-help" aria-label="Support and source">
    <a class="key key--neutral key--sm" href="/#support">{icon("heart")}<span>Support Omap Disk Analyzer</span></a>
    <a class="key key--neutral key--sm" href="{REPO_URL}" rel="noopener">{icon("code")}<span>Source on GitHub</span></a>
  </section>
</main>
{footer("download")}
{DONATE_MODAL}
<script src="/site.js" defer></script>
</body>
</html>
"""
    return page


def build():
    BLOG_DIR.mkdir(parents=True, exist_ok=True)
    missing_bodies = [post["slug"] for post in POSTS if not (SRC_DIR / (post["slug"] + ".html")).exists()]
    if missing_bodies:
        raise SystemExit("missing article bodies: " + ", ".join(missing_bodies))

    sitemap_urls = [
        (BASE + "/", "weekly", "1.0", DATE_UPDATED),
        (DOWNLOAD_URL, "weekly", "0.9", DATE_UPDATED),
        (BASE + "/blog", "weekly", "0.8", DATE_UPDATED),
    ]

    for idx, post in enumerate(POSTS):
        slug = post["slug"]
        body = (SRC_DIR / (slug + ".html")).read_text().strip()
        if post.get("table_label"):
            body = wrap_tables(body, post["table_label"])
        article_modal = ("\n" + DONATE_MODAL) if 'href="/Omap-' in body else ""
        canonical = f"{BASE}/blog/{slug}"
        cover_abs = BASE + post["cover"]
        words = plain_words(body)
        title_text = heading(post)
        published = post.get("date", DATE_NEW)
        modified = post.get("modified", published)
        ld = {
            "@context": "https://schema.org",
            "@graph": [
                {
                    "@type": "Article",
                    "@id": canonical + "#article",
                    "headline": title_text,
                    "description": post["desc"],
                    "datePublished": published,
                    "dateModified": modified,
                    "inLanguage": "en",
                    "wordCount": words,
                    "articleSection": post["tag"],
                    "author": {"@type": "Person", "name": AUTHOR, "url": AUTHOR_URL},
                    "publisher": {
                        "@type": "Organization",
                        "name": "Omap Disk Analyzer",
                        "logo": {"@type": "ImageObject", "url": BASE + "/apple-touch-icon.png"},
                    },
                    "image": {"@type": "ImageObject", "url": cover_abs, "width": COVER_W, "height": COVER_H},
                    "mainEntityOfPage": {"@type": "WebPage", "@id": canonical},
                    "isPartOf": {"@type": "Blog", "@id": BASE + "/blog#blog", "name": "Omap Disk Analyzer Guides"},
                },
                {
                    "@type": "BreadcrumbList",
                    "itemListElement": [
                        {"@type": "ListItem", "position": 1, "name": "Omap Disk Analyzer", "item": BASE + "/"},
                        {"@type": "ListItem", "position": 2, "name": "Guides", "item": BASE + "/blog"},
                        {"@type": "ListItem", "position": 3, "name": title_text, "item": canonical},
                    ],
                },
            ],
        }
        related = [POSTS[(idx + k) % len(POSTS)] for k in (1, 2, 6)]
        related_html = "\n".join(
            f'      <li><a href="/blog/{r["slug"]}">\n'
            f'        <span class="thumb">{cover_picture(r["cover"], "", loading="lazy")}</span>\n'
            f'        <span class="r-text"><span class="r-title">{html.escape(heading(r))}</span>'
            f'<span class="r-meta">{html.escape(r["tag"])} &middot; {r["read"]}</span></span>\n'
            f'        {icon("arrow-up-right")}\n'
            f"      </a></li>"
            for r in related
        )
        extra = f'<meta property="article:published_time" content="{published}">\n'
        if modified != published:
            extra += f'<meta property="article:modified_time" content="{modified}">\n'
        page = head(
            post["title"],
            post["desc"],
            canonical,
            ld,
            "article",
            extra,
            og_image=cover_abs,
            og_w=COVER_W,
            og_h=COVER_H,
            og_alt=post["cover_alt"],
        )
        page += nav()
        page += f"""<main class="wrap post-wrap" id="main">
  <nav class="crumbs" aria-label="Breadcrumb">
    <a href="/blog">{icon("book")}Guides</a>
    <span class="sep" aria-hidden="true">/</span>
    <span aria-current="page">{html.escape(post["tag"])}</span>
  </nav>
  <div class="post">
    <article>
      <header class="post-head">
        <h1>{html.escape(title_text)}</h1>
        <p class="post-dek">{html.escape(post["desc"])}</p>
        <p class="post-meta">
          <span class="byline">By <a href="{AUTHOR_URL}" rel="noopener">{AUTHOR}</a></span>
          <span class="dot" aria-hidden="true">&middot;</span>
          <span class="meta-item">{icon("calendar")}<time datetime="{published}">{date_label(published)}</time></span>
          <span class="dot" aria-hidden="true">&middot;</span>
          <span class="meta-item">{icon("clock")}{post["read"]}</span>
        </p>
      </header>
      <figure class="post-cover">
        {cover_picture(post["cover"], post["cover_alt"], fetchpriority="high")}
      </figure>
      <div class="post-body">
{body}
      </div>
    </article>
    {CTA}
    <section class="related" aria-labelledby="related-title">
      <h2 id="related-title">More guides</h2>
      <ul role="list">
{related_html}
      </ul>
    </section>
    <nav class="backline" aria-label="Guide navigation">
      <a class="key key--neutral key--sm" href="/blog">{icon("book")}<span>All guides</span></a>
      <a class="key key--neutral key--sm" href="/">{icon("home")}<span>Home</span></a>
    </nav>
  </div>
</main>
{footer()}{article_modal}
<script src="/site.js" defer></script>
</body>
</html>
"""
        (BLOG_DIR / (slug + ".html")).write_text(page)
        sitemap_urls.append((canonical, "monthly", "0.7", modified))

    # blog index
    rows = []
    for post in POSTS:
        rows.append(
            f'    <li>\n'
            f'      <a class="post-row reveal" href="/blog/{post["slug"]}">\n'
            f'        <figure class="thumb">{cover_picture(post["cover"], post["cover_alt"], loading="lazy")}</figure>\n'
            f'        <div class="post-row-body">\n'
            f'          <p class="post-meta"><span class="tag">{html.escape(post["tag"])}</span><span class="sep" aria-hidden="true">/</span><span>{post["read"]}</span></p>\n'
            f'          <h2>{html.escape(heading(post))}</h2>\n'
            f'          <p class="post-desc">{html.escape(post["desc"])}</p>\n'
            f'        </div>\n'
            f'        {icon("arrow-up-right", "row-arrow")}\n'
            f'      </a>\n'
            f'    </li>'
        )
    blog_ld = {
        "@context": "https://schema.org",
        "@type": "Blog",
        "@id": BASE + "/blog#blog",
        "name": "Omap Disk Analyzer Guides",
        "alternateName": "OmapDisk Guides",
        "description": BLOG_DESC,
        "url": BASE + "/blog",
        "inLanguage": "en",
        "publisher": {"@type": "Organization", "name": "Omap Disk Analyzer"},
        "author": {"@type": "Person", "name": AUTHOR, "url": AUTHOR_URL},
        "blogPost": [
            {
                "@type": "BlogPosting",
                "headline": heading(p),
                "url": f"{BASE}/blog/{p['slug']}",
                "datePublished": p["date"],
                "dateModified": p.get("modified", p["date"]),
                "image": BASE + p["cover"],
                "author": {"@type": "Person", "name": AUTHOR, "url": AUTHOR_URL},
            }
            for p in POSTS
        ],
    }
    blog = head(BLOG_TITLE, BLOG_DESC, BASE + "/blog", blog_ld, "website")
    blog += nav("guides")
    blog += f"""<main id="main">
  <div class="wrap page-head">
    <h1>Guides for a full disk.</h1>
    <p class="lede">Plain answers from Omap Disk Analyzer for macOS and Windows: what is using the space, what is safe to clear, and how to keep it that way.</p>
  </div>
  <div class="wrap">
    <ul class="post-list" role="list">
{chr(10).join(rows)}
    </ul>
    <section class="index-cta panel" aria-label="Download Omap Disk Analyzer">
      <div>
        <h2>Skip the guesswork.</h2>
        <p>Omap Disk Analyzer shows every folder as a tree, a list, and a colour-coded map on macOS and Windows. Free and under a megabyte.</p>
      </div>
      <a class="key key--paper key--lg" href="{DOWNLOAD_PATH}">{icon("download")}<span>Download Omap Disk Analyzer</span></a>
    </section>
  </div>
</main>
{footer("guides")}
<script src="/site.js" defer></script>
</body>
</html>
"""
    (PUBLIC / "blog.html").write_text(blog)
    sitemap_urls.append((BASE + "/privacy", "yearly", "0.3", DATE_UPDATED))
    sitemap_urls.append((BASE + "/terms", "yearly", "0.3", DATE_UPDATED))

    (PUBLIC / "download.html").write_text(download_page())

    lines = ['<?xml version="1.0" encoding="UTF-8"?>', '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">']
    for loc, freq, prio, lastmod in sitemap_urls:
        lines += [
            "  <url>",
            f"    <loc>{loc}</loc>",
            f"    <lastmod>{lastmod}</lastmod>",
            f"    <changefreq>{freq}</changefreq>",
            f"    <priority>{prio}</priority>",
            "  </url>",
        ]
    lines.append("</urlset>")
    (PUBLIC / "sitemap.xml").write_text("\n".join(lines) + "\n")
    print(f"built {len(POSTS)} posts, blog index, download page, and sitemap with {len(sitemap_urls)} URLs")


if __name__ == "__main__":
    build()
