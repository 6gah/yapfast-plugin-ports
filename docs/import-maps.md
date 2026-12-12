# Import maps: what each port's `port.json` `import` holds

Yapfast's "Bring from another client" reads Vencord / Equicord / BetterDiscord plugin state
and turns it on in Yapfast. The `import` object in a port's `port.json` tells it:
(1) which names a client stores this plugin under, (2) how that client's saved settings
become this port's settings. `scripts/catalog.py` copies it into the registry entry.

```json
"import": {
  "names": { "Vencord": ["ViewIcons"], "BetterDiscord": ["ViewIcons"] },
  "settings": {
    "Vencord": {
      "format": "png",                                  // their key -> our key, value copied as is
      "imgSize": { "to": "size", "how": "map", "map": { "128": "128", "4096": "4096" } },
      "color":   { "to": "colour", "how": "colour" },
      "users":   { "to": "people", "how": "list" },     // array, or a string split on , and newlines
      "words":   { "to": "rules", "how": "list", "field": "word" },   // each item -> row {"word": item}
      "hideX":   { "to": "show_x", "how": "not" },
      "volume":  { "to": "volume", "how": "scale", "factor": 100 },
      "delay":   { "to": "delay_ms", "how": "number" }  // a numeric string -> number
    },
    "Equicord": "Vencord",
    "BetterDiscord": { "settings.size": "size" }
  }
}
```

## `names`
Per mod (`Vencord`, `Equicord`, `BetterDiscord`), the EXACT key the client stores the plugin under:
- Vencord / Equicord: the `name:` in `definePlugin({ name: ... })` (that is the key in
  `settings.json` `plugins.<Name>`). Check renames: `migratePluginSettings("NewName", "OldName")`
  calls mean the old name may still appear; list both.
- BetterDiscord: the `@name` in the `/** ... */` meta header of the `.plugin.js` (it keys
  `data/<channel>/plugins.json` and names `plugins/<Name>.config.json`).
Matching ignores case, spaces, `-` and `_`, and also tries the `original[].name` already in
port.json, so only add names that differ from those. Omit `names` if nothing differs.

## `settings`
Per mod: an object of `their key` -> `our key` or a transform, or the string name of another
mod to reuse its map (`"Equicord": "Vencord"` when Equicord's copy has the same keys).
- Vencord / Equicord: their key is the key inside `definePluginSettings({ ... })` (stored flat
  in `plugins.<Name>.<key>`). SELECT stores the option's `value` (string, number or bool:
  read the source); COMPONENT/CUSTOM settings store whatever the plugin writes.
- BetterDiscord: their key is a dotted path into `plugins/<Name>.config.json`. Read how the
  plugin saves (`BdApi.Data.save(name, "settings", obj)` -> `settings.<key>`; BDFDB plugins
  keep `settings.*`, `choices.*`, `amounts.*`, `colors.*` etc; ZeresPluginLibrary uses
  `settings.<group>.<key>` for grouped settings).
- Our key must be a real key in this port's `yapfast-plugin.json` `settings` (not heading/widget).
  A value is checked by Yapfast's own rules for that setting, so it must fit: select = one of
  the option values, slider/number within min/max, colour `#rrggbb`, list = array of rows with
  the list's field keys, pick (people/channels/servers/roles) = ids.
- `list` also takes `"prefix": "discord:"` (put before each item: bare server ids -> server picker ids).
- `rows`: `{"how": "rows", "fields": {"find": "find", "replace": "with"}}` (array of their row objects -> our list rows, fields renamed, others dropped).
- `replace`: `{"how": "replace", "replace": {"{{USER}}": "{user}"}}` (text with parts swapped). `scale` results are rounded (0.35*100 = 35), and `factor: 0.001` turns ms into s.
- Nested Vencord values: a Vencord/Equicord key may be a dotted path too (`servicesSettings.spotify.enabled`) when the stored value is an object.
- `how`: `same` (default), `map` (their value as a string -> our value; unlisted values are
  skipped), `colour` (number 0xRRGGBB or css text -> `#rrggbb`), `list`, `not`, `scale`
  (`factor`, optional `add`), `number`, `join` (array -> one string, `"with": ", "`).
- Only map settings that MEAN the same thing. Leave out anything unsure; unmapped keys are
  listed to the person as "not brought over", which is fine. Never invent keys.
- Picker ids: Vencord stores raw Discord ids; our person picker takes the user id as is,
  channels `discord:<server>:<channel>` and servers `discord:<server>`, so a bare channel id
  can't be mapped (skip it) unless the port's setting is a plain id string.
</content>
</invoke>
