# Game Activity Toggle

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A button to show or hide the game you're playing, over your account, in the voice panel or in a call's controls, as well as a row in your own menu and a key binding. It remembers its own state because Yapfast can't tell a plugin whether your game is shown. The original's Spotify switch isn't here. Heads up: the enable and disable sounds are Discord's own sound files, which Yapfast can't play for a plugin yet, so they stay silent until it can. A port of Vencord and Equicord's GameActivityToggle and BetterDiscord's GameActivityToggle.

**Port of** [GameActivityToggle](https://github.com/Vendicated/Vencord/tree/main/src/plugins/gameActivityToggle) (Vencord, by Nuckyz, RuukuLada, GPL-3.0-or-later); [GameActivityToggle](https://github.com/Equicord/Equicord/tree/main/src/plugins/gameActivityToggle) (Equicord, by Nuckyz, RuukuLada, GPL-3.0-or-later); [GameActivityToggle](https://github.com/mwittrien/BetterDiscordAddons/tree/master/Plugins/GameActivityToggle) (BetterDiscord, by DevilBro, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Quick Toggle Button | Switch, on by default. A button that shows or hides the game you're playing, lit in red while it is hidden. |
| Where the button goes | Over your account / In the voice panel / In a call's controls (default: Over your account). Over your account is always there, as the original's is next to the mute and deafen buttons; the other two show only in a call. |
| Icon | Gamepad / Eye (crossed out when hidden) (default: Gamepad). Yapfast has no crossed-out gamepad, so the eye icon is the one that changes shape when your game is hidden; a gamepad stays a gamepad and only its colour changes. |
| Red glow while hidden | Switch, on by default. The original lights its button red while your game activity is off. A call's controls light their own colour, so this is for the other two places. |
| Show Quick Toggle Item | Switch, off by default. A Toggle Game Activity row in your own menu (right-click yourself). |
| Say it in a notice | Switch, off by default. A notice on each change. The button already shows it, so this is for the key bindings and the menu row. |
| Play Enable Sound | Switch, on by default |
| Enable Sound | Deafen / Disconnect / Mention1 / Mention2 / Mention3 / Message1 / Message2 / Message3 / Mute / Stream Ended / Stream Started / Stream User Joined / Stream User Left / Undeafen / Unmute / User Join / User Leave (default: Stream Started). Discord's own sound played when your game activity is shown, as Yapfast plays it. |
| Play Disable Sound | Switch, on by default |
| Disable Sound | Deafen / Disconnect / Mention1 / Mention2 / Mention3 / Message1 / Message2 / Message3 / Mute / Stream Ended / Stream Started / Stream User Joined / Stream User Left / Undeafen / Unmute / User Join / User Leave (default: Stream Ended). Discord's own sound played when your game activity is hidden, as Yapfast plays it. |
| Sound volume | slider, default 40. The original plays them at 0.4 (40). |
| Put it back as I left it | Switch, on by default. Sends the last state you chose again as Yapfast starts, as the original does (for up to three days there). Yapfast can't read whether your game is shown, so this keeps Discord and the button the same. |

## Keybinds

- Show or hide your game activity (Settings → Keybinds)
- Show your game activity (Settings → Keybinds)
- Hide your game activity (Settings → Keybinds)

## Permissions

- `presence.write`: changes your status
- `audio.play`: plays sounds and speech
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `storage`: keeps its own data

## What differs from the original

- needs-host-API: discord.get_activity (and a change event): Yapfast can set whether your game is shown (discord.set_activity) but a plugin can't read it, so the button draws the state this plugin last set, kept in storage. It starts as shown and follows only changes made here (button, key bindings, the menu row, the page's buttons); if you change it in Yapfast's own settings or on another device the button is out of step until you press Show my game or Hide my game on the plugin's page.
- needs-host-API: connections.list and a per-connection activity switch (for example discord.set_connection_activity { kind: spotify, enabled }): the original's right-click on the button offers Share Spotify Activity when exactly one Spotify account is connected. A plugin can neither list your connected accounts nor change one, so that menu isn't here.
- needs-host-API: account.actions (an icon button in the account strip beside Mute and Deafen, drawn as Yapfast's own): the original's button sits inside that strip. Yapfast's account.panel slot is a strip of its own above it, so the button gets a row there, pushed to the end so it sits over the mute and deafen buttons.
- In a call's controls Yapfast draws a pressed button as its own live wash and ignores a colour, so Red glow while hidden is offered only for the other two places; there the hidden state is that wash.
- The original's crossed-out gamepad (a red line through the icon) isn't drawn: Yapfast's icon set has no such glyph. The button keeps the gamepad and lights it in the danger tone while your game is hidden (the original's red glow), or you can pick the eye icon, which is crossed out while hidden.
- The Vencord/Equicord Location setting (Next to Mute/Deafen or the Toolbox) became Where the button goes: over your account (always shown, as the original's is beside mute and deafen), in the voice panel, or in a call's controls. Yapfast has no toolbox; a menu row and key bindings cover that use.
- BetterDiscord's Quick Toggle Item (a row in your own user popout) is a Toggle Game Activity row in your own menu; it shows only while your own menu is open on yourself.
- BetterDiscord's one Global Hotkey is three key bindings in Settings, Keybinds (toggle, show and hide).
- BetterDiscord's enable and disable sounds are Discord's own (stream_started and stream_ended by default, played at 0.4); here they are Yapfast's own sounds for those events, played by name with audio.play_builtin as Yapfast plays its own (sound set, theme, Settings > Sounds' volume), at Sound volume (40 by default). The pick-list has the Discord sounds Yapfast has a sound for (join, leave and disconnect, mute and deafen, the messages and mentions, and the stream ones); Discord's other sounds, about 80, have no Yapfast recording. Added: Sound volume, Say it in a notice, the Put it back as I left it switch, and the state buttons on the plugin's page.
- BetterDiscord keeps its remembered state for three days, then reads Discord's own; with no way to read it, the remembered state is kept until you change it (Put it back as I left it, on by default, sends it again as Yapfast starts).
