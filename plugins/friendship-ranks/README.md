# Friendship Ranks

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds badges showcasing how long you have been friends with a user for, from Sprout to Besties, on their profile, and optionally after their name on messages and in the member list. The ranks, their days, words and marks are yours to change. When each friendship began is asked of Discord once per friend and kept. A port of Equicord's FriendshipRanks.

**Port of** [FriendshipRanks](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/friendshipRanks) (Equicord, by Samwich, lucabeyer, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Friends In Chat | Nothing / A Friend badge / Their rank (default: Nothing). Show a friend icon on messages from friends. |
| Their rank in the member list | Switch, off by default |
| In the member list, a rank shows as | Its mark and name / Its mark / Its name (default: Its name). Its name alone by default, so a mark like the crown isn't read as Discord's own owner crown beside it. |
| Their rank on their profile | Switch, on by default |
| A rank shows as | Its mark and name / Its mark / Its name (default: Its mark and name) |
| Ranks | A list: Mark, Name, From day, Words. Each from the day a friendship reaches; the highest reached shows. |
| Look up every friend with no date at start | Switch, off by default. The friends list gives most dates; this is one Discord profile request per friend it has none for, 1.5 seconds apart. Otherwise a friend is looked up when they first show on screen. |

## Permissions

- `people.read`: reads people's profiles
- `storage`: keeps its own data

## What differs from the original

- The rank's pictures are the original's (equicord.org's 22 px icons, packed with the plugin); a rank you add or rename has no picture, so it shows as its mark and name.
- A friend's profile gets their rank's picture in the plugin's badge area as it opens (drawn for that person alone), named on hover; a click opens the rank's dialog, as the original's badge does.
- Show Friends In Chat's friend icon is a small Friend badge after the name: Yapfast's author line takes plugin badges as words, not icons.
- When a friendship began comes from the friends list, all at once and kept on this computer; a friend it has no date for is looked up in Discord's profile of them, the first time they show on screen, one at a time 1.5 seconds apart.
- A friendship of exactly a rank's days has that rank (the original's showed none on that day).
- Added: the ranks, their days, words and marks as a list you edit; the rank in chat (a third choice of Show Friends In Chat) and in the member list (its name alone by default, so a crown mark isn't read as Discord's owner crown), as mark, name or both; a Friendship rank row in a person's menu; a count of friends per rank; looking up every friend at once.
