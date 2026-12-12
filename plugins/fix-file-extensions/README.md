# Fix File Extensions

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Renames files with extensions Discord cannot preview (.jpe, .m4v, .bmp and the like) to a format it can, as you attach them. A port of Equicord's FixFileExtensions.

**Port of** [FixFileExtensions](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/fixFileExtensions) (Equicord, by thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Use the built-in list | Switch, on by default. ogg for .ogv .oga .aac .wma and more, jpg for .jpe .bmp .tiff and more, mp4 for .m4v .avi .mkv and more, and so on. |
| Your own extensions | A list: Extension to replace (with the dot), Extension to use instead. Checked before the built-in list. |

## Permissions

- `uploads.intercept`: can read and change files you upload, or send them to another site instead

## What differs from the original

- Added: your own rename rules, and a switch for the built-in list.
- Only the name changes, as in the original; the file itself is not converted.
