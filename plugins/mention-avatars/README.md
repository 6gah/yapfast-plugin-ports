# Mention Avatars

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Puts a small round avatar inside each @mention of a person, before or after the name, with their name on hover. Each person's picture is read from what Yapfast knows of them: friends, the people in the open member list, the people who write, and you. Someone it has no picture of can get Discord's default avatar or nothing. A port of Vencord's MentionAvatars.

**Port of** [MentionAvatars](https://github.com/Vendicated/Vencord/tree/main/src/plugins/mentionAvatars) (Vencord, by Ven, SerStars, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Where the avatar goes | Before the name / After the name (default: Before the name) |
| People Yapfast has no picture of | Nothing / Discord's default (default: Nothing). A mention of someone Yapfast knows nothing about (they are in no list you've opened and haven't written) can show Discord's default avatar (not their own), or nothing. |
| Your avatar in mentions of you | Switch, on by default |
| Avatars of bots | Switch, on by default |
| Their name when the pointer is on an avatar | Switch, on by default |
| In your own messages too | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `people.read`: reads people's profiles

## What differs from the original

- A person's picture is whatever Yapfast knows of them (people.get: friends, the open member list, the people who write, you), so a mention of someone it has never seen gets no avatar, or Discord's default one if you choose that.
- No role icons in role mentions: a decoration can set a picture beside a person's mentions only, not a role's.
- Global avatars only, not server avatars, and they don't animate on hover.
- The original's Show @ Symbol setting isn't offered: the mention's words are Yapfast's to draw, and a plugin can't change them.
- Who is mentioned is read from the message's raw text (`<@id>`), not guessed from names, so two people with one name each get their own picture.
- Added: the avatar before or after the name, Discord's default avatar for people Yapfast has no picture of, the name on hover, and leaving out your own, bots' or mentions in your own messages. The settings are grouped under The avatar and Whose mentions.
