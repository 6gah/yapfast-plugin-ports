# Signature

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds a signature line to the end of every message you send, with a switch beside the composer, a keybind and a menu row to turn it on and off. Heads up: it signs every message you send while it is on. A port of Equicord's Signature.

**Port of** [Signature](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/signature) (Equicord, by Ven, Rini, ImBanana, KrystalSkull, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Signature | string, default a chronic discord user. What is added to the end of your messages. |
| Header | string, default >. Put in front of the signature; ">" makes it a quote, empty adds nothing. |
| Signing is on | Switch, on by default. Where it starts; the composer switch, the keybind and the menu row change it from then on. |
| Show the composer switch | Switch, on by default |
| Leave one-word messages alone | Switch, off by default |

## Keybinds

- Turn the signature on or off (Settings → Keybinds)

## Permissions

- `messages.intercept`: can change what you send
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `storage`: keeps its own data

## What differs from the original

- The composer switch is the same pen icon both ways, on a red wash while signing is on (the original strikes it through in red: Yapfast has no struck pen icon), and the menu row is on the composer's menu.
- Added: a keybind, a setting for where it starts, and an option to leave one-word messages unsigned.
- A message that already ends with the signature isn't signed twice.
- The menu row is always there: Equicord's switch to leave it out of the chat input menu has no Yapfast equivalent, as a manifest's menu row can't depend on a setting.
