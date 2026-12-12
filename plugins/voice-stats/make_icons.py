#!/usr/bin/env python3
"""Draws assets/mic.png: the 16 px microphone before the time on a profile (Discord's icon colour, interactive-icon-default
on the profile card). Run: python3 -I make_icons.py"""
import os
from PIL import Image, ImageDraw

S = 8
HERE = os.path.dirname(os.path.abspath(__file__))
INK = "#b5bac1"
im = Image.new("RGBA", (24 * S, 24 * S), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
d.rounded_rectangle([8 * S, 1 * S, 16 * S, 14 * S], radius=4 * S, fill=INK)
d.arc([5 * S, 7 * S, 19 * S, 20 * S], 0, 180, fill=INK, width=int(2.2 * S))
d.line([(12 * S, 19 * S), (12 * S, 23 * S)], fill=INK, width=int(2.2 * S))
os.makedirs(os.path.join(HERE, "assets"), exist_ok=True)
im.resize((48, 48), Image.LANCZOS).save(os.path.join(HERE, "assets", "mic.png"))
