#!/usr/bin/env python3
"""Horizon Nova's icon masters: python3 docs/media/brand/make_masters.py

`icon.png` beside this script is the icon itself, the raster the project was given
(1024 px, RGBA, rounded transparent corners). Every other master here is a small SVG
that carries a copy of it as a `data:` URL, so each one renders alone — by `cargo run -p
xtask -- icons` (rsvg-convert), by any other SVG renderer, and in a browser — with no
second file to lose or to be refused as an outside reference.
"""
import base64
import io
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
PNG = HERE / "icon.png"


def carried(size: int) -> str:
    """The icon at `size` px as a `data:` URL: the sizes the outputs need, and no more."""
    with Image.open(PNG) as icon:
        small = icon.convert("RGBA").resize((size, size), Image.LANCZOS)
    out = io.BytesIO()
    small.save(out, "PNG", optimize=True)
    return "data:image/png;base64," + base64.b64encode(out.getvalue()).decode("ascii")


def svg(body: str) -> str:
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
        'viewBox="0 0 1024 1024">\n  <title>Horizon Nova</title>\n'
        f"  {body}\n</svg>\n"
    )


def image(href: str, place: str = 'width="1024" height="1024"') -> str:
    return f'<image {place} xlink:href="{href}"/>'


def main() -> None:
    # 1024: the store previews and the .icns's largest entry come from these two.
    (HERE / "icon.svg").write_text(svg(image(carried(1024))))
    # Apple's grid: an 824 px tile with 185 px corners inside 1024.
    (HERE / "icon-macos.svg").write_text(
        svg('<clipPath id="tile"><rect x="100" y="100" width="824" height="824" rx="185"/></clipPath>\n  '
             + image(carried(1024), 'x="100" y="100" width="824" height="824" clip-path="url(#tile)"'))
    )
    # Services that round or crop the picture get the tile's own colour outside its corners.
    (HERE / "avatar.svg").write_text(
        svg('<rect width="1024" height="1024" fill="#002d2b"/>\n  ' + image(carried(512)))
    )
    # The icon alone, for light and for dark pages: it carries its own tile.
    for name in ("mark.svg", "mark-dark.svg"):
        (HERE / name).write_text(svg(image(carried(512))))


if __name__ == "__main__":
    main()
