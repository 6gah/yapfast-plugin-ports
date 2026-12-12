# Implicit Relationships

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows your implicit relationships: people you've frecently interacted with and don't have a relationship with, from a button at the foot of the server rail or /implicit. A port of Vencord's ImplicitRelationships. Similar: I Remember You.

**Port of** [ImplicitRelationships](https://github.com/Vendicated/Vencord/tree/main/src/plugins/implicitRelationships) (Vencord, by Dolfies, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Sort By Affinity | Switch, on by default. Whether to sort implicit relationships by their affinity to you. |
| Affinity to sort by | Overall closeness / How likely you DM / How likely you call / How likely you talk in servers (default: Overall closeness) |
| Include friends | Switch, off by default |
| How many to show | integer, default 25 |

## Commands

- `/implicit`: Shows your implicit relationships

## Permissions

- `relationships.read`: sees friends being added and removed, friend requests, and who Discord ranks you closest to
- `people.read`: reads people's profiles
- `clipboard.write`: copy text to your clipboard when you click something in it

## What differs from the original

- A dialog from a server rail button or /implicit (a search, "Implicit: N", then the rows), not a section of the Friends tab.
- Names come from people.get, which knows friends and the open conversation's members; anyone else shows by ID. The line under a name is their username, not their status: Yapfast doesn't give a plugin a stranger's presence.
- A row's buttons are Profile, which opens their profile, and Copy User ID, in place of the original's Message and More: a plugin can't open a DM with someone it has no conversation with, or open Discord's user menu.
- Added: which affinity to sort by (overall, DMs, calls or servers), friends included, and how many are shown.
