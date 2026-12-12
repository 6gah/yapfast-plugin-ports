# Friend Invites

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Make and manage your friend invite links: a list of your codes with Copy, Create and Revoke all on the plugin's page, and /create-friend-invite, /view-friend-invites and /revoke-friend-invites as the original's slash commands. A port of Vencord's FriendInvites and Equicord's FriendCodes. Anyone who opens a friend invite can send you a friend request, so share the link with care.

**Port of** [FriendInvites](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/friendInvites) (Vencord, by afn, Dziurwa, GPL-3.0-or-later); [FriendCodes](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/friendCodes) (Equicord, by HypedDomi, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Copy a new code | Switch, on by default. Put the link of a code you just made on the clipboard. |
| Link form | https://discord.gg/code / discord.gg/code / Just the code (default: https://discord.gg/code). How a code is written when it is shown and when it is copied. |
| Show how often a code was used | Switch, on by default. The uses so far and the most it takes, as Discord counts them. |
| Expires | Time left, exact on hover / Exact time / Time left (default: Time left, exact on hover). How a code's expiry is written; the other form shows when you point at it. |
| Clock | 24-hour / 12-hour (default: 24-hour). The exact time as a 24-hour or a 12-hour clock. |
| Ask before revoking all | Switch, on by default. Revoke all and /revoke-friend-invites ask first, since every link stops working. |

## Commands

- `/create-friend-invite`: Generates a friend invite link.
- `/view-friend-invites`: View a list of all generated friend invites.
- `/revoke-friend-invites`: Revokes all generated friend invites.

## Permissions

- `relationships.write`: adds and removes friends, answers friend requests and makes friend invites
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- Checked against Yapfast's own features: Yapfast has no way to make, list or revoke friend invites (docs/discord/servers.md:221 only says that opening a friend invite in Join a Server is refused, which is the other direction), so the whole plugin is ported.
- The host allows it: friends.invites, friends.invite_create and friends.invites_revoke (relationships.write, the last two behind a click such as a typed command or a button press) are in docs/plugins/abi.md.
- Vencord's three slash commands answer with a bot message in the channel; a Yapfast command can only answer with a line at once, and Discord answers these calls later. So /create-friend-invite shows a toast with the link and copies it, /view-friend-invites opens a Friend codes dialog, and /revoke-friend-invites asks first (unless you turn that off) and then revokes and shows a toast. Command names are written with dashes (create-friend-invite, view-friend-invites, revoke-friend-invites).
- Equicord's FriendCodes draws its list inside Discord's Add Friend page, and so does this: a Friend Codes section on Yapfast's Add Friend page with Create, Revoke all and a Copy button per code. The same list is also the plugin's settings page and the dialog the list command opens. Add Friend does not read the codes by itself (nothing is asked when it shows): press Refresh there.
- Added: copying a new code, the link form (https://discord.gg/code, discord.gg/code or just the code), showing uses, the expiry as time left or exact date (12 or 24 hour), and a question before Revoke all and /revoke-friend-invites (the original revokes at once; turn the setting off for that).
- Asking Discord: the list is read when the plugin's settings page or the list dialog opens and on Refresh, here too (at most one look every 10 seconds); nothing is asked at start or in the background.
- Friend codes let anyone who opens one send you a friend request: share the link with care.
