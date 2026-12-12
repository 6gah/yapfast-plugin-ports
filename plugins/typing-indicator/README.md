# Typing Indicator

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds an indicator on a channel's row in the channel list while someone is typing there: an icon badge with how many, and a tooltip naming them. Choose what shows, which channels and people count, and how long a typist is kept. A port of Vencord's TypingIndicator.

**Port of** [TypingIndicator](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/typingIndicator) (Vencord, by Nuckyz, fawn, Sqaaakoi, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Include the open channel | Switch, on by default. Show the indicator on the channel that is open now. |
| Include muted channels | Switch, off by default. Show the indicator on channels you have muted. |
| Include blocked people | Switch, off by default. Count people you blocked as typing. |
| What the indicator shows | Icon and count / Icon only / Count only (default: Icon and count). The original shows the typists' avatars and animated dots; a channel row here takes an icon badge and words. |
| Icon | Speech bubble / Pencil / Smile / Sparkles / At sign / Bell (default: Speech bubble). The badge's icon while someone types. |
| Colour | Accent / Success / Warning / Link / Muted (default: Accent). The badge's colour, from the theme. |
| Say who is typing | Switch, on by default. The row's tooltip names the typists, as Discord's own line does (up to three, then "Several people are typing..."). |
| Mark the server's tile too | Switch, off by default. A badge on the server in the rail while anyone is typing in it. Not in the original. |
| Keep a typist for (seconds) | slider, default 10. Discord never says someone stopped, so a person counts this long after their last keystroke, or until their message arrives. Discord's own is about 10. |
| Ignore these people | person. Their typing never marks a channel. Not in the original. |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `people.read`: reads people's profiles
- `channels.decorate`: marks, explains or hides rows in your channel list, the people in voice channels and the room in split view, and hears rows you drag beside the conversation

## What differs from the original

- Partly built in: Yapfast already shows Discord's typing dots on a direct message's own row in the DM list (crates/yapfast-iced/src/sidebar/dms.rs) and a typing strip above the composer. This port adds only what is missing: server channels' rows (and, optionally, the server's tile).
- The original draws the typists' avatars (up to three) and Discord's animated three dots after the channel's name. A channel row in Yapfast takes badges (an icon, words, a tone) and a tooltip, not avatars or an animation, so the row gets an icon badge with how many are typing and a tooltip naming them; the avatars and the moving dots can't be drawn there. Indicator mode picks icon and count, icon only, or count only.
- The original's tooltip is Discord's own line (one, two or three names, else "Several people are typing..."); it is the same here, with Typing Tweaks' extra wording left out since that plugin is not part of Yapfast.
- The original also shows the indicator on a thread's spine in the list; Yapfast lists threads as rooms, so a thread's row is marked by the same typing event if it appears in the list.
- The original reads Discord's typing store, which expires a typist after about 10 seconds; the typing event is the same, so a person counts for a hold time (10 seconds by default, 3 to 30) after their last keystroke, or until their message arrives.
- needs-host-API: a separate Ignored list (Discord's ignored relationship) for the original's Include ignored users switch: Yapfast gives plugins only blocked people (people.blocked), so only Include blocked people is here.
- Added: an icon and colour choice (theme tones), a switch for the tooltip, an option to mark the server's tile as well, how long a typist is kept, and people whose typing is never shown.
- Cost: one wake per typing event (they come for every channel the account can read), one rooms.get per marked room every 30 seconds for the muted flag, one people.blocked at start, and a one-second timer only while someone is typing.
