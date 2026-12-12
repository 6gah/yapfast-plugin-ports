# Image Zoom

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Zoom pictures in Yapfast's viewer with the mouse wheel, the point under the pointer staying put, a drag to pan, a zoom speed, a most zoom and the wheel's direction. Another plugin that also sets one of these wins that one. A port of Vencord's ImageZoom (and Equicord's copy).

**Port of** [ImageZoom](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/imageZoom) (Vencord, by Aria, GPL-3.0-or-later); [ImageZoom](https://github.com/Equicord/Equicord/tree/main/src/plugins/imageZoom) (Equicord, by Aria, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Zoom with the wheel | Switch, on by default. The wheel zooms the picture in Yapfast's viewer about the point under the pointer, and a drag pans it. Yapfast's own Zoom button (click to zoom 2.5 times) stays. |
| Invert scroll | Switch, on by default. On, the wheel zooms in when you scroll up (the original's default). Off, it zooms out. |
| How fast the zoom changes | slider, default 0.5. How much one notch of the wheel zooms. 0.5 is Yapfast's own. |
| Most the picture zooms in | slider, default 10. 1 to 50 times. Yapfast's own is 10. |

## Permissions

- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Yapfast already has part of this: its own picture viewer has a Zoom toggle (click zooms 2.5 times about the point clicked) and Zoom In/Out, with drag to pan (docs/client/timeline.md:124-131, iced/image_viewer.rs). So this port adds only what is missing: zooming with the mouse wheel in the viewer, about the point under the pointer, with a zoom speed, a most zoom and the wheel's direction (host ui.media_options viewer_zoom, zoom_speed, max_zoom, invert_scroll). The first plugin to set one of these wins it.
- The original is a lens that follows the pointer over a picture in Discord's viewer (hold to show it, wheel to zoom it, Shift + wheel to resize it). Yapfast's viewer zooms the whole picture instead, and drags pan it, so there is no lens: Square Lens, Lens Size, Nearest Neighbour, Zoom of the lens and Save zoom values have no match and are not settings here. needs-host-API: a lens (a zoom region with a size and shape) over a picture in the viewer or the timeline. needs-host-API: nearest-neighbour scaling for the viewer's picture. needs-host-API: viewer zoom level (a start zoom, and keeping the last zoom between pictures; the viewer starts over at each picture).
- The original's lens also works on GIFs and pictures in the timeline; here only the viewer zooms, since a plugin can't act on a picture's cell in the timeline. needs-host-API: hover or hold zoom on a timeline picture.
- Zoom speed and the most zoom are Yapfast's numbers (0.1 to 5 times, 1 to 50 times); the original's zoom of the lens (1 to 50) is the nearest match, as the most zoom. Invert scroll is on by default, as in the original (wheel up zooms in); the plugin sends the host the opposite, since the host's own invert_scroll turns wheel up into zoom out.
- Added: a switch for the wheel zoom itself, so the plugin can leave Yapfast's viewer as it is.

## Notes

- Open a picture, then use the wheel to zoom and drag to pan. Yapfast's own Zoom button is still there.
