# Music Rich Presence

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the song you're scrobbling to Last.fm, ListenBrainz or a ListenBrainz-compatible server as an activity on your profile, with its cover, album and buttons. Looks for a new song every 16 seconds, as Vencord's does and nothing while it is hidden. A port of Vencord and Equicord's MusicRichPresence and BetterDiscord's LastFMRichPresence.

**Port of** [MusicRichPresence](https://github.com/Vendicated/Vencord/tree/main/src/plugins/musicRichPresence) (Vencord, by Rini, Ven, angelcube, RuiNtD, blahajZip, archeruwu, GPL-3.0-or-later); [MusicRichPresence](https://github.com/Equicord/Equicord/tree/main/src/plugins/musicRichPresence) (Equicord, by Rini, Ven, angelcube, RuiNtD, blahajZip, archeruwu, GPL-3.0-or-later); [LastFMRichPresence](https://betterdiscord.app/plugin/LastFMRichPresence) (BetterDiscord, by dimden, dzshn, __snaake, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Scrobbler Backend | Last.FM / ListenBrainz / ListenBrainz-compatible (default: Last.FM). The scrobbler backend to use. ListenBrainz-compatible is for a self-hosted server. |
| Username | string |
| API Key | string. Last.fm API key. Not required but highly recommended to avoid rate limiting with the shared key. |
| Instance Base URL | string. The base address of your ListenBrainz instance. |
| Instance API Base URL | string. The base address of your ListenBrainz API. Yapfast asks you to allow it the first time. |
| SoundCloud Authorization Key | string. Optional (BetterDiscord's LastFMRichPresence). With it, a Listen on Soundcloud button is looked up for each new song. |
| Check For A New Song Every (seconds) | integer, default 16. Vencord checks every 16 seconds (the default) and BetterDiscord every 20. A song that goes on playing costs one request each time. |
| Failed Checks Before The Presence Clears | integer, default 1. Vencord clears the presence the first time the service can't be asked (1). A higher number rides out a network blip without the presence flickering. |
| Ask Less Often After A Failure | Switch, off by default. Off, as in the originals: the service is asked at every check. On, each failure in a row skips more checks (up to every 16th) so a service that is down isn't hammered. |
| Count A Scrobble As Playing For (minutes) | integer, default 0. For a service that never says what is playing now, such as Deezer through Last.fm (BetterDiscord uses 7). 0 follows only the now playing mark. |
| Status Name | Use custom status name / Music service name / Use format 'artist - song' / Use format 'song - artist' / Use artist name only / Use song name only / Album name (default: Use custom status name). Show name of song and artist in status name. Music service name and Album name fall back to the custom status text when they are empty. |
| Custom Status Text | string, default some music. You can use the following variables: {artist} | {album} | {title} |
| Use "Listening To" | Switch, off by default. Show "Listening to" status instead of "Playing". |
| Second Line | The artist / Artist and album / The album (default: The artist). What the line under the song's name says. |
| Show Time Played | Switch, off by default. Counts up from when this plugin first saw the song (BetterDiscord does; Vencord doesn't). |
| Show Album Cover | Switch, on by default. Disabling this will display a placeholder. Useful if your music has inappropriate art. |
| When Album Or Album Art Is Missing | Use large scrobbler logo / Use generic placeholder (default: Use large scrobbler logo) |
| Show Scrobbler Logo | Switch, on by default. Show the scrobbler service logo by the album cover. |
| Show Profile Button | Switch, off by default. Show a link to your scrobbler profile. |
| Show Song Button | Switch, off by default. A button to the song's page on the service (BetterDiscord's Add Last.fm button). |
| Show YouTube Button | Switch, off by default. A button to the song on YouTube, from the link on its Last.fm page: one more request for each new song. Last.fm only. |
| Hide With Spotify | Switch, on by default. Hide presence if Spotify is playing. |
| Hide With Any Game | Switch, off by default. Hide presence while Yapfast sees you playing a game. |

## Permissions

- `activity.set`: shows an activity of its own on your profile, which everyone who sees you on Discord sees
- `activity.read`: sees which game you're playing as you start and stop it, even when you hide it
- `spotify.control`: sees and controls what your Spotify plays
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `images.web`: shows pictures from the sites it lists
- `open.app`: opens other apps
- hosts: `ws.audioscrobbler.com`, `www.last.fm`, `lastfm.freetls.fastly.net`, `api.listenbrainz.org`, `musicbrainz.org`, `coverartarchive.org`, `*.archive.org`, `i.ytimg.com`, `api-v2.soundcloud.com`

## What differs from the original

- Equicord's MusicRichPresence is the same code as Vencord's; every option of Vencord's and BetterDiscord's is here except the two named below.
- Clickable links (the song, artist and album names as links) aren't here: needs-host-API: activity.set details_url, state_url and large_url. Its setting is left out rather than shown doing nothing.
- Vencord's choice of what the member list shows (artist, track or nothing) isn't here: needs-host-API: activity.set status_display_type.
- Hide With Spotify follows Yapfast's own Spotify (spotify_state), and Hide With Any Game follows the games Yapfast sees you play (game_start and game_stop); a plugin can't read the other activities on your presence, so another app's listening activity doesn't hide it (needs-host-API: presence.activities).
- Last.fm's logo and the placeholder come from Vencord's Discord application (assets lastfm-small, lastfm-large, listenbrainz-small, placeholder). BetterDiscord's own application and its Platform choice (Last.fm, YouTube, SoundCloud, Deezer as the small icon) aren't used: an activity has one application.
- Added: how often to check (15 to 300 seconds; Vencord checks every 16, the default, and BetterDiscord every 20), Count A Scrobble As Playing For (BetterDiscord's Deezer fix as a setting, 0 to 30 minutes), Second Line (Vencord's artist, or BetterDiscord's artist - album, or the album), Show Time Played (BetterDiscord's timestamp, off), a Now playing row at the top of the settings, and a page with the Last.fm key link.
- Buttons are Vencord's profile button plus BetterDiscord's song, YouTube and SoundCloud ones; an activity takes two, so the first two that apply show. The YouTube button costs one more request (the song's Last.fm page) for each new song and is off here (BetterDiscord has it on).
- A ListenBrainz-compatible server isn't in the manifest's host list: Yapfast asks you to allow it the first time, as it does for any host a plugin didn't name (Vencord asks to change its content security policy and restart).
- Not possible: a plugin can't name a free host for requests in its manifest (needs-host-API: a network host named by a setting), so the dialog above is the way.
- Added: Failed Checks Before The Presence Clears (1 as in Vencord) and Ask Less Often After A Failure (off as in Vencord): ways to ride out a network blip.

## Notes

- Requests: one a check, every 16 seconds by default (about 4 a minute), none while Spotify or a game hides the presence. A new ListenBrainz song without MusicBrainz ids costs up to a MusicBrainz search and two cover lookups, kept 15 minutes; Last.fm with the YouTube button costs one page.
- It reads whether Spotify is playing (Yapfast's linked Spotify) only to hide the presence, which the install review words as seeing and controlling your Spotify.
