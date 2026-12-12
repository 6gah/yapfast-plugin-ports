# Silent Typing

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Hides that you are typing: the "is typing..." line never goes out. Everywhere, or only in the servers, channels and DMs you pick (or everywhere except them), with a button beside the composer, menu rows, commands and keybinds to hide or show it on the go, and exceptions for a while after you send a message and for the call you are in. A port of Vencord's and Equicord's SilentTyping and BetterDiscord's InvisibleTyping.

**Port of** [SilentTyping](https://github.com/Vendicated/Vencord/tree/main/src/plugins/silentTyping) (Vencord, by Ven, Rini, ImBanana, GPL-3.0-or-later); [SilentTyping](https://github.com/Equicord/Equicord/tree/main/src/plugins/silentTyping) (Equicord, by Ven, Rini, ImBanana, Etorix, GPL-3.0-or-later); [InvisibleTyping](https://github.com/Strencher/BetterDiscordStuff/blob/master/InvisibleTyping/InvisibleTyping.plugin.js) (BetterDiscord, by Strencher, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Hide that I'm typing | Switch, on by default. The master switch. Off, your typing shows everywhere as usual, whatever the list below says. |
| Show it after I send in a server, for (seconds) | integer, default 0. After you send a message in a server channel your typing shows for this long, so people see that more is coming. 0 never shows it. Where it already shows, this changes nothing. |
| Show it after I send in a DM, for (seconds) | integer, default 0. The same for DMs and group DMs. |
| Always show it in the chat of the call I'm in | Switch, off by default. While you are connected to a voice channel, your typing shows in that channel's own chat. |
| Show the button beside the composer | Switch, on by default. The struck pencil while your typing is hidden in this conversation, the plain pencil while it shows. Its tooltip says why. |
| Clicking the button hides or shows it in | This channel / This server / Everywhere (default: This channel) |
| Rows in the composer's menu | Switch, on by default. Right-click the composer: hide or show your typing everywhere, in this channel or in this server. |
| Say what changed | Switch, on by default. A line at the top when a click, menu row, command or keybind hides or shows your typing. |

## Commands

- `/silenttype value?`: Hide or show that you're typing (default is toggle)
- `/silent-typing toggle? hidden_by_default? button? menu?`: Hide your typing indicator, here or everywhere

## Keybinds

- Hide or show my typing everywhere (Settings → Keybinds)
- Hide or show my typing in this channel (Settings → Keybinds)
- Hide or show my typing in this server (Settings → Keybinds)

## Permissions

- `typing.intercept`: can hide that you're typing
- `messages.intercept`: can change what you send
- `voice.read`: sees your calls
- `servers.read`: reads server details
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `storage`: keeps its own data

## What differs from the original

- Yapfast already has one global switch for this, Settings > Messages > Let others see when you're typing. This port adds what that switch lacks and the originals have: a list of servers, channels and DMs where it hides or shows, a button beside the composer, menu rows, commands and keybinds to flip it on the go, the show-after-sending and in-call exceptions, and a toast saying what changed. Both work together: if either holds your typing back, it stays back.
- Where it hides is one list of servers, channels and DMs picked by name, with a switch for "everywhere except these" or "only in these" (Equicord's Default Hidden with its Enabled and Disabled Locations, Vencord's Show Typing In, InvisibleTyping's excluded channels). Equicord keeps a separate list for each mode; here one list is read both ways, so switching the mode flips what the list means. A DM is picked by the person's name.
- Added: a Clear the list button (InvisibleTyping's Reset Config), keybinds, the toggle on a channel's, thread's, DM's and server's own menus, and a toast saying what changed.
- The button beside the composer is Yapfast's pencil icon (Yapfast has no keyboard or message-with-dots icon), struck and red while your typing is hidden here and plain while it shows. Its tooltip says why, as Equicord's does. One click does the action chosen in settings (this channel, this server or everywhere); Equicord's separate middle and right click actions are the composer's menu rows and the keybinds here, since Yapfast's icon buttons only report a click.
- Equicord's Always show in the connected voice channel's chat follows the call's room. Its temporary show after sending counts from your own sends, which the plugin sees as the message goes out (it never reads other messages).
- /silenttype is Vencord's command and /silent-typing is Equicord's (toggle: global, channel or server, and the button and menu switches). The answer is a private line only you see.
- needs-host-API: a manifest part hide that follows a setting. Equicord's Hide other users' typing above the chat bar, in the members list and in the DM list are not ported: Yapfast can hide its typing strip only for good (ui.parts.hide has no when), and the member list and DM list have no part to hide.

## Notes

- Yapfast stops the typing line before it is sent, so nobody sees it. Your messages go as they were.
- It needs the messages.intercept permission only to notice when you send (for the show-after-sending window); it never changes a message.
