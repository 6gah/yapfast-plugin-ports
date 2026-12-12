# ReviewDB

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Review other users: see what people wrote about someone on ReviewDB, from a User Reviews card on their profile or View reviews in their menu, and a server's from its menu. A port of Vencord's ReviewDB (reading).

**Port of** [ReviewDB](https://github.com/Vendicated/Vencord/tree/main/src/plugins/reviewDB) (Vencord, by mantikafasi, Ven, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show Warning | Switch, on by default. Display warning to be respectful at the top of the reviews list |
| Hide Timestamps | Switch, off by default. Hide timestamps on reviews |
| Hide Blocked Users | Switch, on by default. Hide reviews from blocked users |
| User Reviews on profiles | Switch, on by default. A card on each profile that opens, with its newest reviewers. Each profile that opens asks ReviewDB. |
| Reviewers to hide (old) | string. Moved to the Reviewers to hide list on the plugin's page. |

## Permissions

- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `storage`: keeps its own data
- `open.app`: opens other apps
- hosts: `manti.vendicated.dev`

## What differs from the original

- Reading only. Writing needs ReviewDB's sign-in, which is Discord OAuth with ReviewDB's own app redirecting to ReviewDB's server; Yapfast's oauth.login redirects to the computer itself (PKCE on 127.0.0.1), which ReviewDB's app doesn't allow, so a plugin can't get a ReviewDB token. So there is no Authorize with ReviewDB button, Notify about new reviews, Manage Blocked Users, voting, reporting, deleting or blocking, and the review box says you need to authorize.
- The profile's User Reviews card is a section drawn for the person whose profile opened, its avatars beside the label rather than under it; each profile that opens asks ReviewDB, and what it said is kept five minutes.
- Reviewers' badges are named in small badges rather than drawn as ReviewDB's pictures, and a review's vote score is its bold green or red number without the up and down arrows (voting needs ReviewDB's sign-in); the System tag, the badges and the score sit at the end of the review's header line rather than right after the name (a Yapfast list row puts its marks at its end), and the date is under the name.
- Dates are written as the original's English (US) M/D/YYYY whatever your language, and Read more opens a long review in place.
- The settings page's Support ReviewDB development, ReviewDB website and ReviewDB Support Server are buttons as the original's; they open the page or invite in your browser.
- Added: reviewers to hide, picked by name with their avatars (your friends, the open conversation's members and the reviewers of the reviews you open); the IDs typed in the old setting moved into the list. And the profile card on or off.
