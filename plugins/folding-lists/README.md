# Folding Lists

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Folds the channel list and the member list out of the way until the pointer is on them, so the chat gets most of the window. The channel list keeps a 34 px sliver of its rows' icons beside the rail (unread and mentions, DM pictures, who's in voice channels, the server's icon), the member list a 56 px column of faces; rest the pointer on one and it unrolls over the chat, staying while the pointer goes back over the rail, and folds again when it leaves. A pin at the top of each keeps it open, beside the chat, through restarts, and Ctrl+Shift+B pins the channel list. A port of Yapfast's own folding panels (not a Vencord plugin).

**Port of** [Folding panels (Yapfast)](https://github.com/yapfast/yapfast/pull/119) (Yapfast, by 6gah, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Fold the channel list | Switch, on by default. The channel list folds to a 34 px sliver of its rows' icons beside the server rail, and unrolls to its full width over the chat while the pointer is on it. |
| Fold the member list | Switch, on by default. The member list folds to a 56 px column of avatars at the right, and unrolls leftward over the chat the same way. |
| Open delay | slider, default 120. How long the pointer rests on a folded list before it unrolls, in milliseconds, so passing over one doesn't flicker. |
| Close delay | slider, default 300. How long after the pointer leaves an unrolled list it folds again, in milliseconds. |
| Shadow while open | Switch, on by default. A list unrolled over the chat casts a soft shadow on it. A pinned one never does, since nothing lies over the chat. |
| Show unread and mentions on folded icons | Switch, on by default. An unread channel's icon is bright, with the unread notch at the sliver's edge, and mentions count on the icon's corner. |
| Show who's in voice channels when folded | Switch, on by default. Up to three faces of who's in a voice channel stack under its icon, then +N, with a red dot on anyone streaming. |
| Show the server's icon when folded | Switch, on by default. The server's icon, or the logo on the DM home, stands where the list's header was. |
| Keep-open pin | Switch, on by default. A pin at the top of each unrolled list keeps it open, taking its room beside the chat, until unpinned; pins stay through restarts. |
| Extra animations | Switch, on by default. The lists slide as they unroll and fold. Off, they snap. |

## Keybinds

- Pin the folding channel list open, or let it fold (Settings → Keybinds)

## Permissions

- `storage`: keeps its own data
- `servers.read`: reads server details
- `ui.modify`: can change Yapfast's interface
- `keybinds`: offers actions you can bind to keys; it never sees your keys

## What differs from the original

- A plugin, not part of Yapfast: the folding is Yapfast's own (ui.fold_panes), which does the hover, the delays, the sliver, the slide and the pins; the plugin asks for it with your settings and keeps the pins.
- Fold the channel list and Fold the member list are on by default here (the pull request's are off): installing and enabling the plugin is the opt-in. Turn both off and the plugin does nothing.
- Not ported: the account panel as a pill in the rail, with the call's controls sliding out beside it (the pull request's 'Account panel as a pill when folded'). Yapfast has no host API for it, so the account panel and the call's dock fold with the channel list and come back at its foot while it is unrolled. The setting is left out, as it would do nothing.
- The settings are on the plugin's page, not in Appearance > Side panels; pins are kept in the plugin's own storage (pin_channels, pin_members), not layout.json.
- Ctrl+Shift+B is a keybind of Settings > Keybinds that works inside Yapfast's window (scope: window), suggested at first and changeable there, rather than a fixed key.
- Extra animations is the plugin's own switch for the slide (250 ms, or a snap); Yapfast's other motion stays as Yapfast's settings have it.
- Not ported: the member list staying open under the card of someone clicked in it, and the channel list staying open under a device menu opened from it (that menu belongs to the account pill).
- A theme that shows a server tree in place of the channel list, or hides or moves the member list to the left, keeps that pane as it is: Yapfast refuses to fold it and the plugin says so in its log.
- The two delay sliders move in 10 ms steps (the pull request's in 50): Yapfast's sliders hold their default on a step, and the pull request's open delay is 120 ms.

## Notes

- The folding panels of Yapfast's own pull request #119 are owner work (written for the Slint client), so this port follows that pull request's wording and defaults: 34 px and 56 px slivers, 120 ms and 300 ms delays, a 250 ms slide, the shadow, the sliver's marks and the pin.
