# Reply Ping Control

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Decide which replies ping their author, person by person and server by server. Yapfast's own Settings > Messages switch and the reply bar's @ already set one default; this adds lists on top: people, and roles, you never or always ping when you reply, replies to bots and to yourself, and people whose replies to you stay quiet (no pop-up, no sound), and where it works (servers, channels, DMs), with the lists picked by name. A port of Vencord's NoReplyMention and Equicord's ReplyPingControl, trimmed to what Yapfast doesn't do itself.

**Port of** [NoReplyMention](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/noReplyMention) (Vencord, by DustyAngel47, rae, pylix, outfoxxed, GPL-3.0-or-later); [ReplyPingControl](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/replyPingControl) (Equicord, by ant0n, MrDiamond, keircn, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Replies to everyone not listed | Keep what Yapfast has / Never ping / Always ping (default: Keep what Yapfast has). What happens to a reply when no list below says otherwise. Keep means Yapfast's own switch and the reply bar's @ decide, as they do without the plugin. |
| Replies to bots | Same as everyone else / Never ping / Always ping (default: Same as everyone else). Bots are told apart from people before the lists are read; a bot you listed by name follows its list. |
| Leave replies to my own messages alone | Switch, on by default. Replying to yourself pings nobody on Discord. On, the plugin does not touch these; off, your lists and the choices above apply to them too. |
| Say when a reply's ping was changed | Switch, on by default. A short line at the top when the plugin turned a reply's @ on or off. |

## Permissions

- `messages.intercept`: can change what you send
- `notifications.intercept`: sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb
- `messages.read`: reads your messages
- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- Yapfast already has the global switch: Settings > Messages 'Mention people you reply to' (reply_ping, default on) and the reply bar's @ On/Off for one reply. So this port has no 'always ping' / 'never ping' master switch of its own except 'Replies to everyone not listed', which defaults to Keep (Yapfast's own switch decides). It adds only the lists: people, roles, bots, your own messages, and where it works.
- Sets the reply bar's @ when a reply starts (reply_start, composer.reply_ping), as Vencord does, and again when you send: a listed person's rule wins over the reply bar's @ for that reply (Vencord only sets the starting state, which you can still flip).
- Incoming replies: 'Don't notify me of their replies' (Equicord's replyPingBlacklist) keeps back the pop-up and sound of a reply to you from the people you pick, through notification_pre_show; the notification itself says who the reply answers, so it works in every conversation. The badge count stays Discord's. 'Always get pinged when someone replies to you' and the whitelist force a ping Discord never raised, and need a host that can raise one. needs-host-API: incoming reply mention rewrite (raise a notification Discord did not).
- Vencord's 'Invert Discord's shift replying behaviour' is not ported: Yapfast has no shift-click Reply; the reply bar's @ switch is the way to flip one reply, and it is already the starting point the plugin reads.
- Vencord's 'Do not ping / Only ping the listed' is two lists here: 'Never ping these people' and 'Always ping these people', plus 'Replies to everyone not listed' (Keep, Never ping, Always ping). Never ping beats Always ping; a person's own entry beats their roles.
- People and roles are picked by name with their avatars and server icons from the friends list, the open conversation's members and the people seen while the plugin runs, not typed as ids. A person who is in none of those cannot be added by id.
- The role lists need the replied-to person's roles in the server (people.member). When Yapfast cannot answer at once, the roles do not count for that reply.
- At reply start and at send, the replied-to message is read from the timeline Yapfast holds (messages.get, answered at once for the open conversation), only to know whether it is a bot. If Yapfast would have to fetch it first, the reply is left as the reply bar has it, because a send hook has 25 ms.
- Added: Replies to bots (Same as everyone else, Never, Always), leave replies to your own messages alone, a line saying when the ping was changed (on by default), the quiet-replies list, and a Where picker (everywhere except, or only in, the servers and channels you pick).
