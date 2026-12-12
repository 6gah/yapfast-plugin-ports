# Show Connections

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows the accounts someone has linked to their Discord (Steam, Spotify, GitHub and the rest) as their service's logo on their profile card and beside a DM, which Yapfast doesn't draw as logos (its own Connections list is a chain icon, on the full profile and, if you turn it on, on cards). Each logo names the account on hover and opens it, or copies its name. Choose which services show, the size and the layout, and see a GitHub account's organisations. Cards and the DM panel read the accounts with the profile Yapfast already fetched. A port of Vencord's ShowConnections, with Equicord's GitHub organisations and BetterDiscord's per-service choices.

**Port of** [ShowConnections](https://github.com/Vendicated/Vencord/tree/main/src/plugins/showConnections) (Vencord, by TheKodeToad, GPL-3.0-or-later); [ShowConnections](https://github.com/Equicord/Equicord/tree/main/src/plugins/showConnections) (Equicord, by TheKodeToad, GPL-3.0-or-later); [ShowConnections](https://betterdiscord.app/plugin/ShowConnections) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Connections on profiles | Switch, on by default. Their linked accounts as service logos, on profile cards and beside a DM, for that person. Yapfast already lists accounts on the full profile (name, tick, link), so nothing is drawn there. The logos follow the light or dark theme. |
| On profile cards | Switch, on by default. Yapfast can list accounts on a card itself (Appearance > Show connections on profile cards, off by default, a chain icon for every service). Leave that off, or a card shows both lists. |
| Beside a DM | Switch, on by default. The profile panel next to a direct message. |
| Read their accounts | On any profile / Only on the button (default: On any profile). Cards and the DM panel read with the profile Yapfast already fetched, so this costs no extra request; Only on the button waits for a press. Answers are kept for the time below. |
| Keep a profile's accounts for (minutes) | integer, default 10. A kept answer costs no request. |
| Layout | Logos in a row / A list (default: Logos in a row). Logos in a row, as the original draws them, or one row for each account with its name and service. |
| Logo size (pixels) | integer, default 32 |
| Space between logos | Compact / Cozy / Roomy (default: Compact) |
| Most accounts shown | integer, default 0. 0 shows them all; the rest are named on a +N mark. |
| Order | As their profile lists them / By service / By account name (default: As their profile lists them) |
| Name the service on hover | Switch, on by default. Steam: ada instead of ada. |
| Mark verified accounts | Switch, on by default. A ring round the logo, or a check in the list, and "verified" on hover. |
| Pressing a logo | Opens the account / Copies its name (default: Opens the account). An account with no web address is always copied. |
| A GitHub account's organisations | Switch, on by default. Each organisation as a GitHub logo that opens it. One request to GitHub (60 an hour, unsigned) per GitHub account, kept for the time above. |
| Services | All of them / Only the listed / All but the listed (default: All of them). Show every service, only the ones listed below, or all but them. |
| Listed services | A list: Service |

## Permissions

- `people.read`: reads people's profiles
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `storage`: keeps its own data
- `open.app`: opens other apps
- `clipboard.write`: copy text to your clipboard when you click something in it
- hosts: `api.github.com`

## What differs from the original

- The accounts are a section of the profile, titled Connections, drawn for the person whose profile opened: on the profile card and the profile beside a DM (Vencord's popout and sidebar). Yapfast has no slot inside the card's header, so it sits after Yapfast's own sections.
- Yapfast already lists connections on the full profile (each account's name, verified tick, link and 'Member since', as a chain icon: profile/body.rs connections) and, when Appearance 'Show connections on profile cards' is on (off by default), on the floating card. So this port draws nothing on the full profile (Equicord's 'show on modal' option is dropped, and its 'Only when the full profile opens' read choice with it); it adds only what Yapfast lacks: the service logos, on cards and beside a DM (which Yapfast shows no connections on), the layout, size, order, services filter, copy-name and GitHub organisations. Yapfast's list can't be hidden by a plugin (needs-host-API: ui.parts.hide for profile.connections), so with that Appearance setting on, a card shows both lists: leave it off.
- The accounts are read with the profile Yapfast already fetched for the card (kept for five minutes), so reading on every card costs no extra request to Discord; a setting reads on the full profile only, or only on a Show connections button, and an answer is kept for the minutes you choose.
- The 22 services' logos ship in a light and a dark variant on a transparent ground (re-drawn from the Simple Icons set, CC0, not Discord's own artwork) and the one for the current light or dark theme is drawn, as the originals do; the theme is read from app.theme_mode when the plugin starts and on each profile opened, so a theme changed while a profile is already drawn shows on the next profile. A service with no logo, such as a website or Mastodon, is Yapfast's chain glyph. BetterDiscord's white icons and coloured tooltips are not drawn.
- The verified badge on a logo's corner is an accent ring round the logo (and a check in the list layout), and 'verified' on hover; Yapfast's pictures can't carry a corner badge.
- The original's tooltip icon (link or copy) is the words 'Click to open' / 'Click to copy' on hover, and the spacing choice is whole gaps (none, one, two) between logos rather than 4, 6 or 8 pixels.
- BetterDiscord's right-click menu (copy name, copy link) is two small buttons per row in the list layout; the logo row has no right-click menu, so a press either opens or copies as the Pressing a logo setting says.
- needs-host-API: people.profile connection metadata (BetterDiscord's 'member since' line from each account's created date): Yapfast's profile answer gives only kind, name, verified and url.
- An Xbox account with no address opens its xbox.com page, as Equicord does; GitHub organisations are kept in one list of at most 64 accounts.
- Added: the logo size, the layout (logos or list), the order, at most N accounts with +N, naming the service on hover, verified marks on or off, opening or copying on a press, a services list that shows only the listed or all but them (BetterDiscord's per-service switches), GitHub organisations (Equicord) as GitHub logos that open them, cached for the same minutes, and a surface choice (card, DM panel, full profile).
- Removed from the first port: the 'On the full profile' setting and its read choice, which drew a second Connections row where Yapfast already has one.
- Space between logos defaults to Compact like Vencord's.
