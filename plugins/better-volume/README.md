# Better Volume

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Type an exact volume for someone in your call, or for their stream, from their menu. Yapfast's own sliders (up to 400 percent) stay as they are; this adds the number field and keeps your values for the next call. A port of BetterDiscord's BetterVolume.

**Port of** [BetterVolume](https://github.com/Zerthox/BetterDiscord-Plugins/tree/master/src/BetterVolume) (BetterDiscord, by Zerthox, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Set saved volumes again | Switch, on by default. Yapfast doesn't keep volumes a plugin sets. On sets the numbers you typed again when they are in your call, unless you moved that person's slider in Yapfast since (then the slider wins and the number is forgotten). |

## Permissions

- `storage`: keeps its own data
- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you

## What differs from the original

- Yapfast already has per-person volume: a person's menu in a call has User volume and Stream volume sliders that go up to 400 percent (crates/yapfast-iced/src/call/popups/person.rs:231-247, crates/yapfast-core/src/volume.rs:21). This port adds only what is missing: a number field, as the original's.
- The original puts its number field under the slider inside the person's menu. Yapfast's menus take plugin rows, not fields, so Set User Volume and Set Stream Volume rows open a small dialog with a number field (0-400, with - and +), Reset and Done. A typed number is set at once, as the original's field does.
- The original lets you type up to 999999 percent because Discord's own slider stops at 200. Yapfast's scale is 0 to 400 percent (the same as its own slider), so a larger number is set to 400.
- The original keeps volumes above Discord's 200 percent and sets them again when Discord's settings sync. Yapfast doesn't keep volumes a plugin sets (it does keep its own sliders' choices), so the port keeps what you typed in its own storage and sets it again when that person is in your call (their stream's number once they stream). If you moved that person's slider in Yapfast since, the slider wins and the saved number is forgotten. The default is nothing to keep, so Reset forgets the number; a stream's default is 54 (Yapfast plays streams quieter than voices), a voice's 100. Set saved volumes again turns this off.
- Both rows can be chosen for anyone, in a call or not; the dialog shows the person's name if they are in your call and "This person" if not. Only if Yapfast refuses the volume read does a toast say so and nothing open.
- needs-host-API: a plugin field inside the person menu next to Yapfast's own volume sliders (so the number field could sit under the slider as the original's does).
