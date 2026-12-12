# Unit Converter

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Converts the lengths, weights, temperatures, volumes and speeds a message mentions between metric and imperial: from a message's menu, with /convert, or as a line under every message that has any. A port of Equicord's UnitConverter.

**Port of** [UnitConverter](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/unitConverter) (Equicord, by sadan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| My units | Imperial / Metric (default: Imperial). The units you use and want things converted to. Imperial converts metric units into imperial, Metric the other way, as the original does; |
| Convert every message that has units | Switch, off by default. Shows the conversion under every message it changes, with no click on the hover bar. |
| Show the hover bar button | Switch, on by default. The original's Convert Units button on a message's hover bar. |
| Decimal places | integer, default 2 |
| Lengths | Switch, on by default. cm, m, km and ft, in (the original's own units) |
| Weights | Switch, on by default. g, kg, oz, lb |
| Temperatures | Switch, on by default. °C and °F |
| Speeds | Switch, on by default. km/h and mph |
| Kinds to convert (old) | string, default length, weight, temperature, speed |

## Commands

- `/convert text`: Convert the units in some text

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- The conversion is the original's own rules, written out again because Yapfast's patterns have no look-ahead: its units (°C and °F, cm, m, km, ft and in written as words or as 6' 2", lb and oz, g and kg, km/h and mph), its constants, its order and its two decimals, quirks included (km/h meets the kilometres rule first and reads 62.15mi/h, "inch" is matched only as "in", and a pounds-and-ounces text writes NaNkg).
- The message's own text is converted whole and shown under it with a Dismiss, as the original's accessory is; the original's small icon before it is left out. The button is the hover bar's, and its icon is Yapfast's refresh arrows.
- Added: Convert every message that has units (off), a /convert command, Decimal places (2 as the original), a switch for each kind (lengths, weights, temperatures, speeds) and one to hide the hover bar button.
- My units (imperial, the original's default, or metric) is the original's setting. Earlier versions' volumes, millimetres, yards, miles, m/s and Kelvin, which the original does not have, and their Both ways choice are gone.
