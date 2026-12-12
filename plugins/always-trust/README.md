# Always Trust

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A link whose words aren't its address opens at once, without the "Leaving Yapfast" question about where it goes. Yapfast has no dangerous-download popup and shows no extra step when deleting a server, so the original's other two switches have nothing to remove here. A port of Vencord's and Equicord's AlwaysTrust.

**Port of** [AlwaysTrust](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/alwaysTrust) (Vencord, by zt, Trwy, GPL-3.0-or-later); [AlwaysTrust](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/plugins/alwaysTrust) (Equicord, by zt, Trwy, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Open masked links without asking | Switch, on by default. A link whose text isn't its address opens in the browser straight away, with no dialog showing where it goes first. Warning: you won't see where a masked link leads before it opens, which is how a phishing link hides. Another plugin that offers to open a link still makes the question show. |

## Permissions

- `ui.modify`: can change Yapfast's interface

## What differs from the original

- Yapfast opens a plain link at once already and asks only about a masked link (words that aren't the address), so the plugin removes just that question (ui.link_options, ask_masked false). A plugin that offers to open a link (the link_open hook) still makes the dialog show, so its offer is not hidden.
- The original's Remove the Potentially Dangerous Download popup is not there: Yapfast has no such popup, so there is nothing to remove. Equicord's no-type-the-name delete-server option and its are-you-sure dialog are not there either: Delete Server's typed name is Yapfast's own settings dialog, which a plugin cannot change.
- Applies at once when the switch changes; the original needs a restart. Warning added to the setting: a masked link hides where it goes, which is how a phishing link works.
