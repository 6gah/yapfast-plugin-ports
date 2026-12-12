# Private Notifications

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Hides what your notifications say, so a message never shows on a screen someone else can see. Five levels: show everything, hide the message text, hide the text and who sent it, hide even the server and channel, or don't show it at all. Its own level for chosen servers, channels and DMs, and an option to work only while you share your screen.

**Made for Yapfast.** Written for this repository, GPL-3.0-or-later. Nothing in Vencord, Equicord or BetterDiscord does this; their notification plugins change sounds, titles or when a notification shows, not what it says about a private message.

## Settings

| Setting | |
| --- | --- |
| Private notifications | Switch, on by default. The master switch. Off, notifications say what Yapfast would say, whatever else is set here. |
| What a notification hides | Show everything / Hide the text / Hide text and sender / Hide everything / Don't show it (default: Hide the text). The level for every server, channel and DM with no level of its own below. Hide the text keeps who and where; Hide text and sender keeps only where; Hide everything keeps nothing; Don't show it holds the notification back. |
| When it hides | Always / Only while sharing (default: Always) |
| While I'm sharing my screen | Same as above / Hide the text / Hide text and sender / Hide everything / Don't show it (default: Same as above). A level for places that have none of their own, while you share. The stricter of this and the level above is used. |
| Leave the sender's picture out | Switch, on by default. At Hide text and sender and above: the picture would give the sender away. Yapfast's notifications and other plugins' toasts alike. |
| Other plugins' toasts and notifications too | Switch, on by default. A toast or notification another plugin posts (Toast Notifications, a reminder) is hidden the same way, by the room it is about or the level for everything. |
| Count my camera as sharing | Switch, off by default. Also treat a call with your camera on as sharing. |
| Title when the text is hidden | string, default {title}. {title} is Yapfast's own title, {sender} the name and {place} the channel and server. |
| Words instead of the message | string, default New message from {sender}. Empty shows a blank line. |
| Title when the sender is hidden too | string, default New message in {place} |
| Words instead of the message and sender | string, default Open Yapfast to read it |
| Title when everything is hidden | string, default New message |
| Words instead of everything | string, default Open Yapfast to read it |
| Show the button beside the composer | Switch, on by default. A shield: red while notifications are not private. One click turns private notifications on or off. |
| Rows in the menus | Switch, on by default. Right-click a server, channel or DM to give it the next level, or the composer to turn the plugin on or off. |
| Say what was hidden | Switch, off by default. A line each time a notification or another plugin's toast was changed or held back, naming who it was from. |

## Commands

- `/private-notifications value? level?`: Turn private notifications on or off, or set what they hide (default is toggle)

## Keybinds

- Turn private notifications on or off (Settings → Keybinds)

## Permissions

- `notifications.intercept`: sees your notifications about messages and can change them, add buttons to them, keep them back or show them through Do Not Disturb
- `voice.read`: sees your calls
- `servers.read`: reads server details
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `storage`: keeps its own data

## What it can't do yet

- Toasts and notifications that other plugins make (ui.toast, notify.send) are gated too (toast_pre_show, host-r20): a plugin's toast about a room takes that room's level, any other the level for everything; Hide the text replaces its words, Hide text and sender its title and picture too, Hide everything its source line as well, Don't show it keeps it from showing (the switch Other plugins' toasts and notifications too). This plugin's own toasts are never asked about.
- The sender's picture: at Hide text and sender and above the notification's picture is left out (the answer's avatar, host-r20), a switch.
- An empty title or words show blank (host-r20), so each level's words can be emptied; the defaults say what the originals of this idea say.
- Hide the place needs Yapfast's own title to be in its usual shape (Name in #channel (Server)); a title in any other shape is taken as having no place.
- Only notifications about a message are asked. Calls and friend requests show as Yapfast has them.
- While Do Not Disturb holds a notification back it stays held back, with the private words; one another plugin shows through Do Not Disturb stays shown, but private. This plugin never shows one through on its own.
- Sharing is read from the call panel's state: your screen share, and your camera if you ask for that. A share Yapfast doesn't count as streaming isn't seen.

## Notes

- The message is never touched: only the words of the notification change, and a click on it opens the same conversation. A notification that is hidden still plays its sound unless Yapfast or another plugin quiets it.
- Places are matched by the conversation's id: a channel's own level beats its server's, and a place is on one list at a time.
