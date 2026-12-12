# Server List Undo

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

After your server list changes (a drag on the rail) a line offers Undo for six seconds, which puts the list back as it was. A folder's menu gets Folder settings: its name and one of Discord's 21 colours. A new folder can take a colour you pick. A port of Yapfast's server list undo and folder settings.

**Port of** [Server list undo and folder settings](https://github.com/yapfast/yapfast/pull/347) (Yapfast, by 6gah, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Offer Undo after the server list changes | Switch, on by default. A line over the conversation for six seconds, with Undo and Dismiss. |
| Give a new folder a colour | Switch, off by default. Discord makes a folder in its default colour. Folder settings changes it later. |
| Colour of a new folder | color, default #5865f2 |

## Permissions

- `servers.read`: reads server details
- `servers.arrange`: uses servers.arrange

## What differs from the original

- Not a Vencord plugin: it is a Yapfast feature of its own, so this follows its pull request. Its Undo line says 'Your server list changed.' with Undo and Dismiss, gone after six seconds, and Undo sends the whole list as it was back once.
- The line is a banner over the conversation (Yapfast's banner strip) with Undo and Dismiss, gone after six seconds, as in the pull request. Undo checks the list first: it is refused, with a note, when a server was joined or left, or when another client changed the list since the one remembered. The pull request's line appears only after the person's own drop on the rail; a plugin hears only that the list changed, so it appears after any change of arrangement, also one made on another device or by Folder settings of another client. A server joined or left is not offered for Undo, and Undo is refused once the set of servers differs.
- Folder settings is a row on a folder's menu, after Yapfast's rows (the pull request puts it after the folder's servers). Its dialog is Yapfast's plugin dialog: Folder name, Folder colour with Discord's 21 swatches (the first is the default and is sent as none), Cancel and Done. A colour another client picked that is none of the swatches shows as a swatch line under them and is kept until one is chosen. Enter in the name field does not save (a plugin gets no submit key); Done does.
- The swatches are small coloured pictures in the plugin's package, drawn as tiles, because a widget can't be filled with a colour. Their colours are Discord's own fixed palette, not the theme's.
- A new folder's colour: the pull request colours a folder made by a drop with the colour its target's icon shows most. needs-host-API: media.dominant_colour (a server icon's most colourful colour); a plugin can't read icon pixels. Instead a setting gives new folders one colour of your pick (off by default, Discord's default colour). A folder made on another device gets it too, and a folder that already exists keeps its own colour.
- The pull request's other changes (a drag held over a closed folder opens it, a folder left with one server goes, the non-snowflake id crash, the rail tile press fix) are core and are not here.
