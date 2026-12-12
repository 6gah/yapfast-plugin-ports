#!/usr/bin/env python3
"""Builds every variant sheet into oneko.gif's layout and packs them.

    python3 -I sheets/make_sheets.py UNIX_ONEKO SPICETIFY NEKO_TS ONEKO_DB

- UNIX_ONEKO: oneko-1.2.sakura.5 (http://www.daidouji.com/oneko/distfiles/).
  Its X11 bitmaps and masks are drawn as oneko.gif draws: black ink, white
  body, transparent around. Which bitmap goes in which cell is found by
  matching the classic neko's bitmaps against oneko.gif's cells (every one
  matches exactly), so Tora, Dog, the BSD daemon, Sakura and Tomoyo sit where
  oneko.js looks for each frame.
- SPICETIFY: kyrie25/spicetify-oneko's assets/oneko/oneko-maia.gif and
  oneko-vaporwave.gif, already in oneko.gif's layout.
- NEKO_TS: ABSanthosh/neko-ts's src/breeds/*.png: 8 x 4 cells with a 1 px
  gap, in Neko98's order (neko-ts's breedSpriteSets), re-laid into
  oneko.gif's cells state by state. Its scratching has two frames where
  oneko.js has three; the third is the first again.
- ONEKO_DB: raynepaws/oneko_db's *.png, in oneko.gif's layout (one is 255 x
  127 and is padded by a pixel).

Each sheet is checked: 256 x 128, a drawing in every one of the 32 cells
oneko.js reads. Sheets are packed eight to a row into one atlas per source
(a plugin carries at most 32 assets), and sheets/variants.json says where
each one is.
"""
import json
import pathlib
import sys

from PIL import Image

HERE = pathlib.Path(__file__).resolve().parent
UNIX, SPICETIFY, NEKO_TS, ONEKO_DB = (pathlib.Path(arg) for arg in sys.argv[1:5])

# oneko.js's spriteSets as (state, frame) -> (column, row) of oneko.gif.
ONEKO = {
    "idle": [(3, 3)], "alert": [(7, 3)], "scratchSelf": [(5, 0), (6, 0), (7, 0)],
    "scratchWallN": [(0, 0), (0, 1)], "scratchWallS": [(7, 1), (6, 2)], "scratchWallE": [(2, 2), (2, 3)],
    "scratchWallW": [(4, 0), (4, 1)], "tired": [(3, 2)], "sleeping": [(2, 0), (2, 1)],
    "N": [(1, 2), (1, 3)], "NE": [(0, 2), (0, 3)], "E": [(3, 0), (3, 1)], "SE": [(5, 1), (5, 2)],
    "S": [(6, 3), (7, 2)], "SW": [(5, 3), (6, 1)], "W": [(4, 2), (4, 3)], "NW": [(1, 0), (1, 1)],
}
CELLS = sorted({cell for cells in ONEKO.values() for cell in cells})
# neko-ts's breedSpriteSets, the same states in Neko98's sheet order.
BREED = {
    "idle": [(0, 0)], "alert": [(7, 0)], "scratchSelf": [(2, 0), (3, 0), (2, 0)],
    "scratchWallN": [(4, 3), (5, 3)], "scratchWallS": [(0, 3), (1, 3)], "scratchWallE": [(2, 3), (3, 3)],
    "scratchWallW": [(6, 3), (7, 3)], "tired": [(4, 0)], "sleeping": [(5, 0), (6, 0)],
    "N": [(0, 2), (1, 2)], "NE": [(6, 1), (7, 1)], "E": [(4, 1), (5, 1)], "SE": [(2, 1), (3, 1)],
    "S": [(0, 1), (1, 1)], "SW": [(6, 2), (7, 2)], "W": [(4, 2), (5, 2)], "NW": [(2, 2), (3, 2)],
}
NAMES = ["awake", "down1", "down2", "dtogi1", "dtogi2", "dwleft1", "dwleft2", "dwright1", "dwright2",
         "jare2", "kaki1", "kaki2", "left1", "left2", "ltogi1", "ltogi2", "mati2", "mati3", "right1",
         "right2", "rtogi1", "rtogi2", "sleep1", "sleep2", "up1", "up2", "upleft1", "upleft2",
         "upright1", "upright2", "utogi1", "utogi2"]


def xbm(kind, name):
    suffix = "" if kind == "neko" else f"_{kind}"
    drawing = Image.open(UNIX / "bitmaps" / kind / f"{name}{suffix}.xbm").convert("1")
    mask_kind = kind if (UNIX / "bitmasks" / kind).exists() else "neko"
    mask_suffix = "" if mask_kind == "neko" else f"_{mask_kind}"
    mask = Image.open(UNIX / "bitmasks" / mask_kind / f"{name}{mask_suffix}_mask.xbm").convert("1")
    out = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    for y in range(32):
        for x in range(32):
            if drawing.getpixel((x, y)):
                out.putpixel((x, y), (0, 0, 0, 255))
            elif mask.getpixel((x, y)):
                out.putpixel((x, y), (255, 255, 255, 255))
    return out


