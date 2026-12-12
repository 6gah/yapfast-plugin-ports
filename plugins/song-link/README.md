# Song Link

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Under a Spotify, Apple Music, YouTube Music or Tidal link, shows buttons that open the same song on the other streaming services, found through song.link. /songlink looks any music link up. Heads up: each link you see is sent to song.link to be looked up. A port of Equicord's SongLink.

**Port of** [SongLink](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/songLink.desktop) (Equicord, by nin0dev, NassCT, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| User country | string, default US. Country used for lookup (Two letter country code) |
| Include metadata | Switch, on by default. Include the track title and artist name as a header. |
| Amazon Music | Switch, on by default. Show if available |
| Spotify | Switch, on by default. Show if available |
| Open Spotify in the desktop app | Switch, on by default |
| iTunes | Switch, on by default. Show if available |
| Open iTunes in the desktop app | Switch, on by default |
| Apple Music | Switch, on by default. Show if available |
| Open Apple Music in the desktop app | Switch, on by default |
| YouTube | Switch, on by default. Show if available |
| YouTube Music | Switch, on by default. Show if available |
| Google | Switch, on by default. Show if available |
| Google Music | Switch, on by default. Show if available |
| Pandora | Switch, on by default. Show if available |
| Deezer | Switch, on by default. Show if available |
| Tidal | Switch, on by default. Show if available |
| Amazon Store | Switch, on by default. Show if available |
| SoundCloud | Switch, on by default. Show if available |
| Napster | Switch, on by default. Show if available |
| Yandex | Switch, on by default. Show if available |
| Spinrilla | Switch, on by default. Show if available |
| Audius | Switch, on by default. Show if available |
| Audiomack | Switch, on by default. Show if available |
| Anghami | Switch, on by default. Show if available |
| Boomplay | Switch, on by default. Show if available |
| Bandcamp | Switch, on by default. Show if available |
| Open every service in its desktop app | Switch, off by default. Also the services without their own switch above, when song.link knows their app's address. |

## Commands

- `/songlink url`: Find a music link on the other streaming services

## Permissions

- `messages.read`: reads your messages
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `open.app`: opens other apps
- `storage`: keeps its own data
- hosts: `api.song.link`

## What differs from the original

- The card's headphones icon is Yapfast's own headphones icon before the title, in the heading's ink.
- Buttons carry the service's name, not its logo, and the settings list has no logo beside each service: Yapfast's switch rows hold no picture.
- A decoration is answered at once, so the lookup runs in the background and the row is decorated again when it arrives; results are remembered between sessions.
- Decorations cover the same four kinds of link the original does (Spotify tracks, Apple Music albums, YouTube Music, Tidal); /songlink takes any music link.
- All 21 of Equicord's services have their "Show if available" switch, on by default as in Equicord; Spotify, iTunes and Apple Music have their "Open in desktop app" switch, and one more switch opens every service in its app.
- Equicord's Google Music is song.link's googleStore links.

## Notes

- song.link allows about ten lookups a minute; after a refusal the plugin waits a minute.
