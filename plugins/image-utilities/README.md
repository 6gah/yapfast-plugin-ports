# Image Utilities

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds what Yapfast's picture menu doesn't have: a View row on stickers and Copy link, Open link, View and Save as rows on custom emoji, and an Image details and gallery row on pictures that opens a window with the picture's details, a gallery through the conversation's pictures and a zoom. Yapfast already copies, opens and saves a message's pictures itself. Heads up: saving and viewing read the picture through Yapfast, which hands a plugin 768 KiB at most, so bigger pictures can be copied and opened but not saved here. A port of BetterDiscord's ImageUtilities, trimmed to what Yapfast doesn't do itself.

**Port of** [ImageUtilities](https://github.com/mwittrien/BetterDiscordAddons/tree/master/Plugins/ImageUtilities) (BetterDiscord, by DevilBro, GPL-3.0). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Blur NSFW media | Switch, off by default. Covers pictures posted in age-restricted channels until you click them. Blur NSFW does the same with more choices. |
| Say what happened | Switch, on by default. A short note when a link is copied, a picture is saved or something goes wrong. |
| Image details and gallery | Switch, on by default. A row on a picture's menu that opens the picture in a window with its details and a gallery through the conversation's pictures. Clicking a picture still opens Yapfast's own viewer, with its Save, Copy link and Open link. |
| Stickers | Switch, on by default. View sticker on a sticker's menu. Yapfast's own sticker menu already has Copy link, Open link and Save Image. |
| Custom Emojis/Emotes | Switch, on by default. Copy emoji link, Open emoji link, View emoji and Save emoji as on a custom emoji's menu (right-click a reaction). Yapfast's reaction menu has no rows for emoji pictures. |
| Image details | Switch, on by default. Under the picture in the window: its name, address, size in pixels and bytes, and which one of the gallery it is. |
| Gallery mode | Switch, on by default. Previous and next buttons in the window to go through the pictures of the conversation. |
| Messages the gallery looks through | 25 / 50 / 100 / 200 / 500 (default: 100). How many of the conversation's latest messages are searched for pictures when the window opens. Outside the open conversation Discord answers at most 100. |
| Zoom mode | Switch, on by default. A Zoom slider in the window. |
| Zoom level | slider, default 2. The most the Zoom slider zooms in. Yapfast draws a picture 512 px wide at most, so a big picture stops growing at about 2x. |
| Pixel zoom | Switch, off by default. Draws the picture with sharp pixels, as ImageUtilities' Pixel Lens does, instead of smoothing it when it grows. |
| Resize in the image window | No Resize / Resize to Original Size / Resize to Window Size (default: No Resize). How big the picture opens: Yapfast's usual small size, its own size, or as big as the window draws pictures. |
| JPEG | Switch, on by default. Include these in the gallery. |
| JPG | Switch, on by default |
| PNG | Switch, on by default |
| GIF | Switch, on by default |
| WebP | Switch, on by default |
| SVG | Switch, on by default |
| Longest saved name | slider, default 35. A saved file's name is cut to this many characters before its extension, as the original cuts it to 35. |
| Name the file by what it is | Switch, on by default. Gives the saved file the extension its first bytes say (a .webp that is really a PNG is saved as .png), as the original does. |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you
- `servers.read`: reads server details
- `media.read`: reads attachments and pictures
- `clipboard.write`: copy text to your clipboard when you click something in it
- `open.app`: opens other apps
- `files.save`: saves files where you choose

## What differs from the original

- Yapfast already does most of the original's picture menu, so this port doesn't: right-clicking a picture in a message or in Yapfast's viewer already offers Copy Image, Save Image (or Video), Copy Link and Open Link (crates/yapfast-iced/src/image_viewer.rs media_rows; docs/chat-ui.md; every picture also has a Save button under the pointer, iced/message/attachments.rs), and clicking a picture opens Yapfast's viewer with its name, its place among the message's pictures, Save and the arrow keys to step through them (on Yapfast's main branch also a Zoom toggle). So Copy Link, Open Link, View Image and Save Image As rows are not added to a picture's menu, and their three switches are gone. It adds only what Yapfast doesn't have: View Sticker on a sticker's menu and the four rows on custom emoji (a sticker is a picture to Yapfast, so its own menu already has Copy Image, Save Image, Copy Link and Open Link: image_viewer.rs media_rows; a reaction's emoji menu has none, message/reaction_chips.rs), and one row on a picture, Image Details and Gallery, that opens the plugin's window with the picture's size in pixels and bytes and its address, a gallery through the conversation's pictures (Yapfast's viewer steps through one message's only), a zoom slider, pixel zoom and a resize choice.
- The emoji rows also show on Unicode reactions, where they only say 'That one has no picture'. needs-host-API: menu `when` for custom emoji.
- Yapfast's own picture viewer can't be extended by a plugin, so the original's Gallery, image details, zoom and resize (which it adds to Discord's viewer) live in a window of the plugin's own, opened by Image Details and Gallery on a picture's menu; clicking a picture in a message still opens Yapfast's viewer unchanged. The window has Copy Link, Open Link and Save As buttons for the picture it shows, since a gallery picture may be in another message than the one you opened it from.
- The original's Image Actions submenu is a set of rows on the menu (Copy Image Link, Open Image Link, View Image, Save Image As), each with its own switch. A picture's menu here has one row; an emoji's keeps the four, switched by Custom Emojis/Emotes; a sticker's has View Sticker, switched by Stickers.
- Reverse image search is not drawn here: the Reverse Image Search port already puts a Search row (with ImageUtilities' engines) on the same menus, and avatars, server icons and banners are View Icons' rows, so ImageUtilities' User Avatars, Server Icons and its search engine switches live there.
- Copy Image has no row of its own: Yapfast's picture menu has Copy Image already. (An emoji's picture can't be copied as a picture: needs-host-API: clipboard.write_image, since clipboard.write takes text only.)
- Copy Media Link has no row: Yapfast's picture menu has Copy Link, and an emoji's Copy Link takes off the size and format Discord was asked for, as the original does.
- Zoom is a Zoom slider in the window that grows the picture, not a lens that follows the mouse: a picture cell is drawn 512 px wide at most, so the original's Lens Size, Click to zoom, Zoom Speed and wheel have no match, and Zoom Level is the most the slider zooms in. Pixel Lens became Pixel zoom, which draws the picture with sharp pixels. needs-host-API: a picture cell that can be zoomed and panned by the pointer (crop in the picture's own pixels is there, but the plugin can't know a picture's size on screen). Yapfast's main branch has a Zoom toggle (2.5 times, about the point clicked) in its own viewer; this window's slider is for the plugin's own window, which the gallery and details need.
- Resize in the image window keeps the original's three choices (No Resize, Resize to Original Size, Resize to Window Size) inside the 512 px a picture cell can be. Resize in Messages and Resize Image Embeds have no match. needs-host-API: a size for a message's pictures.
- Show Image Details on Hover (and its delay) has no match: a plugin can't put a tooltip on a message's picture. needs-host-API: tooltip on a message's media.
- The window shows pictures only: videos can't be played in it, so the Gallery Filter lists the six picture types (JPEG, JPG, PNG, GIF, WebP, SVG) and not 3GP to WMV, and a picture Yapfast can't draw shows as its empty frame. needs-host-API: a video cell.
- The gallery goes through the latest 25 to 500 messages of the open conversation (outside the open conversation Discord answers at most 100) (default 100, as the original's first batch is) and doesn't load more at either end; the original searches Discord for messages with pictures around the viewed one, which a plugin can't ask for.
- Save Image As opens the system's save dialog (files.save), so the original's Download Locations (named folders it saves into without asking, with sub-folders) have no match; the dialog picks the folder every time. needs-host-API: files.save with a remembered folder. A file Yapfast hands over to a plugin is 768 KiB at most, so a bigger picture can be copied and opened but not saved. needs-host-API: files.save from a media body.
- Saved files are named as the original names them: the extension its first bytes say (turn off Name the file by what it is to keep the original's), the name cut to 35 characters (Longest saved name). A click too old by the time the bytes arrive turns into a Save As button in a window, since Yapfast only opens a save dialog behind a fresh click.
- Blur NSFW media covers pictures in age-restricted channels with Yapfast's spoiler cover until clicked, not a blur; the Blur NSFW port has more choices.
- Group icons and Stream previews have no row. needs-host-API: a group DM's icon and a stream's preview picture (rooms.get has no icon; stream menus aren't drawn).
- Added: View Sticker on a sticker's menu and the four rows on a custom emoji's menu, a switch for the picture row and for each of those, Say what happened, Pixel zoom, Gallery range, Longest saved name and Name the file by what it is.

## Notes

- Right-click a picture and pick Image Details and Gallery for the details and the gallery. Copy Image, Save Image, Copy Link and Open Link on a picture are Yapfast's own rows.