def ink(image):
    return [image.getpixel((x, y))[3] > 0 and image.getpixel((x, y))[0] < 128 for y in range(32) for x in range(32)]


classic = Image.open(HERE.parent / "oneko.gif").convert("RGBA")
neko = {name: ink(xbm("neko", name)) for name in NAMES}
UNIX_LAYOUT = {}
for (c, r) in CELLS:
    target = ink(classic.crop((c * 32, r * 32, c * 32 + 32, r * 32 + 32)))
    best = max(NAMES, key=lambda name: sum(a == b for a, b in zip(neko[name], target)))
    assert sum(a == b for a, b in zip(neko[best], target)) == 1024, (c, r, best)
    UNIX_LAYOUT[(c, r)] = best


def from_unix(kind):
    sheet = Image.new("RGBA", (256, 128), (0, 0, 0, 0))
    for (c, r), name in UNIX_LAYOUT.items():
        sheet.alpha_composite(xbm(kind, name), (c * 32, r * 32))
    return sheet


def from_breed(path):
    source = Image.open(path).convert("RGBA")
    sheet = Image.new("RGBA", (256, 128), (0, 0, 0, 0))
    for state, cells in ONEKO.items():
        for frame, (c, r) in enumerate(cells):
            bc, br = BREED[state][frame]
            cell = source.crop((bc * 33, br * 33, bc * 33 + 32, br * 33 + 32))
            sheet.paste(cell, (c * 32, r * 32))
    return sheet


def as_is(path):
    image = Image.open(path).convert("RGBA")
    if image.size != (256, 128):
        padded = Image.new("RGBA", (256, 128), (0, 0, 0, 0))
        padded.paste(image, (0, 0))
        image = padded
    return image


def problems(sheet):
    empty = []
    for (c, r) in CELLS:
        cell = sheet.crop((c * 32, r * 32, c * 32 + 32, r * 32 + 32))
        if sum(1 for p in cell.get_flattened_data() if p[3] > 0) <= 30:
            empty.append((c, r))
    return empty


def label(name):
    return name.replace("-", " ").replace("_", " ").title()


groups = {
    "unix": ("Unix oneko", [(k, {"bsd": "BSD daemon"}.get(k, label(k)), lambda k=k: from_unix(k)) for k in ["bsd", "sakura", "tomoyo"]]),
    "spicetify": ("spicetify-oneko", [(k, label(k), lambda k=k: as_is(SPICETIFY / f"oneko-{k}.gif")) for k in ["maia", "vaporwave"]]),
    "nekots": ("neko-ts", [(p.stem, label(p.stem), lambda p=p: from_breed(p)) for p in sorted(NEKO_TS.glob("*.png"))]),
    "onekodb": ("oneko_db", [(p.stem, label(p.stem), lambda p=p: as_is(p)) for p in sorted(ONEKO_DB.glob("*.png"))]),
}
index = {"groups": []}
skipped = []
for group, (title, entries) in groups.items():
    good = []
    for key, name, build in entries:
        try:
            sheet = build()
        except Exception as error:  # a file that can't be read is listed, not shipped
            skipped.append(f"{group}/{key}: {error}")
            continue
        empty = problems(sheet)
        if empty:
            skipped.append(f"{group}/{key}: empty cells {empty}")
            continue
        good.append((key, name, sheet))
    if not good:
        continue
    columns = 8
    rows = (len(good) + columns - 1) // columns
    atlas = Image.new("RGBA", (256 * columns, 128 * rows), (0, 0, 0, 0))
    variants = []
    for i, (key, name, sheet) in enumerate(good):
        x, y = (i % columns) * 256, (i // columns) * 128
        atlas.paste(sheet, (x, y))
        variants.append({"key": f"{group}.{key}", "name": name, "at": [x, y]})
    asset = f"atlas-{group}"
    atlas.save(HERE / f"{asset}.png", optimize=True)
    index["groups"].append({"group": group, "title": title, "asset": asset, "variants": variants})
    print(f"{group}: {len(good)} sheets, {(HERE / f'{asset}.png').stat().st_size} bytes")
# Tora and Dog, the classic Unix pair, as single sheets.
for kind in ["tora", "dog"]:
    from_unix(kind).save(HERE / f"{kind}.png", optimize=True)
(HERE / "variants.json").write_text(json.dumps(index, indent=1) + "\n")
print("skipped:", skipped or "none")
