# Yapfast plugin ports

> **Early development:** these ported plugins are very early. They werent fully quality checked yet, and most of their looks and settings will be overhauled.

Popular Vencord, Equicord and BetterDiscord plugins, re-made for
[Yapfast](https://github.com/yapfast/yapfast)'s plugin system, and the catalog its
marketplace reads.

Each port is re-implemented from the original's behaviour; no code of the
originals is copied. Every port's README credits the plugin it ports, its
authors and its licence, and says what is different.

## Layout

```
plugins/<name>/          one plugin each
  yapfast-plugin.json    the manifest
  src/lib.rs             the plugin, in Rust on the vendored PDK
  plugin.wasm            the built module (scripts/build.sh), committed
  icon.webp              128x128, drawn by scripts/icons.py (a glyph from scripts/glyphs/ on the category colour)
  port.json              what it ports (name, mod, link, licence, authors), category, tags
  README.md              credit, settings, permissions, what differs
pdk/                     yapfast-pdk, vendored from Yapfast's pdk/rust at host-next ad682529d (host-apis + host-apis-b + canonical ids and the `discord` helpers; from host-ids cc0981abb it differs only by the emoji `a:` fix in `src/discord.rs`), its [workspace] line removed; no ports-own additions, so a re-vendor is `cp -r <host>/pdk/rust/src pdk/` + Cargo.toml minus the [workspace] block (then rebuild every module: `scripts/build.sh`)
kit/                     what the ports share: widget trees, the four optional exports, typed builders for every host call
                         group (rows, beside, folders, invite, moderate, notify, picker, media, rail, server, voice ...; cheat sheet:
                         KIT-HOSTAPIS-ALL.md in yapfast-work/plugin-ports-next),
                         settings and storage read when wanted (Host), the calls answered later
harness/                 the test harness: runs a plugin.wasm in Yapfast's real helper,
  src/lib.rs               `yapfast-plugins run`, and answers its calls as the app would
  tests/<name>.rs          one behaviour test file per plugin
catalog.json             every entry, pinned to a commit and the module's sha256
registry/                the same, laid out as Yapfast's registry: index.json,
                         plugins/<id>.json, icons/<id>.webp
scripts/build.sh         builds every port (or the named ones) to wasm, paths remapped
scripts/test.sh          unit tests, behaviour tests in the helper, verify-entry per entry
scripts/catalog.py       writes catalog.json and registry/ from the plugins' files
scripts/icons.py         draws the icons
```

## Building and testing

```sh
scripts/build.sh                                   # Rust 1.97.1 + wasm32-unknown-unknown (rust-toolchain.toml)
YAPFAST_PLUGINS=/path/to/yapfast-plugins scripts/test.sh
```

`YAPFAST_PLUGINS` is the plugin helper of a Yapfast build
(`cargo build -p yapfast-plugin-host` in Yapfast gives `target/debug/yapfast-plugins`).

## Listing a new version

1. `scripts/build.sh name`, then commit the plugin with its `plugin.wasm`.
2. `scripts/catalog.py` pins every entry to `HEAD` with each module's sha256; commit
   `catalog.json` and `registry/`. That commit touches no plugin file, so the pin holds.

## Reading settings and storage

Ports read a setting or a stored value when they first need it, inside the call
(a hook included), through `kit::Host`, which keeps it and follows setting
changes. Calls whose answers come later (the network, a person, the account's
own calls) go through `Host::ask`, and an answer that comes at once is handled
the same way as one that comes in a later batch.

## Licence

GPL-3.0-or-later, as Yapfast and its PDK are. The originals' licences are listed
per plugin.
