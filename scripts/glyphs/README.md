# Glyphs for the port icons

Yapfast's own icon set, copied from the client's `crates/yapfast-iced-kit/icons/`
(24 by 24 view boxes, `currentColor` fills). `scripts/icons.py` draws one of them in
white on a rounded square for each port's `icon.webp`; the name in `port.json`'s
`icon.symbol` is the file name without `.svg`. Refresh with
`cp <yapfast>/crates/yapfast-iced-kit/icons/*.svg scripts/glyphs/` when the client adds icons.
