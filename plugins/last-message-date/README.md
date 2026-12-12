# Last Message Date

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows when someone last wrote in this server or DM, on their profile: the date of their last message (a press opens it), the channel it was in and a snippet if you like. It asks Discord's search once when you open a full profile and keeps the answer, because Discord limits searches. A port of BetterDiscord's LastMessageDate.

**Port of** [LastMessageDate](https://github.com/mwittrien/BetterDiscordAddons/tree/master/Plugins/LastMessageDate) (BetterDiscord, by DevilBro, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| On the full profile | Switch, on by default. Look up and show their last message when the full profile (or the profile beside a DM) opens. This is the original's User Profile Modal. |
| On the small card | Not shown / A button to look it up / Look up automatically (default: Look up automatically). The original's User Popouts. Like the original, it searches as soon as a card opens; Discord limits how often it can be searched, so a press-to-look-up button is a choice too. |
| Section title | string, default Last sent Message |
| Date format | Mar 13, 2024 / 13 Mar 2024 / 13 March 2024 / March 13, 2024 / 13.03.2024 / 13/03/2024 (day first) / 03/13/2024 (month first) / 2024-03-13 (default: Mar 13, 2024) |
| Weekday before the date | Switch, off by default |
| Time of day | Date only / 24-hour (14:05) / 12-hour (2:05 PM) (default: Date only) |
| How long ago | Not shown / After the date / Instead of the date (default: Not shown) |
| Name the channel under the date | Switch, off by default. The original names it in a tooltip, which is kept either way. |
| Show the start of the message | Switch, off by default |
| Snippet length | integer, default 80. Characters of the message shown. |
| Keep a lookup for | 5 minutes / 30 minutes / 2 hours / Until Yapfast closes (default: 30 minutes). Opening their profile again within this time shows the kept date and asks Discord nothing. |
| Keep kept dates current | Switch, on by default. A new message from someone with a kept date replaces it, and a deleted last message clears it, as the original does. |

## Permissions

- `people.read`: reads people's profiles
- `messages.search`: searches your messages through Discord's search, as the search box does
- `messages.read`: reads your messages
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- The date defaults to Mar 13, 2024, the style of Yapfast's own Member Since line on the same profile; the other styles are a choice.
- The original adds its section to the user popout and the profile modal and searches Discord as soon as either opens. Discord limits how often an account may search, so here the full profile (and the profile beside a DM) searches once when it opens, the small card searches when it opens too (a Look up press is a choice), lookups are asked one at a time, and each is kept (5 minutes, 30 minutes, 2 hours or until Yapfast closes) so opening the profile again asks nothing.
- The original asks the search for the newest message by the person in the server or in the DM; this does the same through Yapfast's message search (`from:` the person, newest first). In a DM it searches the open conversation; a profile opened with no server and no open DM draws nothing.
- needs-host-API: messages.search include_nsfw. The original asks Discord to include age-restricted channels; Yapfast's search call can't, so a person whose last message is in an age-restricted channel may show an older date or ---.
- The original's section is Discord's own look with a keypad icon; this one is drawn in Yapfast's own profile section style, with a calendar icon, the date as a link that shows the message (as the original's press does) and the channel name (#channel, or Direct Messages) in its tooltip, as the original's icon tooltip does.
- The original keeps its answer from the gateway's message events; so does this (a new message from them replaces the date, a deleted last message clears it), and a setting turns that off.
- The original's date picker (language, order and time of day) becomes a date format choice (seven forms), an optional weekday, 24-hour or 12-hour time, and how long ago, in the computer's time zone. The section title is a setting, where the original's follows Discord's language in 29 translations.
- Added: where it shows (full profile, card: not shown / button / automatic), the channel under the date, a snippet of the message, how long a lookup is kept, and servers and DMs to leave out or to look up only in, picked by name.
