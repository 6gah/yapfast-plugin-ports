# Settings overhaul

The ports work, but most of their settings were made fast. This pass makes every
port's settings:

1. **match the original 1:1**: every option the Vencord / Equicord / BetterDiscord
   plugin has, with the same name, default, order and grouping. Nothing dropped,
   nothing invented;
2. **at least as good as the best version** of that plugin across Vencord, Equicord
   and BetterDiscord. Real pickers for servers, channels and people (with icons and
   avatars, never a typed id), allow and block lists, sections for long pages;
3. **look like Yapfast's own Settings**, following [STYLE.md](STYLE.md).

Behaviour stays the same. This is about the settings and how they look.

## What's in this folder

| Path | What it is |
| --- | --- |
| `STYLE.md` | the look: type scale, spacing, which widget for which kind of setting, list rows, pickers |
| `sheets/<group>.png` | one sheet per group of ports: **original \| our pieces \| in the client**, side by side |
| `sheets/<group>.json` | which ports are on that sheet, their originals (mod, link, licence, authors) and their refs folder |
| `refs/<port>/` | notes on the original: its settings, source links, what it looks like |
| `gallery/` | Yapfast's own pages and widgets to match |

The groups: fun, logging-and-hiding, media, music-and-status, notifications, people,
reading, servers, voice, writing.

## How to work

One group at a time, one branch and one PR per group.

1. Open `sheets/<group>.png` and `sheets/<group>.json`. For each port, read
   `refs/<port>/notes.md` **and the original's source** (the link in `port.json`):
   its settings definition is the spec. GPL lets us copy wording and structure; keep
   the credit.
2. Settings go in the manifest (`plugins/<name>/yapfast-plugin.json`, `settings`) when
   the host's settings form can draw them. Only a port that needs more (lists with
   pictures, tabs, live previews) draws its own page, and that page puts
   `ui::settings_form(&[])` where the manifest's form goes.
3. Build the page from the kit builders in `kit/` exactly as STYLE.md says (switch,
   segmented, dropdown, picker_with_icons, list_row, group, caption).
4. Anything that can't match the original (an API Yapfast doesn't have) goes in
   `differs` in `port.json`, one plain sentence each. Then `scripts/readme.py <name>`
   rewrites the port's README.
5. Build, test, list (below), then take an after-screenshot of the settings next to
   the original for the PR.

## Rules that bite

- **Setting keys are lowercase letters, digits and `_` only.** Yapfast's core refuses
  a manifest with `camelCase` keys, and the plugin then runs without its settings
  and its UI. Neither `verify-entry` nor the harness catches it, so check by hand.
- **Don't break saved settings.** If you rename or retype a key, read the old one once
  and move its value over. Don't change a plugin's `id`.
- **No policy caps.** Don't limit what a plugin may do "to be safe". Warn the user in the
  description instead. Only real technical limits stay (Discord rate limits, Yapfast
  stability).
- **Don't change behaviour** while doing settings. If a behaviour bug turns up, note it
  in the PR instead of fixing it in the same commit.
- **No fake widgets:** no radio buttons drawn from `●`/`○`, no emoji as icons, no
  ALL CAPS body text, no spacer rows to make room (the host spaces rows itself).

## Build, test, list

```sh
scripts/build.sh <name>                                    # Rust 1.97.1 + wasm32-unknown-unknown
YAPFAST_PLUGINS=/path/to/yapfast-plugins scripts/test.sh <name>
scripts/catalog.py                                         # after the plugin commit, in its own commit
```

`YAPFAST_PLUGINS` is the plugin helper from the plugin system, on desu's branch:
<https://github.com/blockgameentity/yapfast/tree/feat/plugins>.
Build it with `cargo build -p yapfast-plugin-host --bin yapfast-plugins`.

Commit the plugin with its rebuilt `plugin.wasm`. Then run `scripts/catalog.py` and
commit `catalog.json` + `registry/` on their own, so the pin holds.

Known gap: I Remember You asks for `clipboard.write`, which is on the plugin system's
next push. Until then, that one port's install review fails on the public branch.

## Reviewing

Review a whole group at once (one reviewer pass over the sheet and the after-shots),
not plugin by plugin. A review lists only real problems, ranked. "Nothing" is a fine
answer.

See [PROMPT.md](PROMPT.md) for a ready prompt to hand an agent.
