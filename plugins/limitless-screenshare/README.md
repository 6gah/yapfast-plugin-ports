# Limitless Screenshare

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Go Live at any frame rate from 1 to 120 and at any of Yapfast's resolutions, from one dialog in the voice panel: pick a resolution, type a frame rate or press one of your presets, then Go live. Yapfast's own share menu stops at 60 fps; this adds the rest. Sharing at a high rate needs a fast connection and a strong computer. A port of Equicord's LimitlessScreenshare.

**Port of** [LimitlessScreenshare](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/limitlessScreenshare) (Equicord, by KawaiianPizza, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Max FPS for the range | integer, default 120. The most the frame rate field takes. Yapfast's encoder allows up to 120. |
| Frame rate presets | string, default 15, 30, 60. Numbers separated by commas; each is a button in the dialog. Numbers above the max are left out. |
| Offer 480p | Switch, on by default. Whether the dialog lists 480p as a resolution. |
| Offer 720p | Switch, on by default. Whether the dialog lists 720p as a resolution. |
| Offer 1080p | Switch, on by default. Whether the dialog lists 1080p as a resolution. |
| Offer 1440p | Switch, on by default. Whether the dialog lists 1440p as a resolution. |
| Offer Source | Switch, on by default. Whether the dialog lists Source as a resolution. |
| Starting resolution | 480p / 720p / 1080p / 1440p / Source (default: 1080p). What the dialog starts on when there's no pick to remember. |
| Starting frame rate | integer, default 60 |
| Remember my last pick | Switch, on by default. The dialog opens on what Go live last used. |
| Stream quality button | In the voice panel / In the call's controls / No button (default: In the voice panel). Where the button that opens the dialog sits. |

## Permissions

- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you
- `voice.screen`: can share your screen or a window in calls without asking you each time; you're asked the first time
- `storage`: keeps its own data

## What differs from the original

- Yapfast's own share menu already offers 480p, 720p, 1080p, 1440p and Source at 15, 30 or 60 fps, with no Nitro check (go-live.md; call/popups/share.rs), so the original's unlocking of Nitro-only 1080p/60 isn't needed. This port adds what that menu lacks: any frame rate from 1 to 120 (a typed number and presets of your own).
- It is a dialog opened by a button in the voice panel (or the call's controls), not sliders inside Discord's stream menus: Yapfast's share menu takes no plugin rows. Go live in the dialog shares the screen or window you picked last (on Wayland, what the system's dialog picks); to stop sharing use the call's own control.
- Resolutions are Yapfast's five (480p, 720p, 1080p, 1440p, Source); the original's custom resolution slider (3p up, steps of 1 or 10), its Max Resolution and Round Resolution settings are not offered. needs-host-API: voice.go_live with a free resolution height.
- The settings are max FPS (1 to 120), frame rate presets, which resolutions are offered, a starting resolution and frame rate, remembering the last pick, and where the button sits. The original's resolution and frame rate preset editors are the presets setting and the resolutions switches here.
- Changing the pick during a live share doesn't retune it on the spot (the original does, throttled a second). Yapfast starts a share only when none is running, so while you share the button reads Restart live: it stops the share and starts a new one at the new pick (on Wayland the system asks again what to share). needs-host-API: voice.set_stream_quality (retune a live share without stopping it).
- Sharing at a high frame rate takes a fast connection and a strong computer; the port warns in its dialog and doesn't cap it.
- The button's icon is Yapfast's sparkles: it has no screen-share icon in its plugin set.
- Go live needs Yapfast's voice.screen permission, shown in red at install; the first share asks you once, and the answer is kept (Revoke on the plugin's page).
