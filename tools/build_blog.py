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
AUTHOR = "recluse-sage"
DMG = "/Omap-1.0.0.dmg"

POSTS = [
    {
        "slug": "mac-storage-full-where-space-went",
        "title": "Mac storage full? Where your space actually went",
        "desc": "Mac storage full with no obvious cause? See where the space hides on macOS, which folders are safe to clear, and how to check it properly.",
        "tag": "Storage basics",
        "read": "7 min read",
    },
    {
        "slug": "how-to-see-whats-taking-up-space-on-mac",
        "title": "How to see what is taking up space on a Mac",
        "desc": "Find large files and folders on macOS using Finder, Terminal, or a visual disk map. Simple steps, no cleanup subscription required.",
        "tag": "How to",
        "read": "6 min read",
    },
    {
        "slug": "free-daisydisk-alternatives-mac",
        "title": "Free DaisyDisk alternatives for Mac, compared",
        "desc": "A fair look at free macOS disk analyzers: Omap, OmniDiskSweeper, GrandPerspective, and Finder, plus what each one does well.",
        "tag": "Comparison",
        "read": "7 min read",
    },
    {
        "slug": "how-to-find-large-files-on-mac",
        "title": "How to find large files on a Mac without guessing",
        "desc": "Three practical ways to find huge files and folders on a Mac, from Finder and Terminal to sorting a full disk map by size.",
        "tag": "How to",
        "read": "5 min read",
    },
    {
        "slug": "what-is-other-storage-on-mac",
        "title": "What is Other or System Data storage on a Mac?",
        "desc": "What the System Data or Other category in macOS storage settings actually contains, why it grows, and how to inspect it without guesswork.",
        "tag": "Explainer",
        "read": "6 min read",
    },
    {
        "slug": "is-it-safe-to-delete-caches-on-mac",
        "title": "Is it safe to delete caches on a Mac?",
        "desc": "What ~/Library/Caches holds on macOS, which caches are safe to clear, and which files you should leave alone.",
        "tag": "Cleanup",
        "read": "6 min read",
    },
    {
        "slug": "mac-memory-cleaner-vs-disk-space",
        "title": "Why Mac memory cleaner apps won't fix a full disk",
        "desc": "RAM and disk space are different problems. Why freeing memory will not create storage, and what to check when a Mac feels slow.",
        "tag": "Explainer",
        "read": "5 min read",
    },
    {
        "slug": "free-space-on-small-ssd-mac",
        "title": "How to free up space on a 128 GB or 256 GB Mac",
        "desc": "A practical routine for Macs with 128 GB or 256 GB SSDs: find the hogs, clear safe files, move media off, and keep breathing room.",
        "tag": "Routine",
        "read": "7 min read",
    },
    {
        "slug": "what-is-taking-up-space-in-library-folder-mac",
        "title": "What is taking up space in the Library folder on a Mac?",
        "desc": "A tour of the hidden ~/Library folder on macOS: which folders get big, which ones to leave alone, and how to see their sizes.",
        "tag": "Explainer",
        "read": "6 min read",
    },
    {
        "slug": "visual-disk-usage-treemap-mac",
        "title": "How a disk usage treemap helps you clean up a Mac",
        "desc": "Colour-coded blocks sized by real disk usage make a full drive easy to read. How to read a treemap and avoid deleting the wrong thing.",
        "tag": "How to",
        "read": "5 min read",
    },
]

NAV = """<header class="site-nav">
  <div class="wrap nav-in">
    <a class="brand" href="/" aria-label="Omap home">
      <img src="/favicon.svg" width="24" height="24" alt="">
      <span>Omap</span>
    </a>
    <nav class="nav-links" aria-label="Main">
      <a class="hide-sm" href="/blog">Guides</a>
      <a class="hide-sm" href="/#features">Features</a>
      <a class="nav-download" href="{dmg}" download="Omap-1.0.0.dmg">Download</a>
      <a href="https://github.com/recluse-sage/omap" rel="noopener">GitHub</a>
    </nav>
  </div>
</header>""".format(dmg=DMG)

FOOTER = """<footer class="site-footer">
  <div class="wrap footer-in">
    <span>&copy; 2026 recluse-sage. Omap is free under the MIT licence.</span>
    <nav class="footer-links" aria-label="Footer">
      <a href="/">Home</a>
      <a href="/blog">Guides</a>
      <a href="/privacy">Privacy</a>
      <a href="/terms">Terms</a>
      <a href="https://github.com/recluse-sage/omap" rel="noopener">GitHub</a>
    </nav>
  </div>
</footer>"""

