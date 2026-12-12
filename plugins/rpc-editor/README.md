# RPCEditor

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Edit what Yapfast publishes for a game or app you are running: change its activity type (playing, streaming, listening, watching, competing), name, details, state, images and timestamps, or hide it, by rules per application. Hiding a game Yapfast detects partly repeats Settings > Games > Never show as a game; what this adds is hiding by rule, matching by name or ID, and covering apps that are not detected games. Use :name:, :details:, :state:, :large_text:, :large_image:, :small_text: and :small_image: to reuse the original text, and null to clear a line. You are responsible for what you publish as your presence: there is no cap on what you can edit, and Discord's rules still apply to it. A port of Equicord's RPCEditor.

**Port of** [RPCEditor](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/rpcEditor) (Equicord, by Nyako, nin0dev, GPL-3.0-or-later); [PresenceForge](https://raw.githubusercontent.com/zrodevkaan/BDPlugins/2212d26fbc1eb36ecb83f94d6da65b7d7d1232bc/Plugins/PresenceForge/PresenceForge.plugin.js) (BetterDiscord, by zrodevkaan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Edit my activities | Switch, on by default. Turn every rule off at once without losing them |

## Permissions

- `presence.write`: changes your status
- `storage`: keeps its own data

## What differs from the original

- Built in already: Yapfast has custom games and a never-show list (Settings > Games), but nothing edits the type or text of an activity it publishes; this port adds only that, through the activity_pre_publish hook.
- Rules are a native list on the plugin's page (one entry per app) instead of Discord-web cards; each entry has an on switch, the app, new type, stream URL, name, details, state, both images and their texts, and switches to hide assets, timestamps or the whole activity.
- Added over the Equicord original: a rule also matches an app by its name (a detected game may have no application ID), a Keep as it is type, a Hide this activity completely switch, and a master switch. Hide partly repeats Settings > Games > Never show as a game for a game Yapfast detects; what it adds is hiding by rule, matching by name or ID, and covering apps that are not detected games (an app's own Rich Presence).
- The list of running activities with their application IDs sits on the page and shows the apps seen since the plugin started, not a live look at what is running.
- Changes apply to the next publish with no reload. Yapfast answers within 150 ms or publishes the activity as it was, the custom status is never edited and at most ten activities are published (abi.md activity_pre_publish).
- The hook is given type, name, details, state, timestamps, assets, url and party, not buttons, so a rule can't add link buttons; needs-host-API: activity_pre_publish subject with buttons (only to add buttons to a detected game).
- Not edited: PresenceForge's own screen of custom presences: Custom RPC already covers making one.
- Editing what you publish is your responsibility: no caps are set, and Discord's rules still apply to it.
