# Favorite Anything

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Favourite any message's files, links and GIFs, or the message itself, from its menu, and send them again from a Favourites tab in the emoji picker. Sort them into folders. Yapfast already has a star on GIFs (in messages and the picker) that keeps them in your Discord favourite GIFs, and favourite emoji and stickers, so this adds only what that lacks: folders, and keeping links, files, text and whole messages. A port of Equicord's FavoriteAnything, BetterDiscord's FavoriteMedia and Equicord's GifCollections.

**Port of** [FavoriteAnything](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/favoriteAnything) (Equicord, by Davri, nin0dev, GPL-3.0-or-later); [FavoriteMedia](https://betterdiscord.app/plugin/FavoriteMedia) (BetterDiscord, see the original); [GifCollections](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/gifCollections) (Equicord, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Choosing a favourite | Puts it in the composer / Sends it at once (default: Puts it in the composer) |
| From a message, keep | Its links / Its whole text (default: Its links). Its links, or its text when it has none; or its whole text. |
| Favourite a message's files too | Switch, on by default. Sent again as files, from what Yapfast holds of them. |
| Folder for new favourites | string, default Favourites |
| Most favourites kept | integer, default 300 |
| Newest first | Switch, on by default |
| Prevent adding the same favourite twice | Switch, on by default. Off lets the same link or text be added again, to any folder. |
| Skip deletion confirmation dialogs | Switch, off by default. Remove deletes a favourite without asking first. |
| Show a Copy link button on each favourite | Switch, off by default. Copies the favourite's link or text. |
| Sort folders by | Name / Creation date / Modified date (default: Name) |
| Folder order | Ascending / Descending (default: Ascending) |

## Commands

- `/fav what folder?`: Add a link or text to your favourites

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `storage`: keeps its own data
- `messages.send`: can send messages as you
- `messages.attach`: sends files it makes with the messages it sends, as you
- `media.read`: reads attachments and pictures
- `files.open`: reads files you pick for it
- `files.save`: saves files where you choose
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Yapfast already lets you star a GIF in a message or in the GIF picker and keeps it in your Discord favourite GIFs, and it keeps favourite emoji and stickers in the picker, so this port draws no GIF star and no GIF, emoji or sticker favouriting of its own. It adds only what Yapfast lacks: favouriting any message's links, files and text (or the whole message), and sorting favourites into folders. A GIF's link favourited here goes in a folder of this plugin's own, not into your Discord favourite GIFs.
- Folders come from the folder setting or /fav's folder option; Remove mode deletes.
- A favourited file is sent again as a file, from what Yapfast's picture store holds of it; one it no longer holds needs its message opened first. The tab shows buttons, not thumbnails: a plugin's picture cell takes its own assets or web addresses.
- From GifCollections: Remove asks first (Skip deletion confirmation dialogs turns that off), Prevent adding the same favourite twice (on by default, as Favorite Anything never keeps one twice), a Copy link button, folder sorting by name, creation or change, and Import / Export / Reset collections on the settings page. Its item and collection prefixes and the image for an empty collection don't apply: folders are the plugin's own and the tab draws no pictures.
- Not carried over from FavoriteMedia: its per-type tabs (GIFs, images, videos, audio, files) with their buttons, stars, previews, preview volume and caching; Yapfast's picker gives a plugin one tab and no media previews. Favorite Anything's local thumbnails don't apply either.
- No "Hide favourites already in a folder" (FavoriteMedia's Hide medias already in a category): every favourite here is in exactly one folder, and the tab shows them by folder, so there is no folder-less view to hide them from.
