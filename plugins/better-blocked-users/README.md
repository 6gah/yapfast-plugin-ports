# Better Blocked Users

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Search the people you blocked, open their profile without a prompt, copy their names and unblock them, from the plugin's page; a run of blocked messages folds into one line. A port of Equicord's BetterBlockedUsers.

**Port of** [BetterBlockedUsers](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/betterBlockedUsers) (Equicord, by TheArmagan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Group blocked messages | Switch, on by default. A run of blocked people's messages shows as one blocked message line, with how many more hide said under it, as the original groups them. Off, Yapfast shows each on its own line. |
| Search display names | Switch, on by default. A search matches the name the person shows, anywhere in it. |
| Search usernames | Switch, on by default. A search matches the @username, anywhere in it. |
| Search user IDs | Switch, on by default. A search that is a whole user ID finds that person, as the original does. |
| Remember the last search | Switch, on by default. The page opens with the words you last searched for, as the original does until it is reloaded. |
| Order | As Discord lists them / Name, A to Z / Username, A to Z (default: As Discord lists them) |
| People shown at once | slider, default 25. More are shown with See more at the end of the list. |
| Show profile button | Switch, on by default. Opens the person's full profile at once, with no question about it being a blocked account. |
| Show copy button | Switch, on by default. Copies a name or ID, which a row's words can't be selected for. |
| Copy button copies | Username / Display name / User ID (default: Username) |
| Show unblock button | Switch, on by default. Unblocking takes a person off Discord's blocked list at once. |
| Show user IDs | Switch, off by default. The ID goes under each name. |

## Permissions

- `people.read`: reads people's profiles
- `relationships.write`: adds and removes friends, answers friend requests and makes friend invites
- `clipboard.write`: copy text to your clipboard when you click something in it
- `storage`: keeps its own data
- `messages.filter`: can hide messages from you
- `messages.read`: reads your messages

## What differs from the original

- Checked against Yapfast's own features: Settings > Discord already lists Blocked accounts with Unblock, collapses a blocked person's messages (Show it) and doesn't notify; it has no search and no profile button, so the search, profile and copy parts are ported.
- The original changes Discord's own Blocked list in Settings. A Yapfast plugin can't change Yapfast's settings pages, so the same list is drawn on the plugin's own page (Settings > Plugins > Better Blocked Users) with the original's search box, its Show profile button, and Unblock as the built-in list has it.
- Selectable names: Yapfast's text can't be selected, so a Copy button on each row puts the username (or display name or user ID, by setting) on the clipboard.
- Skipping the blocked-profile prompt: Show profile opens the person's full profile at once; Yapfast asks nothing before showing a blocked account's profile.
- Grouping consecutive blocked messages into one row: a decoration sees the row above each message (host-r20), so a blocked person's message that follows another blocked person's row is hidden whole, and the run shows as Yapfast's one 'blocked message' line, with 'and N more blocked messages' said under it once the run is known (one redraw after the rows are first seen). Discord's 'ignored' people have no list in Yapfast, so only blocked people are grouped. Show it on the line shows only the first message of the run.
- Added: which fields a search looks in, the order, how many people show at once, and switches for the profile, copy and unblock buttons and for showing IDs; the last search is remembered (as the original does until reload). The search box can't be typed into by the test harness, so the search match is covered by unit tests only.
