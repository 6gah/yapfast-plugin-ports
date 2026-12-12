# Reveal All Spoilers

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Click a message while holding Ctrl and every spoiler in it is uncovered at once, spoiler text and spoiler pictures alike; with Shift too, every spoiler on screen in that conversation. Yapfast already uncovers one spoiler when you click it and covers it again when you switch conversation, so this adds only the reveal-all. Yapfast treats a click on a spoiler as its own click, so hold the key and click the message beside the spoiler. A port of Vencord's and BetterDiscord's RevealAllSpoilers.

**Port of** [RevealAllSpoilers](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/revealAllSpoilers) (Vencord, by whqwert, GPL-3.0-or-later); [RevealAllSpoilers](https://github.com/Equicord/Equicord/tree/main/src/plugins/revealAllSpoilers) (Equicord, by whqwert, GPL-3.0-or-later); [RevealAllSpoilers](https://github.com/mwittrien/BetterDiscordAddons/blob/c561c50fadf8ce7e7862e6a090e48196f6069b9b/Plugins/RevealAllSpoilers/RevealAllSpoilers.plugin.js) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Key to hold | Ctrl / Alt / Super / Cmd (default: Ctrl). Hold it and click a message to uncover all of its spoilers. Ctrl is what both originals use (Cmd on a Mac in Vencord's). |
| Key + Shift uncovers the whole conversation | Switch, on by default. Every spoiler of every message on screen in that conversation. Off, Shift makes no difference. |
| A double-click uncovers a message's spoilers too | Switch, off by default. With no key held. Not in either original. |

## Permissions

- `messages.read`: reads your messages

## What differs from the original

- Yapfast already uncovers a spoiler when you click it, keeps it open while that conversation is shown and covers it again when you switch (docs/discord/messages.md:435-447). This port adds only the reveal-all: a key-click uncovers every spoiler in a message, and key+Shift every spoiler of the messages on screen in that conversation.
- Yapfast sends the plugin a click on a message's row, but a click on a link, button or picture belongs to that element, and a spoiler is drawn as a link, so the key-click has to land on the message beside the spoiler, not on the spoiler itself (the originals take the click on the spoiler). needs-host-API: message_click for a click on a spoiler (a spoiler is a link, so its click is the link's own). Not checked live.
- Also uncovers spoiler pictures and SPOILER_ files of the message, because Yapfast's reveal does what clicking each would; the originals click only the text spoilers on the page.
- BetterDiscord's version skips spoilers inside a reply preview; Yapfast shows a spoiler in a reply as '(spoiler)' text already, so there is nothing to skip.
- Added: a setting for the key (Ctrl, Alt or Super/Cmd; Vencord uses Cmd on a Mac and Ctrl elsewhere), a switch for the whole-conversation reach, and an optional plain double-click.
- Two Ctrl-clicks in a row send a click each; revealing twice is harmless, so there is no waiting for a double-click.
