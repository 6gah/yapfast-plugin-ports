# Husk

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A button on the message hover bar that reacts with one emoji, a husk by default. Pick any custom emoji from your servers on the plugin's page, give its name and ID, or use a plain emoji. A port of Equicord's Husk.

**Port of** [Husk](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/husk) (Equicord, by nin0dev, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Find In Server | Switch, on by default. Attempt to find emoji of same name in server before using ID in settings (useful if no nitro) |
| Emoji Name | string, default husk. Emoji name (default (from Vencord Server): husk). A plain emoji works too. |
| Emoji ID | string, default 1026532993923293184. Emoji ID (default (from Vencord Server): 1026532993923293184). Empty reacts with the name as a plain emoji. |
| Button Label | string, default Husk. The hover bar button's tooltip: the button is a smile icon, as Yapfast can't draw the husk icon there. |
| Show Husk Button | Switch, on by default. The Husk button on the message hover bar. |

## Permissions

- `messages.send`: can send messages as you
- `servers.read`: reads server details

## What differs from the original

- Find In Server looks for an emoji of the same name among the conversation's server's emoji, as the original does; the plugin's page also picks one from your servers' emoji by its picture, which fills Emoji Name and Emoji ID.
- The button is Yapfast's smile icon (your own words are its tooltip), not the husk icon, which Yapfast can't draw on the hover bar; the message menu has the same action.

## Notes

- The default husk is from the Vencord server; reacting with it needs an account that can use that emoji.
