# Ignore Activities

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Keeps activities off your status. Ignore a whole kind (playing, streaming, listening, watching, competing) or single games and apps, from the list of what Yapfast has seen you run, with a filter list in Whitelist or Blacklist mode. Only what Yapfast publishes as your status is changed: a game still shows as detected. A port of Vencord's IgnoreActivities.

**Port of** [IgnoreActivities](https://github.com/Vendicated/Vencord/tree/ff5810de5ac334c912321d7528d6d923d28c2db5/src/plugins/ignoreActivities) (Vencord, by Nuckyz, Kylie, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Filter list mode | Whitelist / Blacklist (default: Whitelist). Whitelist: the apps on the filter list are never ignored, whatever their kind or the list below. Blacklist: the apps on the filter list are ignored. |
| Ignore all playing activities | Switch, off by default. These are usually game and Rich Presence activities. |
| Ignore all streaming activities | Switch, off by default |
| Ignore all listening activities | Switch, off by default. These are usually Spotify activities. |
| Ignore all watching activities | Switch, off by default |
| Ignore all competing activities | Switch, off by default. These are normally special game activities. |

## Permissions

- `presence.write`: changes your status
- `storage`: keeps its own data

## What differs from the original

- Partly built in: Settings > Games has a Never show as a game list (games only, by executable or name) and Share the game you play. This port adds what it lacks: leaving out whole kinds (playing, streaming, listening, watching, competing), the filter list with Whitelist and Blacklist modes, and ignoring Rich Presence apps by application ID or name.
- The original patches Discord's local activity store and its Registered Games and Activities tabs (a toggle button on each app, a Enable Activity checkbox on a registered game's menu). Yapfast has no such tabs for a plugin to add to, so the lists are edited on the plugin's own page: apps Yapfast has seen published (a list built as they run, with Ignore and Allow again buttons), and an Application ID or name box. Only what Yapfast publishes as your status changes, through the activity_pre_publish hook, as in the original.
- The original's Filter List is a comma separated text box of IDs; here it is a list with Remove buttons and an add box. The original's Import CustomRPC ID button reads the CustomRPC plugin's application ID; a plugin can't read another plugin's settings, so paste it into the add box instead.
- The original also turns Discord's detection back on when a registered game is allowed again; Yapfast's detection is not affected by this plugin (a game stays detected in Settings > Games either way).
- The original drops an ignored game's entry when it is no longer among the games seen; here an entry stays until you remove it.
- The custom status is never touched, as in the original.
