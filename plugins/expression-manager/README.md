# Expression Manager

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Clone a custom emoji from its right-click menu in a message or on a reaction, or a sticker from its menu, to a server of yours, under a name you choose; upload a picture in a message as an emoji or a sticker; save emoji and stickers to files; copy and open a sticker's or an emoji's link. Discord refuses servers where you can't add expressions. A port of Vencord's ExpressionManager (EmoteCloner).

**Port of** [ExpressionManager](https://github.com/Vendicated/Vencord/tree/main/src/plugins/expressionManager) (Vencord, by Ven, Nuckyz, scattagain, sadan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Copy and open buttons in the clone dialog | Switch, on by default |
| Put the server you cloned to last first | Switch, on by default |
| A cloned sticker's related emoji | string, default 👻. Discord wants one for every sticker; used when the sticker's own isn't known. |
| A toast when a clone is done or fails | Switch, on by default |

## Permissions

- `servers.manage`: can change servers you manage
- `servers.read`: reads server details
- `media.read`: reads attachments and pictures
- `messages.read`: reads your messages
- `files.save`: saves files where you choose
- `clipboard.write`: copy text to your clipboard when you click something in it
- `open.app`: opens other apps
- `storage`: keeps its own data

## What differs from the original

- The menus are the right-click of a custom emoji in a message's text or on a reaction, a sticker's menu and a picture's menu in a message; Yapfast has no plugin rows in the expression picker's, a status emoji's or a forum tag's menu, so an emoji there can't be cloned. A message's emoji needs the Yapfast build that adds the plugin rows to the message menu for an emoji in its text; an older build shows them on reactions only.
- Not here: Edit and Delete of a server's own emoji and stickers, and Remove from Recents. A plugin can add expressions (`discord.add_emoji`, `discord.add_sticker`) but has no call to edit or delete one, nor to read or change the frequently used list.
- The dialog lists the servers you may add expressions to (Create or Manage Expressions, or Administrator, as Yapfast reads your roles; a channel's own rules aren't in it), each as a round 64 px icon from Discord's CDN with its name under it, or its initials in a button, where the original draws the icons alone; a server with no free slot is refused when you pick it, and Yapfast says so.
- An emoji is cloned as Discord keeps it (PNG or GIF); there is no crop or resize step like Discord's Emoji Studio, so a picture over Discord's cap (256 KB for an emoji, 512 KB for a sticker) is refused with its size; a sticker over its cap is asked again at Discord's smaller size first. Lottie stickers can't be cloned, as in the original.
- Copy and open links are rows of the sticker's and emoji's menus, and buttons in the dialog that a setting hides; the original's setting hides its menu rows, which a plugin's fixed rows can't do.
- Added: save the emoji, sticker or picture to a file, upload a picture as a sticker as well as an emoji, the server you cloned to last listed first, and the related emoji a cloned sticker gets when its own isn't known.
