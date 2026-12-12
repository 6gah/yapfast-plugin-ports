# Invite Cards

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A Discord invite link in a message shows a card under it: the server's icon, name and how many are online and members, with Join (Joined opens the server) and Copy link. An invite that has expired shows Discord's invalid card. A port of Yapfast's invite cards.

**Port of** [Invite cards](https://github.com/yapfast/yapfast/pull/342) (Yapfast, by 6gah, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Cards per message | integer, default 10. A message with more invite links shows this many cards, the first ones. Ten is Discord's own limit. |
| Card for an invalid invite | Switch, on by default. An invite that has expired or never existed shows Discord's "Invalid Invite" card. Off draws nothing for it. |
| Cards on your own messages | Switch, on by default |
| Line over the card | Switch, on by default. "You've been invited to join a server", or "You sent an invite to join a server" on your own messages. |
| Show how many are online | Switch, on by default |
| Show how many members | Switch, on by default |
| Copy link button | Switch, on by default. Copies the https://discord.gg/ link before Join. |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Join opens Yapfast's Join a Server dialog showing the invite (ui.open_invite is the person's own click), and the person joins there; the PR's card joins straight from the button with Discord's location "Invite Button Embed" and shows "Joining...". The card turns to Joined when Yapfast hears of the server (server_join), and Joined opens the server. needs-host-API: discord.join_invite (a join that takes a click on the card and names the "Invite Button Embed" location), with a joining state.
- The card is Yapfast's own embed card under the message (grey bar at its left, at most 432 px wide), not the PR's custom card (sidebar ground, 1 px line, 8 px radius): a plugin's drawing under a message can't set its own frame. The server's icon is the item row's picture with Yapfast's initial tile when it has none, not the PR's 50 px icon with 16 px corners; the online and member counts are one muted line "678 Online · 12,345 Members" without the green and grey dots (a text cell has no dot).
- The placeholder while an invite is looked up is the header "Resolving invite" and a spinner line, not the PR's grey skeleton blocks. The invalid card is the header, a danger-toned "Invalid Invite" heading and the detail line, without the PR's red tile with a DM icon, and says "Ask {sender} for a new invite" with the sender's name the row shows ("Ask the sender" only from a host that doesn't send it).
- Invalid is told from out of reach by the host's own sentence for Discord's 10006 and 50020, "This invite is invalid or has expired." (needs-host-API: discord.invite error code, a field rather than a sentence). Any other failure draws nothing and isn't kept, as in the PR, and is asked again after a minute (the PR asks again when the message next comes on screen).
- Invites are found in Discord's own text of the message (body_raw), so a link inside a masked link ([words](https://discord.gg/x)) gets a card too; a host that sends no body_raw falls back to the text the row shows. Links are matched as the PR's link_code does: http or https, with or without www., discord.gg/CODE and discord.com, discordapp.com, canary. and ptb. /invite/CODE, the host name in any case, codes of 1 to 64 letters, digits and hyphens. Group DM and friend invites show no card, as in the PR, because they aren't discord.gg invite codes the host looks up.
- Each invite is looked up once a session, only for rows on screen (Yapfast asks plugins about visible rows only), as the PR does; the answers are kept in memory (up to 600 invites, a few hundred bytes each), nothing on disk.
- Added: settings for how many cards a message shows (1 to 10), the card for an invalid invite, cards on your own messages, the line over the card, the online count, the member count, and the Copy link button (the PR has a copy button always; this one needs clipboard.write, and the button says Copied for two seconds).
- Not ported from the pull request: the file link pills, file cards, embed fold, reply hover and image viewer changes (separate ports or core), and the PR's Settings > Messages options.
