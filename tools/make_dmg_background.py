#!/usr/bin/env python3
"""Render the Finder background used in the Omap DMG window.

Outputs Resources/dmg-background.png (660x400) and its @2x version
(1320x800). Requires Pillow with the site's bundled WOFF2 fonts.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "site" / "public" / "fonts"
OUT = ROOT / "Resources"
W, H = 660, 400
SCALE = 2

BG = "#f4f3ef"
INK = "#151517"
MUTED = "#57575e"
ACCENT = "#0b57d0"


def font(name, size, weight):
    face = ImageFont.truetype(str(FONTS / name), size)
    face.set_variation_by_axes([weight])
    return face


def draw(scale):
    w, h = W * scale, H * scale
    img = Image.new("RGB", (w, h), BG)
    d = ImageDraw.Draw(img)

    def s(value):
        return int(round(value * scale))

    def centered(text, y, face, fill):
        width = d.textlength(text, font=face)
        d.text(((w - width) / 2, s(y)), text, font=face, fill=fill, anchor="la")

    title_font = font("bricolage-grotesque-latin.woff2", s(29), 650)
    sub_font = font("instrument-sans-latin.woff2", s(14.5), 450)
    note_font = font("instrument-sans-latin.woff2", s(12), 450)

    centered("Drag Omap to Applications", 48, title_font, INK)
    centered("Then open Omap from your Applications folder.", 92, sub_font, MUTED)

    # Arrow between the two Finder icons (icon centers sit around y=204).
    y = s(205)
    x1, x2 = s(276), s(388)
    line_w = s(4.5)
    d.line([(x1, y), (x2, y)], fill=ACCENT, width=line_w)
    r = line_w / 2
    d.ellipse((x1 - r, y - r, x1 + r, y + r), fill=ACCENT)
    d.ellipse((x2 - r, y - r, x2 + r, y + r), fill=ACCENT)
    head = s(14)
    d.line([(x2 - head, y - head), (x2, y), (x2 - head, y + head)], fill=ACCENT, width=line_w, joint="curve")
    for px, py in ((x2 - head, y - head), (x2, y), (x2 - head, y + head)):
        rr = line_w / 2
        d.ellipse((px - rr, py - rr, px + rr, py + rr), fill=ACCENT)

    centered("If macOS blocks it, choose Open Anyway in System Settings > Privacy & Security.", 360, note_font, MUTED)
    return img


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    retina = draw(SCALE)
    retina.save(OUT / "dmg-background@2x.png", optimize=True)
    standard = retina.resize((W, H), Image.Resampling.LANCZOS)
    standard.save(OUT / "dmg-background.png", optimize=True)
    print("wrote Resources/dmg-background.png and Resources/dmg-background@2x.png")


if __name__ == "__main__":
    main()
