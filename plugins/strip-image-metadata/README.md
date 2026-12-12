# Strip Image Metadata

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Takes the hidden data out of your pictures before they go up: where they were taken (GPS), the camera and the date, XMP, IPTC, comments and PNG text chunks, and anything hidden after the picture. JPEG, PNG, WebP and GIF are cleaned without being decoded or compressed again, so the picture stays exactly as it was. Remove everything, only the location, or be asked about each picture; everywhere or only in the servers, channels and DMs you pick.

**Made for Yapfast.** Written for this repository, GPL-3.0-or-later. Vencord, Equicord and BetterDiscord have no plugin that removes metadata from a picture; the nearest, AnonymiseFileNames (this repository has a port), only renames the file. The formats' rules come from their public specifications: JFIF/JPEG, EXIF 2.32 (TIFF 6.0), PNG 1.2 with the eXIf chunk, the WebP container, GIF89a, XMP, and Adobe's Photoshop resource and IPTC-NAA records.

## Settings

| Setting | |
| --- | --- |
| Remove hidden data from pictures | Switch, on by default. The master switch. Off, pictures go up as they are. |
| What to do | Remove all / Ask me each time / Only the location (default: Remove all). Remove all takes everything out; Only the location blanks where it was taken and leaves the rest; Ask me each time asks for each picture that has something. |
| If I close the question without answering | Remove all / Only the location / Send it as it is / Don't send it (default: Remove all) |
| Keep which way up a photo is | Switch, on by default. A phone photo's rotation is stored as hidden data. Keeping it (alone, nothing else) stops a photo that was taken sideways from arriving sideways. |
| Keep the colour profile | Switch, on by default. The profile says how to show the colours. It says nothing about you, and without it some pictures look different. |
| Remove what hides after the picture | Switch, on by default. Some files carry more after the picture's last byte: a motion photo's video, a second picture. Off, only the metadata blocks go. |
| JPEG | Switch, on by default. Photos from phones and cameras, where location and camera details are kept. |
| PNG | Switch, on by default. Screenshots and drawings: text chunks (an AI picture's prompt), time stamps and EXIF. |
| WebP | Switch, on by default. EXIF and XMP. |
| GIF | Switch, on by default. Comments and XMP. |
| A picture it can't clean | Send it as it is / Send it and warn me / Don't send it (default: Send it and warn me). HEIC, AVIF, TIFF and camera RAW files carry hidden data this plugin can't take out, and so does a damaged file. |
| Show the button beside the composer | Switch, on by default. A shield: red where pictures keep their hidden data. One click turns removing it on or off. |
| Rows in the composer's menu | Switch, on by default. Right-click the composer to turn it on or off, or change what is removed. |
| Say what was removed | Switch, on by default. A line after each picture: "Removed location from photo.jpg". |
| Also say when there was nothing to remove | Switch, off by default |

## Commands

- `/strip-image-metadata value? mode?`: Turn removing hidden data from pictures on or off, or set what goes (default is toggle)

## Keybinds

- Turn removing hidden data from pictures on or off (Settings → Keybinds)
- Change what is removed from pictures (Settings → Keybinds)

## Permissions

- `uploads.intercept`: can read and change files you upload, or send them to another site instead
- `servers.read`: reads server details
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `storage`: keeps its own data

## What it can't do yet

- The plugin chain goes on after this plugin answers hold (host-r20): a plugin later in the chain (Anonymise File Names, Fix File Extensions) still sees the held file and may rename it, and the cleaned copy goes when this plugin finishes, under the name the chain settled on. Which plugin comes first in the chain is Yapfast's order, not a setting.
- needs-host-API: a switch on each pending attachment's own tile. Here the button beside the composer, the menu rows, the keybinds and the command turn it on or off for everything, and the list of places and the kinds of picture decide the rest.
- Only JPEG, PNG, WebP and GIF are cleaned, found by the file's first bytes and never its name. HEIC, AVIF, TIFF, camera RAW, SVG and video are not: a picture of a kind it knows it can't clean (HEIC, AVIF, TIFF, RAW) goes as you chose in A picture it can't clean (send it, send it and warn you, or don't send it), and a file it can't read does too. SVG, BMP and video are left alone without a word.
- The picture is never decoded: a JPEG's scans, a PNG's chunks of the picture (CRC and all), a WebP's picture chunks and a GIF's frames go through byte for byte, so the pixels and the quality are exactly what they were. Checked here by decoding the original and the copy and comparing every pixel.
- A copy is written beside Yapfast's upload folder and uploaded; your own file is never changed. Yapfast keeps a written copy for a day before it deletes it.
- All removes: JPEG's EXIF (GPS, camera, lens, serial numbers, dates, the thumbnail, the maker's notes), XMP, IPTC and Photoshop blocks, comments, JFXX thumbnails, the multi-picture index and other application segments, and what follows the picture's end (a motion photo's video); PNG's tEXt, zTXt and iTXt (an AI picture's prompt), eXIf, tIME, XMP and unknown ancillary chunks; WebP's EXIF, XMP and unknown chunks; GIF's comments and extensions other than the ones that play it. The JFIF header, colour profile and Adobe colour marker stay (the profile can be turned off).
- Only the location blanks, in place and never moving a byte: the GPS part of EXIF (its entry and its values), XMP properties named GPS or Gps and the place names a photo editor writes (city, state, country, location), and IPTC's city, sub-location, state, country and content-location fields. Everything else, including the camera, the date and the thumbnail, stays. A block it can't read is dropped whole, which is more than was asked. A PNG's ImageMagick text copy of EXIF (Raw profile type) and a GIF XMP extension with a place in it are dropped whole too; EXIF inside a camera's maker notes isn't looked into.
- The rotation of a photo (EXIF Orientation) stays by default, as a block with nothing else in it, so a photo taken sideways doesn't arrive sideways. Turn it off to remove it too.
- Ask me for each picture reads the file once to see what it holds, and only asks when it holds something; a picture with nothing to remove is sent without a question. The question can be closed: what that does is a setting.

## Notes

- The picture waits in the composer as "working on" until its copy is ready. A phone photo takes a moment; a very large one a few seconds (it works in pieces of 128 KB so Yapfast stays smooth).
- Removing metadata does not hide what is in the picture itself: a face, a street sign, a screen. A picture's name can say as much too; Anonymise File Names renames files.
- Yapfast's own Settings has nothing that cleans pictures before they upload (checked), so nothing here repeats it.
