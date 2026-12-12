# Copy Status URLs

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A row in a person's menu that copies the links of what they're doing: their stream's address and the links in their custom status and activity, and, when you turn them on, their connected accounts' pages and the links in their bio. One link is copied at once; several are listed to copy one or all. A port of Equicord's CopyStatusUrls.

**Port of** [CopyStatusUrls](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/copyStatusUrls) (Equicord, by sadan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| A stream's address | Switch, on by default. Twitch or YouTube, when they're streaming. |
| Links in their custom status and activity | Switch, on by default |
| Their connected accounts' pages | Switch, off by default |
| Links in their bio | Switch, off by default |
| Copy a single link at once | Switch, on by default. Off, even one link is shown in a list first. |
| Say what was copied | Switch, on by default |

## Permissions

- `clipboard.write`: copy text to your clipboard when you click something in it
- `people.read`: reads people's profiles

## What differs from the original

- Not possible here: the original copies an activity button's address (right-click a button such as Watch or Join on someone's activity). Discord sends other people's buttons to a client as labels only and hands the addresses out through an activity metadata request, which Yapfast doesn't make for plugins, so no button address can be copied.
- What it copies instead, from a row in the person's menu: a stream's address, the links written in their custom status and activity, and (when turned on) their connected accounts' pages and their bio's links.
- Their custom status is read from the open conversation's member list, so it counts only for someone in it; their activities are the member list's too, as Yapfast's profile has them.
- Added: the sources as switches, a list to copy one link or all of them, and a toast with what was copied.
