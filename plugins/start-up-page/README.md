# Start Up Page

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Choose which page Yapfast opens to when it starts: Home, a direct message or group, a server or a channel. A port of BetterDiscord's StartUpPage.

**Port of** [StartUpPage](https://github.com/DevEvil99/StartUpPage-BetterDiscord-Plugin/blob/36b79bce055fd3d60f81af1346a18b63a4809c10/StartUpPage.plugin.js) (BetterDiscord, by DevEvil, none stated (the repository has no licence file; ported from what the plugin does and its settings)). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Startup page | Where Yapfast starts / Friends / Requests / Direct messages / Favorites / Direct message or group / Server / Channel / Settings (default: Where Yapfast starts). The page Yapfast opens to when it starts. Yapfast has no Quests, Discover, Nitro, Shop or Family Center page, so those of the original aren't here. |
| Settings page | My account / Voice / Messages / Accessibility / Notifications / Discord / Sounds / Advanced / Appearance / Themes / Games / Keybinds / Plugins / About (default: My account). Which settings page to load when Settings is your startup page. |
| Direct message or group | string. Drawn on the plugin's page. |
| Server | server. Opens the server's first channel. Only used when the startup page is Server. |
| Channel | channel. A text channel of any server you are in. Only used when the startup page is Channel. |
| Show a notice when the page opens | Switch, on by default. A short toast: Opened <page>. Also tells you when the chosen page is not set or can't be opened. |

## Permissions

- `servers.read`: reads server details
- `startup.open`: opens a conversation or page of its choice when Yapfast starts

## What differs from the original

- Checked against Yapfast's own features: Settings > Advanced only lists Open at startup and Start minimized; nothing picks the conversation Yapfast opens to, so the plugin is ported.
- The original goes to a path of Discord's web app. A Yapfast plugin opens a conversation (a direct message or group, a server, a channel) with discord.open_room, or one of Yapfast's own pages with ui.open_page (host-r20): Friends, Requests, Direct messages, Favorites and Settings with its page (My account, Voice, Messages, Accessibility, Notifications, Discord, Sounds, Advanced, Appearance, Themes, Games, Keybinds, Plugins, About; the original's Profiles, Family Center, Devices and Subscriptions are Discord pages Yapfast has none of). Both go through startup.open: one opening without a click in the first minute after Yapfast starts. Yapfast has no Quests, Discover (and its Servers/Applications page), Nitro, Shop or Family Center page, so those startup pages aren't here. 'Where Yapfast starts' opens nothing.
- The original takes a typed channel ID for a direct message and for a channel. Here a direct message or group is picked by name from the sidebar's list, a server from a drop-down with its icon, and a channel from the channel picker (the original also lists a server first and then asks for the channel's ID).
- The room is asked for again every 2 seconds until the account has signed in and the sidebar has it, for up to 50 seconds; startup.open allows only one opening without a click, so a second try after it worked would need a click and isn't made.
- The original's help dialog and its changelog dialog on each new version are not ported: the settings' descriptions say what each page does.
