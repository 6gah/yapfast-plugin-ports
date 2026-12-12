# Hop On

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

When someone says something that matches your pattern in the conversation you have open, a toast offers a link to open, a game launcher by default. Yapfast only opens an address on a click, so the plugin offers it instead of opening it by itself. Heads up: it can open any address or app you name below. A port of Equicord's HopOn. Similar: Keyword Notify, Message Notifier.

**Port of** [HopOn](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/hopOn) (Equicord, by ImLvna, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Regular expression | string, default hop on (?:fortnite|fn). Regex to trigger on, matched without regard to case. |
| URL | string, default com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true. URL to open. Its scheme must be https, http, steam, com.epicgames.launcher, spotify, roblox, discord, minecraft, battlenet, origin2 or uplay. |
| Also trigger on your own messages | Switch, off by default |

## Permissions

- `messages.read`: reads your messages
- `open.app`: opens other apps
- `people.read`: reads people's profiles
- `servers.read`: reads server details

## What differs from the original

- The original opens the address on its own. Yapfast hands an address to the system only after a click, so a toast (who said it, what the button opens) offers an Open button instead.
- Blocked people are skipped as in the original (people.blocked, read when the plugin starts and again when a message matches).
- The address must use a scheme the manifest lists (https, http and a few game launchers), since an app can only be opened through listed schemes.
- Added: an option to trigger on your own messages too.

## Notes

- The original skips blocked people; this port doesn't know who you blocked, so it matches every message that arrives in the open conversation.
