# URL Highlighter

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Points out the links in messages that match your patterns (wildcards, a domain, some text or a regular expression), each with its own label and colour: a line over the link on hover, and a line or a card under the message naming them in that colour. The link itself is recoloured in its pattern's colour. Everywhere, or only in the servers and channels you pick. A port of Equicord's UrlHighlighter.

**Port of** [UrlHighlighter](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/urlHighlighter) (Equicord, by prism, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Patterns | A list: Kind, Pattern, Label, Colour, On. The first pattern a link matches names it. Wildcards: * is any run of characters and ? one, as *.example.com/*. |
| Patterns match case | Switch, off by default. Off, Example.COM matches example.com, as the original's patterns do. |
| A line over each matching link, on hover | Switch, on by default |
| Under a message with matching links | Nothing / One line / A card (default: Nothing). One line naming them in the first one's colour, or a card with each link and its label in its colour. |
| Highlight embeds | Switch, off by default. Also highlight URLs in embed content, and masked links whose words aren't their address, such as [docs](https://…). |
| Highlight addresses written without http(s):// | Switch, off by default. Such as example.com/page, which neither Discord nor Yapfast makes a link: their words are coloured as a matching link would be. |
| Bold URLs | Switch, off by default. Make highlighted URLs bold. |
| In your own messages too | Switch, on by default |
| Where | Everywhere except listed / Only listed (default: Everywhere except listed). Everywhere except listed skips the servers and channels listed; Only listed highlights just those. |
| In DMs and group DMs | Switch, on by default |

## Permissions

- `messages.read`: reads your messages
- `servers.read`: reads server details
- `storage`: keeps its own data

## What differs from the original

- A matching link is recoloured in its pattern's colour, as the original's, and gets a line naming its pattern on hover. Under the message, the matching links can be named as one line (in the first one's colour) or a card with each in its own; both are off by default. Addresses written without http(s):// are coloured in the text too.
- Each pattern has its own colour, #eb7396 (the original's) unless you pick another; the original has one colour for every pattern.
- Added: pattern kinds beyond wildcards (a domain with its subdomains, some text, a regular expression), a label per pattern, matching case or not, a tester, and everywhere-except or only-these servers and channels, picked from the sidebar or a right-click.
- A listed channel's tooltip shows its bare channel id, as Discord writes it, not Yapfast's room id.
