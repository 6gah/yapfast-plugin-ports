# Prompts for agents

Copy one of these, change `<group>`, and give it to the agent. One group per agent.
Groups: fun, logging-and-hiding, media, music-and-status, notifications, people,
reading, servers, voice, writing.

## 1. Redo one group's settings

```text
You're working in the yapfast-plugin-ports repo: Discord-mod plugins (Vencord,
Equicord, BetterDiscord) ported to Yapfast's WASM plugin system. Your job is the
settings of every port in the <group> group. Leave behaviour alone.

Read first, in full:
- docs/settings-overhaul/README.md (the goal, the workflow and the rules)
- docs/settings-overhaul/STYLE.md (how settings must look: which widget for what,
  type scale, spacing, list rows, pickers)
- docs/settings-overhaul/sheets/<group>.json, then look at sheets/<group>.png
  (left: the original, middle: our pieces, right: how it looks in Yapfast)

For each port in sheets/<group>.json:
1. Read docs/settings-overhaul/refs/<port>/notes.md and the original plugin's source
   (link in plugins/<port>/port.json). Its settings definition is the spec: same
   options, names, defaults, order and grouping. Where the best of Vencord, Equicord
   and BetterDiscord offers more (allow/block lists, pickers with icons, sections),
   take the better one.
2. Rewrite the settings: in yapfast-plugin.json `settings` when the host form can draw
   them; a custom page (kit builders, ui::settings_form(&[]) where the manifest form
   goes) only when it can't.
3. Setting keys: lowercase letters, digits and _ only. If a key changes, migrate the
   old saved value. Never change the plugin id.
4. Anything that can't match the original goes in port.json `differs`, then run
   scripts/readme.py <port>.
5. scripts/build.sh <port>, then YAPFAST_PLUGINS=<helper> scripts/test.sh <port>.
   Both must pass.

When the group is done: commit each port with its plugin.wasm, then
scripts/catalog.py and a separate commit for catalog.json + registry/. Open one PR for
the group. In it: per port, what changed, before/after screenshots of the settings
next to the original's, and anything left in `differs`.

Don't: add policy limits, change behaviour, add emoji or fake radio buttons, or
touch other groups' ports.
```

## 2. Review a finished group

```text
Review the settings overhaul PR for the <group> group in yapfast-plugin-ports.
Judge the whole group in one pass, not port by port.

Check against docs/settings-overhaul/STYLE.md, sheets/<group>.png and each original
plugin's settings (link in port.json):
- every original option is there, same name, default and order (or listed in differs)
- the right widget for each setting (STYLE.md's table), pickers show icons/avatars
- setting keys are lowercase/digits/_ and old saved values are migrated
- nothing in behaviour changed
- the after-screenshots look like Yapfast's own Settings

List only real problems, worst first, each with the port, the file and the fix.
If there are none, say so.
```
