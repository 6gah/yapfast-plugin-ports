# File Pills

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A bare link to a file sent on Discord (a cdn.discordapp.com or media.discordapp.net attachment address) shows as the file's name, a link of its own, instead of the long address. A port of Yapfast's file link pills.

**Port of** [File link pills (invite cards, file link pills, embed fold and mentions, reply hover, image viewer through the conversation)](https://github.com/yapfast/yapfast/pull/342) (Yapfast, by 6gah, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show spaces and accents as typed | Switch, off by default. Discord's address spells a name's spaces and accents as %20 and the like; the pill shows the name as the address spells it unless this is on. |

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you

## What differs from the original

- The PR draws the link as a pill of the mention colour with Discord's outline paperclip (Lucide's) and the file name. A plugin can't set a link's look: this port shows the file's name as a link of its own, in the colour and style of any masked link. needs-host-API: link pill (a link run drawn as a mention-style pill with a kit icon before it, or `marks` that may dress a link).
- No paperclip: the decoration `pictures` take Discord CDN addresses or custom emoji only, so Yapfast's own icon cannot sit before the name, and a typed emoji would break the native look, so the clip is left out. needs-host-API: native icon in decoration pictures.
- The PR's pill is a bare link: a click opens the file as any link. This port's name is a masked link, so a click asks before it leaves, as every masked link does.
- An address that also appears inside a masked link, a code span, a spoiler or both bare and in angle brackets in one message is left as it is, because a decoration replaces every appearance of its words and would break the masked one. The PR pills each bare link on its own.
- The name is shown as the address spells it (percent codes and all), as the PR does; added: a switch that shows %20 and the like as the characters they spell.
- Only the file pill of the PR is ported. The invite cards are the Invite Cards port; file cards, embed folds, reply hover and the image viewer are core Yapfast.
