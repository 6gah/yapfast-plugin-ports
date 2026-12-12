# Voice Buttons

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Lists the people in your voice call over your account, each with a Message button that opens your DM with them; a People button in the voice panel opens the same list. Yapfast already shows who is muted, deafened, live or on camera (on the call's tiles and in the sidebar's list of the call), so this doesn't repeat it. Yapfast doesn't let plugins mute or deafen people, so those two buttons of the original aren't here: use the person's menu. A port of Equicord's VoiceButtons.

**Port of** [VoiceButtons](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/voiceButtons) (Equicord, by nicola02nb, omaw, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Chat Button | Switch, on by default. Whether you want to display the chat button |
| Show Buttons Self | Display / Hide / Disable (default: Display). Whether you want to display buttons for your own user. Your row never has a chat button here: Yapfast doesn't let a plugin open your DM list, so Display and Disable are the same. |
| Which Name To Show | Both / Global Name / Username (default: Both). Choose whether to show nickname or username in tooltip. |
| Show the call's people over your account | Switch, on by default. Yapfast's sidebar already lists the call. On adds Message buttons over your account, each with a chat button, while you're in a call. |
| Most people shown there | integer, default 8 |
| People button | In the voice panel / In the call's controls / No button (default: In the voice panel). Opens everyone in the call in a dialog. |
| Close the dialog once a DM opens | Switch, on by default |

## Permissions

- `voice.read`: sees your calls
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- No mute or deafen buttons: Yapfast's plugin API has no call that mutes or deafens another person for you (local mute, their soundboard, their video), none that mutes or deafens yourself (voice.set changes devices, volumes and noise suppression only), and no server mute or server deafen. Yapfast's own menu on a person in the call has all of those.
- The buttons aren't on the voice list's rows, where Yapfast has no slot for plugins: the call's people are listed over your account (and in a dialog the People button opens), each with Message.
- Message opens a DM your DM list already has, found by the person's name (a plugin is told a DM's name, not who it is with), so a DM you renamed or never started isn't found: a plugin can't start a new DM, and you're told to use their menu's Message instead.
- Your own row has no Message button (the original's opens your DM list, which a plugin can't), so Show Buttons Self's Display and Disable are the same.
- The list over your account is on by default, because Yapfast's sidebar voice rows take no plugin drawing on this host, so the original's buttons on every voice row can't sit on them (needs-host-API: a slot on the sidebar's voice rows). Yapfast's sidebar already lists the people in the call and their menu has Message; turn the list off if that is enough.
- Only the call you're in is listed, not the people of other voice channels in the sidebar.
- The settings about mute and deafen (Show Mute Button, Show Deafen Button, Mute Soundboard, Disable Video, Use Server, Server Self) have nothing to act on, so they aren't offered.
- Yapfast already shows who is muted, deafened, sharing or on camera, on the call's tiles and beside each person in the sidebar's list of the call, so this port's rows carry only the name and Message and don't repeat it. What it adds is the Message button on each person of your call, the list over your account and the People dialog.
- A row's actions sit at its end, so the original's Button Position (the buttons before or after the name) isn't offered.
- The settings page groups the original's settings under Buttons and the port's own under Over your account and People dialog.
