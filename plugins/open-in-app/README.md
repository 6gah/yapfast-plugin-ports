# Open In App

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

When you click a Spotify, Steam, Epic Games, Tidal, Apple Music, VRChat, Telegram or Roblox link, the leaving dialog offers to open it in the app. Each service can be turned off. A port of Vencord's OpenInApp, with Equicord's VRCX and Telegram.

**Port of** [OpenInApp](https://github.com/Vendicated/Vencord/tree/main/src/plugins/openInApp) (Vencord, by Ven, surgedevs, GPL-3.0-or-later); [OpenInApp](https://github.com/Equicord/Equicord/tree/main/src/plugins/openInApp) (Equicord, by Ven, surgedevs, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Spotify | Switch, on by default. Open Spotify links in the Spotify app |
| Steam | Switch, on by default. Open Steam links in the Steam app |
| Epic | Switch, on by default. Open Epic Games links in the Epic Games Launcher |
| Tidal | Switch, on by default. Open Tidal links in the Tidal app |
| iTunes | Switch, on by default. Open Apple Music links in the iTunes app |
| VRCX | Switch, on by default. Open VRChat links in the VRCX app |
| Telegram | Switch, on by default. Open Telegram links in the Telegram app |
| Roblox | Switch, on by default. Open Roblox game links in Roblox |

## Permissions

- `links.offer`: is told about links you click on the sites it lists, and offers an app to open them

## What differs from the original

- Vencord opens the app directly; Yapfast always shows its leaving dialog, and the plugin's offer is a button there beside Visit site.
- Short links (spotify.link, s.team) aren't followed to where they lead, and a connected account on a profile card isn't offered: Yapfast asks a plugin only about a link on one of its hosts, as it is clicked.
- The settings are grouped under Music, Games and Other apps. Added: Roblox game links open in Roblox.
