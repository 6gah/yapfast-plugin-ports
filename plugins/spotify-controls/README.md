# Spotify Controls

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds a Spotify player above the account panel: the song's cover, title, artists and album, a seek bar, and shuffle, previous, play, next and repeat, as Vencord's SpotifyControls. Control needs Spotify Premium.

**Port of** [SpotifyControls](https://github.com/Vendicated/Vencord/tree/main/src/plugins/spotifyControls) (Vencord, by Ven, afn, KraXen72, Av32000, nin0dev, GPL-3.0-or-later); [SpotifyControls](https://betterdiscord.app/plugin/SpotifyControls) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Use Spotify URIs | Switch, off by default. Open Spotify URIs instead of Spotify URLs. Will only work if you have Spotify installed and might not work on all platforms |
| Previous restarts track | Switch, on by default. Restart currently playing track when pressing the previous button if playtime is >3s |
| Volume step | integer, default 10. How much the volume keybinds change it, in percent. |
| Show the album cover | Switch, on by default. Hover it to see it larger. |
| Show the album name | Switch, on by default |
| Add "by" and "on" | Switch, off by default. Puts "by" in front of the artists and "on" in front of the album. Off, as Vencord's player hides them. |
| Show the seek bar | Switch, on by default. With the time played and the song's length under it. |
| Share button | Switch, off by default. Copies the song's link. Off by default, as BD's small player and Vencord's. |
| Shuffle button | Switch, on by default |
| Previous button | Switch, on by default |
| Pause/Play button | Switch, on by default |
| Next button | Switch, on by default |
| Repeat button | Switch, on by default. Off, then the album or playlist, then the one song. |
| Volume button | Switch, on by default. Shows a volume bar under the buttons. |
| Hide disabled buttons | Switch, off by default. Hides buttons which are unclickable, such as Volume on a phone or a speaker Spotify can't set the volume of. |
| Controls in the voice panel | Switch, off by default. Previous, play and next beside Yapfast's call buttons while you're in a call. |
| Play and next beside the message box | Switch, off by default |
| Show the song in the window title | Switch, off by default |

## Keybinds

- Play or pause (Settings → Keybinds)
- Next song (Settings → Keybinds)
- Previous song (Settings → Keybinds)
- Spotify louder (Settings → Keybinds)
- Spotify quieter (Settings → Keybinds)
- Shuffle on or off (Settings → Keybinds)
- Change repeat (Settings → Keybinds)

## Permissions

- `spotify.control`: sees and controls what your Spotify plays
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `window.title`: adds a few words to the window's title
- `images.web`: shows pictures from the sites it lists
- `open.app`: opens other apps
- `clipboard.write`: copy text to your clipboard when you click something in it
- hosts: `i.scdn.co`

## What differs from the original

- Its player sits above the account panel as Vencord's does, with the same rows; Yapfast names the plugin in a tooltip beside it.
- Show controls on hover isn't offered: Yapfast can't show a part only while the pointer is over it, so the buttons always show.
- Clicking the cover doesn't swap the player for a big cover: resting the pointer on the cover shows it large instead. Clicking the song opens it in Spotify, as clicking Vencord's title does; artist and album links and the right-click copy menus aren't there.
- The volume is a bar under the buttons (the volume button shows it) rather than in the cover's right-click menu.
- Added: keybinds for every control, play/pause and next in the voice panel or beside the message box, the song in the window title, and a setting for each part the player shows.
- Added from BetterDiscord's SpotifyControls: "by" and "on" (off, as Vencord's player hides them), Share (copies the song's link, off as in BD's small player), switches for Previous, Pause/Play and Next, and Hide disabled buttons (a device without a volume, a song without a link).
- Not from BD's SpotifyControls: the Activity Status toggle button (a plugin can't turn activity sharing on or off) and the separate small and big player choices (Yapfast has one player).

## Notes

- Like Vencord's, the player stays while the song is paused (Play, the time frozen) and goes after five minutes paused, or when Spotify shows no song. Discord drops the shared activity on a pause, so Yapfast keeps the last song and asks Spotify's player state what it is.
- Yapfast makes the Spotify calls with the link Discord lends; the plugin never sees a token. Control needs Spotify Premium, and Spotify's refusal is shown as a toast.
- Its own Spotify sign-in (oauth.login) isn't used: Yapfast takes the app's client ID from the manifest, so it needs an app registered by the plugin's author, and the token Discord lends already works.
