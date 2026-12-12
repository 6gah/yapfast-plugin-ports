# For agents working in this repo

Yapfast plugin ports: Vencord / Equicord / BetterDiscord plugins rebuilt for Yapfast's
WASM plugin system. Layout, build and test: README.md.

The current job is the **settings overhaul**: start at
[docs/settings-overhaul/README.md](docs/settings-overhaul/README.md), follow
[docs/settings-overhaul/STYLE.md](docs/settings-overhaul/STYLE.md), and use the
prompts in [docs/settings-overhaul/PROMPT.md](docs/settings-overhaul/PROMPT.md).

Hard rules:
- Ports match the original plugin 1:1 (look, behaviour, settings). Read the original's
  source; GPL allows copying with credit. What can't match goes in `port.json` `differs`.
- Setting keys: lowercase letters, digits, `_`. Migrate renamed keys. Never change an id.
- No policy caps: warn in the description instead.
- Commit `plugin.wasm` with the plugin; `scripts/catalog.py` output in its own commit.
- `scripts/build.sh <name>` and `scripts/test.sh <name>` pass before a commit.
