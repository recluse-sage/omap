#!/usr/bin/env python3
"""Build the Omap guides: article pages, the /blog index, and sitemap.xml.

Article bodies live in tools/blog/<slug>.html as plain HTML fragments.
Run from the repo root: python3 tools/build_blog.py
"""
import html
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent
PUBLIC = ROOT / "site" / "public"
BLOG_DIR = PUBLIC / "blog"
SRC_DIR = ROOT / "tools" / "blog"
BASE = "https://omap.selimabdulsalam.com"
DATE = "2026-12-19"
DATE_LABEL = "December 19, 2026"
AUTHOR = "Selim Abdulsalam"
AUTHOR_URL = "https://selimabdulsalam.com"
REPO_URL = "https://github.com/recluse-sage/omap"
LICENSE_URL = REPO_URL + "/blob/main/LICENSE"
DMG = "/Omap-1.0.0.dmg"
THEME_LIGHT = "#f4f3ef"
THEME_DARK = "#0c0c0e"
OG_ALT = "Omap app icon and window on a dark field with the words: See where your disk space went."
COVER_W = 1400
COVER_H = 840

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
    {
        "slug": "mac-storage-full-where-space-went",
        "title": "Mac storage full? Where your space actually went",
        "desc": "Mac storage full with no obvious cause? See where the space hides on macOS, which folders are safe to clear, and how to check it properly.",
        "tag": "Storage basics",
        "read": "7 min read",
        "cover": "/images/blog/mac-storage-full-where-space-went.jpg",
        "cover_alt": "Cover illustration: a treemap of proportional blocks sized by disk usage, led by Photo Library at 1.21 GB, Client Work at 650 MB, Design Assets at 357 MB, and Archive at 199 MB.",
    },
    {
        "slug": "how-to-see-whats-taking-up-space-on-mac",
        "title": "How to see what is taking up space on a Mac",
        "desc": "Find large files and folders on macOS using Finder, Terminal, or a visual disk map. Simple steps, no cleanup subscription required.",
        "tag": "How to",
        "read": "6 min read",
        "cover": "/images/blog/how-to-see-whats-taking-up-space-on-mac.jpg",
        "cover_alt": "Cover illustration: a sketch of the Omap window with its tree sidebar, sortable list, and treemap linked and labelled Tree, List, and Map.",
    },
    {
        "slug": "free-daisydisk-alternatives-mac",
        "title": "Free DaisyDisk alternatives for Mac, compared",
        "desc": "A fair look at free macOS disk analyzers: Omap, OmniDiskSweeper, GrandPerspective, and Finder, plus what each one does well.",
        "tag": "Comparison",
        "read": "7 min read",
        "cover": "/images/blog/free-daisydisk-alternatives-mac.jpg",
        "cover_alt": "Cover illustration: four comparison tiles for Omap, OmniDiskSweeper, GrandPerspective, and Finder, with the Omap tile highlighted in cobalt.",
        "table_label": "Quick comparison of free Mac disk analyzers",
    },
    {
        "slug": "how-to-find-large-files-on-mac",
        "title": "How to find large files on a Mac without guessing",
        "desc": "Three practical ways to find huge files and folders on a Mac, from Finder and Terminal to sorting a full disk map by size.",
        "tag": "How to",
        "read": "5 min read",
        "cover": "/images/blog/how-to-find-large-files-on-mac.jpg",
        "cover_alt": "Cover illustration: file size bars sorted largest first beside a terminal snippet searching for files over 500 MB.",
    },
    {
        "slug": "what-is-other-storage-on-mac",
        "title": "What is Other or System Data storage on a Mac?",
        "desc": "What the System Data or Other category in macOS storage settings actually contains, why it grows, and how to inspect it without guesswork.",
        "tag": "Explainer",
        "read": "6 min read",
        "cover": "/images/blog/what-is-other-storage-on-mac.jpg",
        "cover_alt": "Cover illustration: a storage bar with one segment labelled Other expanded into labelled blocks for Caches, Logs, Backups, and App Support.",
    },
    {
        "slug": "is-it-safe-to-delete-caches-on-mac",
        "title": "Is it safe to delete caches on a Mac?",
        "desc": "What ~/Library/Caches holds on macOS, which caches are safe to clear, and which files you should leave alone.",
        "tag": "Cleanup",
        "read": "6 min read",
        "cover": "/images/blog/is-it-safe-to-delete-caches-on-mac.jpg",
        "cover_alt": "Cover illustration: a stack of folders under ~/Library/Caches split into what is safe to clear and what to keep.",
    },
    {
        "slug": "mac-memory-cleaner-vs-disk-space",
        "title": "Why Mac memory cleaner apps won't fix a full disk",
        "desc": "RAM and disk space are different problems. Why freeing memory will not create storage, and what to check when a Mac feels slow.",
        "tag": "Explainer",
        "read": "5 min read",
        "cover": "/images/blog/mac-memory-cleaner-vs-disk-space.jpg",
        "cover_alt": "Cover illustration: two separate panels labelled RAM and Disk, showing that memory and storage are different resources.",
    },
    {
        "slug": "free-space-on-small-ssd-mac",
        "title": "How to free up space on a 128 GB or 256 GB Mac",
        "desc": "A practical routine for Macs with 128 GB or 256 GB SSDs: find the hogs, clear safe files, move media off, and keep breathing room.",
        "tag": "Routine",
        "read": "7 min read",
        "cover": "/images/blog/free-space-on-small-ssd-mac.jpg",
        "cover_alt": "Cover illustration: drive capacity bars for 128 GB and 256 GB Macs with a clearly marked block of free space kept aside.",
    },
    {
        "slug": "what-is-taking-up-space-in-library-folder-mac",
        "title": "What is taking up space in the Library folder on a Mac?",
        "desc": "A tour of the hidden ~/Library folder on macOS: which folders get big, which ones to leave alone, and how to see their sizes.",
        "tag": "Explainer",
        "read": "6 min read",
        "cover": "/images/blog/what-is-taking-up-space-in-library-folder-mac.jpg",
        "cover_alt": "Cover illustration: a folder tree of the hidden ~/Library folder branching into Caches, Application Support, Containers, Group Containers, and Logs, with size bars.",
    },
    {
        "slug": "visual-disk-usage-treemap-mac",
        "title": "How a disk usage treemap helps you clean up a Mac",
        "desc": "Colour-coded blocks sized by real disk usage make a full drive easy to read. How to read a treemap and avoid deleting the wrong thing.",
        "tag": "How to",
        "read": "5 min read",
        "cover": "/images/blog/visual-disk-usage-treemap-mac.jpg",
        "cover_alt": "Cover illustration: a close-up treemap with one selected block outlined and linked to its row, with the note that area equals disk usage.",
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
</svg>"""


def icon(name, extra=""):
    cls = ("icon " + extra).strip()
    return f'<svg class="{cls}" viewBox="0 0 24 24" aria-hidden="true"><use href="#i-{name}"/></svg>'


def nav(guides_current=False):
    guide_attr = ' aria-current="page"' if guides_current else ""
    return f"""<header class="site-header">
  <div class="wrap nav-in">
    <a class="brand" href="/" aria-label="Omap home">
      <img src="/favicon.svg" width="27" height="27" alt="">
      <span>Omap</span>
    </a>
    <nav class="nav-menu" aria-label="Main">
      <a class="nav-item nav-item--home" href="/">{icon("home")}<span>Home</span></a>
      <a class="nav-item nav-item--guides" href="/blog"{guide_attr} aria-label="Guides">{icon("book")}<span>Guides</span></a>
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
        <a class="brand" href="/" aria-label="Omap home">
          <img src="/favicon.svg" width="27" height="27" alt="">
          <span>Omap</span>
        </a>
        <p>&copy; 2026 <a href="{AUTHOR_URL}" rel="noopener">{AUTHOR}</a>. Built with Objective-C and AppKit. No cookies, no tracking.</p>
      </div>
      <nav class="footer-keys" aria-label="Footer actions">
        <a class="key key--neutral key--sm" href="/"{cur("home")}>{icon("home")}<span>Home</span></a>
        <a class="key key--neutral key--sm" href="/blog"{cur("guides")}>{icon("book")}<span>Guides</span></a>
        <a class="key key--neutral key--sm" href="{DMG}" download="Omap-1.0.0.dmg">{icon("download")}<span>Download</span></a>
        <a class="key key--neutral key--sm" href="/#support">{icon("heart")}<span>Support</span></a>
        <a class="key key--star key--sm" href="{REPO_URL}" rel="noopener" aria-label="Star on GitHub">{icon("star")}<span>Star on GitHub</span></a>
      </nav>
    </div>
    <div class="footer-bottom">
      <p class="footer-facts"><span>macOS 10.11 or later</span><span>Intel + Apple silicon</span><span>1 MB download</span><span>MIT licence</span></p>
      <nav class="footer-legal" aria-label="Legal and source">
        <a href="{LICENSE_URL}" rel="noopener">{icon("doc")}License</a>
        <a href="/privacy"{cur("privacy")}>{icon("shield")}Privacy</a>
        <a href="/terms"{cur("terms")}>{icon("doc")}Terms</a>
      </nav>
    </div>
  </div>
</footer>"""


CTA = f"""<section class="article-cta panel" aria-label="Download Omap">
  <h2>See what is actually using your disk.</h2>
  <p>Omap is a tiny native macOS disk analyzer: a folder tree, a sortable list, and a colour-coded treemap in one window. Free, open source, and under a megabyte.</p>
  <a class="key key--paper key--lg" href="{DMG}" download="Omap-1.0.0.dmg">{icon("download")}<span>Download for macOS</span></a>
  <p class="cta-fine">macOS 10.11 or later &middot; Intel and Apple silicon &middot; MIT licence</p>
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
<meta property="og:site_name" content="Omap">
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


def build():
    BLOG_DIR.mkdir(parents=True, exist_ok=True)
    sitemap_urls = [
        (BASE + "/", "weekly", "1.0"),
        (BASE + "/blog", "weekly", "0.8"),
    ]

    for idx, post in enumerate(POSTS):
        slug = post["slug"]
        body_file = SRC_DIR / (slug + ".html")
        if not body_file.exists():
            raise SystemExit("missing article body: " + str(body_file))
        body = body_file.read_text().strip()
        if post.get("table_label"):
            body = wrap_tables(body, post["table_label"])
        canonical = f"{BASE}/blog/{slug}"
        cover_abs = BASE + post["cover"]
        words = plain_words(body)
        ld = {
            "@context": "https://schema.org",
            "@graph": [
                {
                    "@type": "Article",
                    "@id": canonical + "#article",
                    "headline": post["title"],
                    "description": post["desc"],
                    "datePublished": DATE,
                    "dateModified": DATE,
                    "inLanguage": "en",
                    "wordCount": words,
                    "articleSection": post["tag"],
                    "author": {"@type": "Person", "name": AUTHOR, "url": AUTHOR_URL},
                    "publisher": {
                        "@type": "Organization",
                        "name": "Omap",
                        "logo": {"@type": "ImageObject", "url": BASE + "/apple-touch-icon.png"},
                    },
                    "image": {"@type": "ImageObject", "url": cover_abs, "width": COVER_W, "height": COVER_H},
                    "mainEntityOfPage": {"@type": "WebPage", "@id": canonical},
                    "isPartOf": {"@type": "Blog", "@id": BASE + "/blog#blog", "name": "Omap Guides"},
                },
                {
                    "@type": "BreadcrumbList",
                    "itemListElement": [
                        {"@type": "ListItem", "position": 1, "name": "Omap", "item": BASE + "/"},
                        {"@type": "ListItem", "position": 2, "name": "Guides", "item": BASE + "/blog"},
                        {"@type": "ListItem", "position": 3, "name": post["title"], "item": canonical},
                    ],
                },
            ],
        }
        related = [POSTS[(idx + k) % len(POSTS)] for k in (1, 2, 6)]
        related_html = "\n".join(
            f'      <li><a href="/blog/{r["slug"]}">\n'
            f'        <span class="thumb"><img src="{r["cover"]}" width="{COVER_W}" height="{COVER_H}" loading="lazy" decoding="async" alt=""></span>\n'
            f'        <span class="r-text"><span class="r-title">{html.escape(r["title"])}</span>'
            f'<span class="r-meta">{html.escape(r["tag"])} &middot; {r["read"]}</span></span>\n'
            f'        {icon("arrow-up-right")}\n'
            f"      </a></li>"
            for r in related
        )
        extra = f'<meta property="article:published_time" content="{DATE}">\n'
        page = head(
            f'{post["title"]} | Omap Guides',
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
        <h1>{html.escape(post["title"])}</h1>
        <p class="post-dek">{html.escape(post["desc"])}</p>
        <p class="post-meta">
          <span class="byline">By <a href="{AUTHOR_URL}" rel="noopener">{AUTHOR}</a></span>
          <span class="dot" aria-hidden="true">&middot;</span>
          <span class="meta-item">{icon("calendar")}<time datetime="{DATE}">{DATE_LABEL}</time></span>
          <span class="dot" aria-hidden="true">&middot;</span>
          <span class="meta-item">{icon("clock")}{post["read"]}</span>
        </p>
      </header>
      <figure class="post-cover">
        <img src="{post["cover"]}" width="{COVER_W}" height="{COVER_H}" alt="{html.escape(post["cover_alt"], quote=True)}" decoding="async" fetchpriority="high">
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
{footer()}
<script src="/site.js" defer></script>
</body>
</html>
"""
        (BLOG_DIR / (slug + ".html")).write_text(page)
        sitemap_urls.append((canonical, "monthly", "0.7"))

    # blog index
    rows = []
    for post in POSTS:
        rows.append(
            f'    <li>\n'
            f'      <a class="post-row reveal" href="/blog/{post["slug"]}">\n'
            f'        <figure class="thumb"><img src="{post["cover"]}" width="{COVER_W}" height="{COVER_H}" loading="lazy" decoding="async" alt="{html.escape(post["cover_alt"], quote=True)}"></figure>\n'
            f'        <div class="post-row-body">\n'
            f'          <p class="post-meta"><span class="tag">{html.escape(post["tag"])}</span><span class="sep" aria-hidden="true">/</span><span>{post["read"]}</span></p>\n'
            f'          <h2>{html.escape(post["title"])}</h2>\n'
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
        "name": "Omap Guides",
        "description": "Practical guides to disk space on macOS: find large files, clear caches safely, understand System Data, and pick a free disk analyzer.",
        "url": BASE + "/blog",
        "inLanguage": "en",
        "publisher": {"@type": "Organization", "name": "Omap"},
        "author": {"@type": "Person", "name": AUTHOR, "url": AUTHOR_URL},
        "blogPost": [
            {
                "@type": "BlogPosting",
                "headline": p["title"],
                "url": f"{BASE}/blog/{p['slug']}",
                "datePublished": DATE,
                "image": BASE + p["cover"],
                "author": {"@type": "Person", "name": AUTHOR, "url": AUTHOR_URL},
            }
            for p in POSTS
        ],
    }
    blog = head(
        "Guides for a full Mac | Omap",
        "Practical guides to disk space on macOS: find large files, clear caches safely, understand System Data, and pick a free disk analyzer.",
        BASE + "/blog",
        blog_ld,
        "website",
    )
    blog += nav(guides_current=True)
    blog += f"""<main id="main">
  <div class="wrap page-head">
    <h1>Guides for a full Mac.</h1>
    <p class="lede">Plain answers to the questions that show up when storage runs low: what is using the space, what is safe to clear, and how to keep it that way.</p>
  </div>
  <div class="wrap">
    <ul class="post-list" role="list">
{chr(10).join(rows)}
    </ul>
    <section class="index-cta panel" aria-label="Download Omap">
      <div>
        <h2>Skip the guesswork.</h2>
        <p>Omap shows every folder as a tree, a list, and a colour-coded map. Free and under a megabyte.</p>
      </div>
      <a class="key key--paper key--lg" href="{DMG}" download="Omap-1.0.0.dmg">{icon("download")}<span>Download for macOS</span></a>
    </section>
  </div>
</main>
{footer("guides")}
<script src="/site.js" defer></script>
</body>
</html>
"""
    (PUBLIC / "blog.html").write_text(blog)
    sitemap_urls.append((BASE + "/privacy", "yearly", "0.3"))
    sitemap_urls.append((BASE + "/terms", "yearly", "0.3"))

    lines = ['<?xml version="1.0" encoding="UTF-8"?>', '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">']
    for loc, freq, prio in sitemap_urls:
        lines += [
            "  <url>",
            f"    <loc>{loc}</loc>",
            f"    <lastmod>{DATE}</lastmod>",
            f"    <changefreq>{freq}</changefreq>",
            f"    <priority>{prio}</priority>",
            "  </url>",
        ]
    lines.append("</urlset>")
    (PUBLIC / "sitemap.xml").write_text("\n".join(lines) + "\n")
    print(f"built {len(POSTS)} posts, blog index, and sitemap with {len(sitemap_urls)} URLs")


if __name__ == "__main__":
    build()
