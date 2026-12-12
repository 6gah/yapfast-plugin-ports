# Better Sessions

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Your signed-in devices with their exact last-used time, your own name for each, a NEW mark on ones you haven't seen, and a notification when a new device signs in to your account, checked at start and, if you want, every few minutes. A port of Vencord's and Equicord's BetterSessions. It only reads the list; it never signs a device out.

**Port of** [BetterSessions](https://github.com/Vendicated/Vencord/tree/main/src/plugins/betterSessions) (Vencord, by amia, GPL-3.0-or-later); [BetterSessions](https://github.com/Equicord/Equicord/tree/main/src/plugins/betterSessions) (Equicord, by amia, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Check when Yapfast starts | Switch, on by default. Look at your devices once at start, as the original does, and tell you about new ones. |
| Check in the background | Switch, off by default. Look for new devices every few minutes while Yapfast runs. Each look is one request to Discord. |
| Check every (minutes) | integer, default 20. How often the background check looks. Discord rate-limits requests, so the shorter this is, the likelier it is to be refused; 20 is gentle. |
| Tell me about new devices | Switch, on by default. A notification for each device that wasn't there at the last look. |
| Tell me with | Desktop notification / Toast in Yapfast / Both (default: Desktop notification). A desktop notification, a toast in Yapfast, or both. Clicking either opens the device list. |
| Notification words | string, default New session: $os · $platform · $location. $os, $platform, $location and $name stand for the new device's. |
| Tell me about every device the first time | Switch, on by default. The original tells you about all your current devices the first time it runs. Off, the first look only learns them. |
| NEW mark | Switch, on by default. Mark devices you haven't seen in the list yet. |
| Last used | Ago, exact on hover / Exact date and time / How long ago only (default: Ago, exact on hover). How a device's last-used time is written; the other form shows when you point at it. |
| Clock | 24-hour / 12-hour (default: 24-hour). The exact time as a 24-hour or a 12-hour clock. |
| Location | Switch, on by default. Show where Discord says the device is. |
| Icons | Switch, on by default. An icon for the kind of app or browser, in a tone for its system. |
| Name of an unnamed device | string, default $os · $platform. $os, $platform and $location stand for the device's. |
| Mark after a name you gave | string, default *. Added after your own names so you can tell them from Discord's; empty for none. |
| Forget devices that signed out | Switch, on by default. Drop the names of devices that are no longer on your account. |
| Least seconds between looks | integer, default 60. Opening the list again within this time shows what was seen, not a new request. |

## Commands

- `/sessions`: Open the list of devices signed in to your account

## Permissions

- `account.sessions`: sees the devices signed in to your account and where they are
- `storage`: keeps its own data
- `notifications`: shows notifications

## What differs from the original

- The original changes Discord's own Settings > Devices page (a platform badge on the icon, your name, a Rename button, a NEW tag, exact time on hover). Yapfast has no such page, so the same list is drawn on the plugin's own settings page and in a dialog (/sessions), as Yapfast's own rows: an icon in a tone for the system, the name, a NEW badge, a Rename button, then the system, app, place and last-used time.
- The original's coloured platform logos (Chrome, Firefox, Edge, Safari...) and per-system colours are Yapfast icons (globe for browsers, message for Discord apps, headphones for Discord VR, id for unknown) in a tone per system (Windows accent, Linux warning, Android success, Mac and iOS normal, Horizon link): a plugin draws Yapfast's icons and tones, not its own pictures or colours.
- needs-host-API: account.sessions `current`: the answer has no flag for the device you are using, so it isn't marked. needs-host-API: account.sessions `client_info` extras: only id_hash, last_used, os, platform and location come back, so no logo-level platform detail beyond those names.
- The NEW mark clears the next time the list is opened after it was shown (the original clears it when Settings closes, which Yapfast doesn't tell a plugin).
- The original's notification is permanent and opens Settings > Devices; ours is a desktop notification and/or a toast that opens the device list when clicked.
- The original tells you about every current device the first time it runs, and so does this port; Tell me about every device the first time turns that off, so the first look only learns them.
- Added: notification words with $os/$platform/$location/$name, desktop notification, toast or both, a check at start that can be switched off, the exact time written as how long ago, exact, or both on hover, 12-hour or 24-hour clock, location and icons on or off, a template for unnamed devices, the mark after your names, forgetting signed-out devices, the least seconds between looks, a /sessions command, a Refresh button and one summary when more than three new devices appear at once.
- Polling is gentle: one request at start, then only the optional background check (default off, every 20 minutes; 3 requests an hour), a refresh at most every 10 seconds, and opening the list reuses a look newer than the gap (60 seconds by default). Renaming is kept in this plugin only; it never changes anything on Discord, and it cannot sign a device out.
