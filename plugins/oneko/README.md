# Oneko

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

The classic Neko cat from oneko.js, 1:1: it runs after your pointer, startles, scratches, gets tired and falls asleep, with the original sprites at 10 frames a second. Pick from 66 cats, dogs and others, or your own sheet. Clicks go straight through it. A port of Vencord's oneko. Sprites: Neko by Masayuki Koba and oneko by Tatsuya Kato; Sakura and Tomoyo skins from Cardcaptor Sakura (CLAMP), drawn by Kiichiroh Mukose and Akihiro Kayama.

**Port of** [oneko](https://github.com/Vendicated/Vencord/tree/main/src/plugins/oneko) (Vencord, by Ven, adryd, GPL-3.0-or-later); [oneko.js](https://github.com/adryd325/oneko.js) (oneko.js (loaded by Vencord), by adryd, MIT); [oneko (Unix) 1.2.sakura.5: tora and dog bitmaps](http://www.daidouji.com/oneko/) (oneko for X11, by Tatsuya Kato, Masayuki Koba (xneko), public domain); [spicetify-oneko (Maia, Vaporwave)](https://github.com/kyrie25/spicetify-oneko) (Spicetify, by kyrie25, maia.crimew.gay, nya.rest, MIT repository; the two sheets' licence unclear); [neko-ts breeds](https://github.com/ABSanthosh/neko-ts) (neko-ts, by ABSanthosh, Neko98 / webneko breed artists, MIT repository; the breeds' licence unclear); [oneko_db (lots-o-nekos)](https://github.com/raynepaws/oneko_db) (lots-o-nekos, by raynepaws, coolesding/onekocord, no licence; unclear); [oneko 1.2.sakura.5: BSD daemon, Sakura, Tomoyo](http://www.daidouji.com/oneko/) (oneko for X11, by Kiichiroh Mukose, Akihiro Kayama, BSD daemon © Marshall Kirk McKusick; Sakura and Tomoyo © CLAMP; unclear). Re-implemented from the original's behaviour; no code of it is used.

Sprites: Neko by Masayuki Koba and oneko by Tatsuya Kato; Sakura and Tomoyo skins from Cardcaptor Sakura (CLAMP), drawn by Kiichiroh Mukose and Akihiro Kayama. The BSD daemon is (c) 1988 Marshall Kirk McKusick. Maia and Vaporwave come from spicetify-oneko, the other breeds from neko-ts and oneko_db; the sheet-by-sheet sources are in sheets/LICENSE-sheets.txt.

## Settings

| Setting | |
| --- | --- |
| Size | integer, default 32. Size in pixels. 32 is the original; other sizes scale its pixels without smoothing. |
| Speed | integer, default 10. Pixels a tick. 10 is the original (nekoSpeed). |
| Fps | integer, default 10. Framerate of your buddy: ticks a second. 10 is oneko.js's pace; Equicord's CursorBuddy starts at 24. |
| Fur Color | string, default #ffffff. Fur hex color for Oneko |
| Outline Color | string, default #000000. Outline hex color for Oneko |
| Petting | Switch, off by default. It can be petted: it takes clicks on itself. |

## Permissions

- `overlay`: draws moving pictures over Yapfast's window; clicks go through them
- `storage`: keeps its own data

## What differs from the original

- Nothing in how it looks or moves: the original sheet (oneko.gif, shipped as an asset under oneko.js's MIT licence, see LICENSE-oneko.js.txt) and oneko.js's logic line by line: sprite coordinates, the 100 ms tick, nekoSpeed 10, the alert before running, the idle animations with their 1-in-200 chance and frame counts, the 48 px distance and the start at 32,32.
- Asleep, it is asked for half as many frames a second (5 at the usual 10 ticks; each sleeping sprite still shows): Yapfast's overlay sends the pointer only with a frame, so 0 would never wake it.
- Added: 66 sheets in four sources (classic Neko, Tora, Dog and Kuroneko; the Unix oneko's; spicetify-oneko's; neko-ts's 35 breeds; oneko_db's 22), your own 256 x 128 sheet, size (scaled without smoothing), speed, Fps (ticks a second, from Equicord's CursorBuddy, 10 by default as oneko.js) and petting. Every sheet is laid out as oneko.gif and checked against oneko.js's sprite map.
- From Equicord's CursorBuddy: Fur Color and Outline Color recolour the chosen sheet as its oneko.js does (pure white to the fur colour, pure black to the outline's), made in the plugin and handed to Yapfast as a picture; at white and black the sheet is drawn as shipped.
- Not here from Equicord's CursorBuddy: its other buddy, Fatass Horse.

## Notes

- Its settings page picks the cat from a tile per sheet (67, by source, with search), each its sitting frame pixel-sharp, the run frame under the pointer; the chosen one is ringed and shown large.
- Unlike the rest of this repository, the logic here is a port of oneko.js's code, not a re-implementation from behaviour; oneko.js is MIT, which GPL-3.0 takes.
- Your own sheet: replace sheets/custom.png in a copy of this folder, load the folder from Settings → Plugins → Advanced, and choose My own sheet. It must be 256 x 128 in oneko.gif's layout; anything else shows the classic cat and says why. A plugin can't draw a picture you pick at run time on the overlay, which takes only the package's own pictures.
- Sheets with an unclear licence (spicetify-oneko's Maia and Vaporwave, neko-ts's breeds, oneko_db's sheets, and the Unix oneko's BSD daemon, Sakura and Tomoyo) are shipped with credit, and will be removed if an author asks. Each one's source is in sheets/LICENSE-sheets.txt.
- 62 sheets are packed eight to a row into one picture per source (a plugin carries at most 32 assets); they come to about 650 KB together.
