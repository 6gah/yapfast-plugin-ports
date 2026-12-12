# Shortcut Screenshare Screen

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Start and stop a screenshare of a screen, a camera or the game you are playing from keyboard shortcuts, switch between them, and turn the share's sound on and off, while you are in a call. A port of ShortcutScreenshareScreen for BetterDiscord. Similar: Instant Screenshare.

**Port of** [ShortcutScreenshareScreen](https://github.com/nicola02nb/BetterDiscord-Stuff/blob/e1a7fe7fe99567b5b74e60d3decc8f31eb2a9704/Plugins/ShortcutScreenshareScreen/ShortcutScreenshareScreen.plugin.js) (BetterDiscord, by nicola02nb, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Default display | string. Part of the name of the display to share, any case. Empty shares the whole screen. On Wayland the system's own dialog opens each time a share starts and picks the screen. |
| Default device | string. Part of the name of the camera or capture card to share, any case. Empty takes the first one. |
| Share audio | Switch, on by default. If on, the share's sound is shared: everything for a screen, the game's own for a game. Changing it while you share updates the share. |
| Keybind behavior if already streaming | Stop stream / Toggle source (default: Stop stream). What happens when a share key is pressed while you already share. |
| Show toasts | Switch, on by default. If on, a toast is shown when the stream is started, switched, updated or stopped. |

## Keybinds

- Toggle stream screen (Settings → Keybinds)
- Toggle stream device (Settings → Keybinds)
- Toggle stream game (Settings → Keybinds)
- Stop stream (Settings → Keybinds)
- Toggle switch source (Settings → Keybinds)
- Toggle audio (Settings → Keybinds)

## Permissions

- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `activity.read`: sees which game you're playing as you start and stop it, even when you hide it
- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you
- `voice.screen`: can share your screen or a window in calls without asking you each time; you're asked the first time
- `voice.camera`: can turn on your camera in calls without asking you each time; you're asked the first time

## What differs from the original

- The original's seven keys are recorded on its own settings page. Here six of them are Yapfast keybinds (Settings > Keybinds, under Shortcut Screenshare Screen), bound there and shared with Yapfast's own conflict check; the settings page has a button that opens that page. They work at once, with no restart.
- Not ported: Disable Preview and the Toggle Preview key. Yapfast has no call that turns the share's preview in the call on or off (voice.go_live takes a source, a sound, a size and a rate only), so the switch and the key would do nothing. needs-host-API: voice.go_live preview flag ({ preview?: bool })
- Default Display and Default Device are text boxes with part of a name (any case), not dropdowns of 'Display 1 - name' and the cameras found: a plugin can't list the screens or cameras. Empty takes the whole screen or the first camera, as the original's 'Default' does. On Wayland the system's own dialog opens each time a screen or window share starts and picks the screen, whatever is named. needs-host-API: a list of screens and cameras (voice.sources)
- 'Game' shares the window of the game Yapfast sees you playing (the game_start and game_stop events, from the moment the plugin runs), by its name, with the game's own sound, in place of Discord's running game. A game that was already running when the plugin started is not known until it starts again. With none known the key says 'No available sources to start stream with for type game!', as the original does with none running.
- The original reads which kind of share runs from Discord (whatIsStreaming). Here the plugin remembers the kind it started; a share you started yourself from Yapfast's menu counts as a screen when a key switches its source.
- Share audio is 'all' sound for a screen and the game's own for a game, as 'sound: true' shares the game's sound in Discord; a camera is asked for no sound. Changing Share audio on the page while you share, or the Toggle audio key, starts the same share again with the new sound, as the original's updateStream does.
- The toasts say what the original's toasts say, as Yapfast's corner toasts with an icon in place of the type's colour. A permission refusal is always said, even with Show toasts off, since the share doesn't start.
- Sharing needs Yapfast's voice.screen permission (voice.camera for a camera or capture card), shown in red at install; the first share asks you once, and the answer is kept (Revoke on the plugin's page). Seeing the game needs activity.read. The original runs inside Discord and asks nothing.
- Cost: one voice.state read and one voice.go_live or voice.stop_live per key press, nothing while idle.