CTA = """<section class="article-cta" aria-label="Download Omap">
  <p class="eyebrow">Try Omap</p>
  <h2>See what is actually using your disk.</h2>
  <p>Omap is a tiny native macOS disk analyzer: a folder tree, a sortable list, and a colour-coded treemap in one window. Free, open source, and under a megabyte.</p>
  <a class="btn" href="{dmg}" download="Omap-1.0.0.dmg">Download for macOS</a>
  <p class="cta-fine">macOS 10.11 or later &middot; Intel and Apple silicon &middot; MIT licence</p>
</section>""".format(dmg=DMG)


def head(title, desc, canonical, jsonld, og_type="article", extra_meta=""):
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(title)}</title>
<meta name="description" content="{html.escape(desc)}">
<meta name="author" content="{AUTHOR}">
<meta name="robots" content="index,follow">
<meta name="theme-color" content="#f6f6f7" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#0c0c0e" media="(prefers-color-scheme: dark)">
<link rel="canonical" href="{canonical}">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="icon" href="/favicon-32.png" sizes="32x32" type="image/png">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="stylesheet" href="/blog.css">
<meta property="og:type" content="{og_type}">
<meta property="og:site_name" content="Omap">
<meta property="og:locale" content="en_US">
<meta property="og:title" content="{html.escape(title)}">
<meta property="og:description" content="{html.escape(desc)}">
<meta property="og:url" content="{canonical}">
<meta property="og:image" content="{BASE}/og.jpg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="{html.escape(title)}">
<meta name="twitter:description" content="{html.escape(desc)}">
<meta name="twitter:image" content="{BASE}/og.jpg">
{extra_meta}<script type="application/ld+json">
{json.dumps(jsonld, separators=(",", ":"), ensure_ascii=False)}
</script>
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
{NAV}
"""


def plain_words(fragment):
    text = re.sub(r"<[^>]+>", " ", fragment)
    return len(text.split())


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
        canonical = f"{BASE}/blog/{slug}"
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
                    "author": {"@type": "Person", "name": AUTHOR, "url": "https://github.com/recluse-sage"},
                    "publisher": {
                        "@type": "Organization",
                        "name": "Omap",
                        "logo": {"@type": "ImageObject", "url": BASE + "/apple-touch-icon.png"},
                    },
                    "image": BASE + "/og.jpg",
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
            f'      <li><a href="/blog/{r["slug"]}">{html.escape(r["title"])}</a></li>' for r in related
        )
        extra = f'<meta property="article:published_time" content="{DATE}">\n'
        page = head(f'{post["title"]} | Omap Guides', post["desc"], canonical, ld, "article", extra)
        page += f"""<main class="wrap" id="main">
  <nav class="crumbs" aria-label="Breadcrumb"><a href="/blog">Guides</a><span>/</span><span>{html.escape(post["tag"])}</span></nav>
  <header class="post-head">
    <p class="eyebrow">{html.escape(post["tag"])}</p>
    <h1>{html.escape(post["title"])}</h1>
    <p class="post-dek">{html.escape(post["desc"])}</p>
    <p class="post-meta">By {AUTHOR} &middot; December 19, 2026 &middot; {post["read"]}</p>
  </header>
  <article class="post-body">
{body}
  </article>
  {CTA}
  <section class="related" aria-label="Related guides">
    <h2>More guides</h2>
    <ul>
{related_html}
    </ul>
  </section>
  <p class="backline"><a href="/blog">All guides</a> &middot; <a href="/">Omap home</a></p>
</main>
{FOOTER}
</body>
</html>
"""
        (BLOG_DIR / (slug + ".html")).write_text(page)
        sitemap_urls.append((canonical, "monthly", "0.7"))

    # blog index
    rows = []
    for i, post in enumerate(POSTS, 1):
        rows.append(
            f'    <a class="post-row" href="/blog/{post["slug"]}">\n'
            f'      <span class="post-num">{i:02d}</span>\n'
            f'      <div><h2>{html.escape(post["title"])}</h2><p>{html.escape(post["desc"])}</p></div>\n'
            f'      <span class="post-tag">{html.escape(post["tag"])} &middot; {post["read"]}</span>\n'
            f'    </a>'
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
        "blogPost": [
            {"@type": "BlogPosting", "headline": p["title"], "url": f"{BASE}/blog/{p['slug']}", "datePublished": DATE}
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
    blog += f"""<main id="main">
  <div class="wrap page-head">
    <p class="eyebrow">Omap Guides</p>
    <h1>Guides for a full Mac.</h1>
    <p class="lede">Plain answers to the questions that show up when storage runs low: what is using the space, what is safe to clear, and how to keep it that way.</p>
  </div>
  <div class="wrap post-list" aria-label="Guides">
{chr(10).join(rows)}
    <div class="index-cta">
      <div>
        <h2>Skip the guesswork.</h2>
        <p>Omap shows every folder as a tree, a list, and a colour-coded map. Free and under a megabyte.</p>
      </div>
      <a class="btn" href="{DMG}" download="Omap-1.0.0.dmg">Download for macOS</a>
    </div>
  </div>
</main>
{FOOTER}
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
