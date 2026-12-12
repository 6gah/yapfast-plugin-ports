# Channel Badges

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds badges to channels in the channel list based on their type: Text, Voice, Category, News, Stage, Forum, Media, threads, plus Locked, NSFW and Rules. Choose which show, what they say and their colours. A port of Equicord's ChannelBadges.

**Port of** [ChannelBadges](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/channelBadges) (Equicord, by creations, thororen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show only one badge per channel | Switch, off by default. Locked, NSFW or Rules first, else the channel's type. Off: all of them (Yapfast draws three badges at most on a row). |
| Follow the theme's colours | Switch, off by default. Badges take the theme's colour for their kind and ignore the colours below. Off uses the colours below, the original's to start with. |
| Badges look like | Solid pill / Tinted / Plain words (default: Solid pill). The original draws solid pills. |
| Name each badge in the row's tooltip | Switch, on by default. "This channel is locked.", "This channel is marked as NSFW.", "This channel is the server rules channel." |
| Show Text badge | Switch, on by default |
| Show Voice badge | Switch, on by default |
| Show Category badge | Switch, on by default |
| Show Announcement badge | Switch, on by default |
| Show Announcement Thread badge | Switch, on by default |
| Show Public Thread badge | Switch, on by default |
| Show Private Thread badge | Switch, on by default |
| Show Stage badge | Switch, on by default |
| Show Directory badge | Switch, on by default |
| Show Forum badge | Switch, on by default |
| Show Media badge | Switch, on by default |
| Show NSFW badge | Switch, on by default |
| Show Locked badge | Switch, on by default |
| Show Rules badge | Switch, on by default |
| Show Unknown badge | Switch, on by default |
| Text badge label | string, default Text |
| Voice badge label | string, default Voice |
| Category badge label | string, default Category |
| Announcement badge label | string, default News |
| Announcement Thread badge label | string, default News Thread |
| Public Thread badge label | string, default Thread |
| Private Thread badge label | string, default Private Thread |
| Stage badge label | string, default Stage |
| Directory badge label | string, default Directory |
| Forum badge label | string, default Forum |
| Media badge label | string, default Media |
| NSFW badge label | string, default NSFW |
| Locked badge label | string, default Locked |
| Rules badge label | string, default Rules |
| Unknown badge label | string, default Unknown |
| Text badge colour | string, default #5865f2. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Voice badge colour | string, default #3ba55d. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Category badge colour | string, default #4f545c. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Announcement badge colour | string, default #faa61a. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Announcement Thread badge colour | string, default #7289da. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Public Thread badge colour | string, default #7289da. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Private Thread badge colour | string, default #7289da. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Stage badge colour | string, default #5865f2. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Directory badge colour | string, default #faa61a. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Forum badge colour | string, default #5865f2. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Media badge colour | string, default #5865f2. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| NSFW badge colour | string, default #e91e63. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Locked badge colour | string, default #b9bbbe. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Rules badge colour | string, default #5865f2. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |
| Unknown badge colour | string, default #747f8d. A hex colour such as #5865f2: the original's colour for it to start with. Empty takes the theme's colour for it. |

## Permissions

- `servers.read`: reads server details
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation

## What differs from the original

- Yapfast sends a plugin a channel's kind (rooms.list `kind`: text, voice, stage, announcement, forum, media, rules, thread, category, host-r20), whether it is NSFW or locked, a server's rules channel (servers.details) and who is in a voice channel, so the Text, Voice, Stage, News, Forum, Media, the thread, NSFW, Rules and Locked badges show as the original's do. Discord's Directory and private threads aren't told apart (a thread is marked as a public thread; no directory channel is listed), so those two badges are kept in settings and show nowhere. Archived threads are never listed, so the original's Archived badge has nothing to go on.
- Yapfast's channel list already shows an icon for a channel's kind (text, voice, announcements, rules, NSFW, locked); these badges add the words and the colour, as the original's do.
- Category rows take no badges (needs-host-API: ui.mark_row badges on a category's id; it takes a name only), so the Category badge is kept in settings and shows nowhere yet. A thread's row is marked like a channel's only if Yapfast lists the thread in rooms.list, which was not checked.
- The original draws solid pills in fixed colours at the row's end (white words, 12 px bold, radius 20 px); here a badge is Yapfast's own channel badge. Its colour setting starts at the original's colour for that kind (a hex you can change), and 'Follow the theme's colours' (or an empty colour) takes the theme's colour for its kind instead (accent, success, warning, danger, muted). Badges look like (solid, tinted, plain) is new.
- Only the open server's channels are marked, and again when another server opens (Yapfast keeps at most 4096 marks), so there is no cost for the servers you are not in. Yapfast draws at most three badges on a row from one plugin, so a locked NSFW rules channel loses its last badge unless Show only one badge per channel is on.
- Hover words: the row's tooltip names each badge, using the original's titles for Locked, NSFW and Rules; a type badge says what its label says. A switch turns the tooltip off (the original always has it).
- The original's settings are all kept: a show switch, a label and a colour for each of the 15 badges, and Show only one badge per channel. Its restartNeeded is gone, since they apply as soon as they change.

## Notes

- BetterDiscord's BetterNsfwTag (a more noticeable NSFW tag) is covered by the NSFW badge, which works today.
