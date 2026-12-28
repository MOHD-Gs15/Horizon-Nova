#!/usr/bin/env python3
"""Draws Horizon Nova's branding as SVG: python3 ps4/branding/make_logo.py

The icon is `docs/media/brand/icon.png`, drawn for Nova; every file this writes carries
a copy of it as a `data:` URL, so each one stands alone (the README shows the wordmarks,
and a renderer is asked for nothing beside the file itself). The lettering is
rectangles too, so no font is needed. PNGs come from rsvg-convert:
    rsvg-convert -w 512 ps4/branding/logo.svg -o ps4/branding/logo.png
The console icon, opaque 24-bit RGB as the PS4 wants, the icon's own colour behind its
rounded corners:
    rsvg-convert -w 512 ps4/branding/icon0.svg \
      | magick - -background '#002d2b' -alpha remove -alpha off -strip PNG24:ps4/sce_sys/icon0.png
"""
import base64
import io
from pathlib import Path

from PIL import Image

OUT = Path(__file__).resolve().parent
ICON = OUT.parent.parent / "docs/media/brand/icon.png"
FONT = {
    "H": "10001 10001 10001 11111 10001 10001 10001",
    "O": "01110 10001 10001 10001 10001 10001 01110",
    "R": "11110 10001 10001 11110 10100 10010 10001",
    "I": "111 010 010 010 010 010 111",
    "Z": "11111 00001 00010 00100 01000 10000 11111",
    "N": "10001 11001 10101 10101 10011 10001 10001",
    "P": "11110 10001 10001 11110 10000 10000 10000",
    "S": "01111 10000 10000 01110 00001 00001 11110",
    "4": "00010 00110 01010 10010 11111 00010 00010",
    "V": "10001 10001 10001 01010 00100 00100 00100",
    "A": "01110 10001 10001 11111 10001 10001 10001",
    " ": "000 000 000 000 000 000 000",
}


def icon_svg() -> str:
    """The icon as the 512 x 512 tile the branding lays out: at 512 px, as a `data:` URL."""
    with Image.open(ICON) as icon:
        small = icon.convert("RGBA").resize((512, 512), Image.LANCZOS)
    out = io.BytesIO()
    small.save(out, "PNG", optimize=True)
    url = base64.b64encode(out.getvalue()).decode("ascii")
    return "data:image/png;base64," + url


def mark(radius=0, href=""):
    """The 512 x 512 tile: Nova's icon, clipped to `radius` corners (0: its own)."""
    if not radius:
        return f'<image width="512" height="512" xlink:href="{href}"/>'
    return (f'<clipPath id="tile"><rect width="512" height="512" rx="{radius}"/></clipPath>\n'
            f'<image width="512" height="512" clip-path="url(#tile)" xlink:href="{href}"/>')


def text(string, x, y, cell, fill):
    parts = []
    for char in string:
        rows = FONT[char].split()
        for r, row in enumerate(rows):
            c = 0
            while c < len(row):
                run = len(row[c:]) - len(row[c:].lstrip("1"))
                if run:
                    parts.append(rect(x + c * cell, y + r * cell, run * cell, cell, fill))
                c += run or 1
        x += (len(rows[0]) + 1) * cell
    return "".join(parts), x - cell


def rect(x, y, w, h, fill, rx=0):
    r = f' rx="{rx}"' if rx else ""
    return f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}"{r} fill="{fill}"/>'


def svg(width, height, body, label):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
            f'viewBox="0 0 {width:g} {height:g}" width="{width:g}" height="{height:g}" '
            f'shape-rendering="geometricPrecision" role="img" aria-label="{label}">'
            f'<title>{label}</title>{body}</svg>\n')


def main():
    tile = icon_svg()
    # The console's home screen icon fills the square: its corners are the icon's own.
    (OUT / "icon0.svg").write_text(svg(512, 512, mark(href=tile), "Horizon Nova"))
    (OUT / "logo.svg").write_text(svg(512, 512, mark(104, tile), "Horizon Nova"))
    for theme, ink, accent in (("dark", "#f3fff6", "#ff8466"), ("light", "#07302f", "#c8432a")):
        name, right = text("HORIZON", 272, 48, 14, ink)
        sub, _ = text("NOVA", 272, 168, 6, accent)
        mark_tile = f'<g transform="scale(.46875)">{mark(href=tile)}</g>'
        (OUT / f"wordmark-{theme}.svg").write_text(
            svg(right + 8, 240, mark_tile + name + sub, "Horizon Nova"))


if __name__ == "__main__":
    main()
