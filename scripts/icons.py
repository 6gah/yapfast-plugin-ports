#!/usr/bin/env python3
"""Draws each port's icon.webp from port.json's `icon`.

    scripts/icons.py [name ...]

The registry wants a 128x128 WebP of at most 24 KiB. Each icon is a rounded square
in the port's colour with one of Yapfast's own glyphs (scripts/glyphs/NAME.svg,
named by `icon.symbol`) in white, so every port looks like the client it lives in.

    "icon": {"symbol": "clock", "colour": "#5b6b85"}

Older forms still draw: `glyph` (text, a letter placeholder) and `sprite` (a frame
of the plugin's own picture, for oneko and petpet). A missing symbol file is an error.
Needs Pillow and rsvg-convert (librsvg).
"""
import io
import json
import pathlib
import re
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
GLYPHS = ROOT / "scripts" / "glyphs"
FONTS = [
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/noto/NotoSans-Bold.ttf",
]
SCALE = 4
SIZE = 128 * SCALE
GLYPH_PX = 76 * SCALE  # the 24-unit view box drawn at 76 px of the 128


def font(size):
    for path in FONTS:
        if pathlib.Path(path).exists():
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def symbol_image(name, colour):
    svg = GLYPHS / f"{name}.svg"
    if not svg.exists():
        sys.exit(f"icons.py: no glyph {name!r} in {GLYPHS} (names: the file names there without .svg)")
    # The client draws these in one colour: currentColor and black become white,
    # and the white cut-outs (the gap along a slash, the letters of id-filled)
    # take the square's colour.
    # The set draws in currentColor or #fff (both become white here); masks keep
    # their black and white; any other colour (verified's green) turns white too.
    text = svg.read_text().replace("currentColor", "#ffffff")
    text = re.sub(r'(fill|stroke)="(#[0-9a-fA-F]{3,6})"',
                  lambda m: m[0] if m[2].lower() in ("#fff", "#ffffff", "#000", "#000000") else f'{m[1]}="#ffffff"', text)
    png = subprocess.run(
        ["rsvg-convert", "-w", str(GLYPH_PX), "-h", str(GLYPH_PX), "--keep-aspect-ratio"],
        input=text.encode(), capture_output=True, check=True,
    ).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def draw(folder):
    port = json.loads((folder / "port.json").read_text())
    icon = port["icon"]
    colour = icon["colour"]
    image = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    pen = ImageDraw.Draw(image)
    pen.rounded_rectangle([0, 0, SIZE - 1, SIZE - 1], radius=28 * SCALE, fill=colour)
    sprite, symbol, glyph = icon.get("sprite"), icon.get("symbol"), icon.get("glyph", "")
    if sprite:
        sheet = Image.open(folder / sprite["image"]).convert("RGBA")
        x, y, w, h = sprite["crop"]
        frame = sheet.crop((x, y, x + w, y + h)).resize((88 * SCALE, 88 * SCALE), Image.NEAREST)
        image.alpha_composite(frame, ((SIZE - frame.width) // 2, (SIZE - frame.height) // 2))
    elif symbol:
        frame = symbol_image(symbol, colour)
        image.alpha_composite(frame, ((SIZE - frame.width) // 2, (SIZE - frame.height) // 2))
    elif glyph:
        face = font((64 if len(glyph) <= 2 else 44) * SCALE)
        box = pen.textbbox((0, 0), glyph, font=face)
        x = (SIZE - (box[2] - box[0])) / 2 - box[0]
        y = (SIZE - (box[3] - box[1])) / 2 - box[1]
        pen.text((x, y), glyph, font=face, fill="#ffffff")
    else:
        sys.exit(f"icons.py: {folder.name}: port.json icon has no symbol, sprite or glyph")
    image = image.resize((128, 128), Image.LANCZOS)
    out = folder / "icon.webp"
    image.save(out, "WEBP", quality=90, method=6)
    assert out.stat().st_size <= 24 * 1024, out


if __name__ == "__main__":
    names = sys.argv[1:] or sorted(p.name for p in (ROOT / "plugins").iterdir() if (p / "port.json").exists())
    for name in names:
        draw(ROOT / "plugins" / name)
        print("icon", name)
