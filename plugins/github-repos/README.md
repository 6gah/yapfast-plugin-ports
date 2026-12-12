# GitHub Repos

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Displays a user's public GitHub repositories in their profile: a GitHub Repositories card that opens them, the list on the full profile with their organisations' as tabs, and the same from their menu. A port of Equicord's GitHubRepos.

**Port of** [GitHubRepos](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/githubRepos) (Equicord, by talhakf, Panniku, benjii, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Show stars | Switch, on by default. Show repository stars |
| Show language | Switch, on by default. Show repository language |
| GitHub Repositories on profiles | Switch, on by default |
| Load their repositories | On the full profile / On any profile / Only on the button (default: On the full profile). When the full profile opens (a card waits for a press), whenever any profile opens, or only when you press the button. Each lookup is 3 requests to GitHub, which allows 60 an hour from one address. |
| Order | Most stars first / Most recently pushed first / Most forks first / By name (default: Most stars first) |
| Repositories shown per account | integer, default 30 |
| Leave out forks | Switch, off by default |
| Their organisations' repositories as tabs | Switch, on by default. One more GitHub lookup for each organisation. |
| Organisations' order | Most repositories first / By name (default: Most repositories first) |
| Show forks | Switch, off by default |
| Show description | Switch, on by default |
| Show when it was last pushed | Switch, off by default |
| Keep each account's list for (minutes) | integer, default 30. GitHub allows 60 unsigned lookups an hour; a kept list costs none. |

## Permissions

- `people.read`: reads people's profiles
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `storage`: keeps its own data
- `open.app`: opens other apps
- hosts: `api.github.com`

## What differs from the original

- The GitHub Repositories card and the list are a section of the profile drawn for the person whose profile opened: the card on a profile card, the list (the original's GitHub tab) on the full profile, and the original's modal as a dialog from the card or the person's menu. Each lookup is 3 of GitHub's 60 hourly requests, so a setting says when they load; until then the card waits for a press.
- Languages are named in small badges rather than drawn as devicon pictures and colour dots (SVG files on jsdelivr, which Yapfast's plugin pictures don't draw); a repository's card has no language art square, and its name and description wrap rather than end in an ellipsis.
- The organisations' sub-tabs are Yapfast's tabs, each named with its count, without the accounts' avatars.
- A repository, and View on GitHub, open through the leaving-link dialog, as every link in Yapfast does.
- GitHub's public API is asked unsigned, as the original does, so its limit of 60 lookups an hour applies: the plugin keeps each account's answer for the minutes you choose and says how many lookups are left and when they start again in Refresh's tooltip (on the profile itself only once they are used up). No GitHub token is asked for.
- Added: the order (stars, last pushed, forks or name), how many are shown, leaving out forks, organisations on or off, forks, description and last-pushed shown, how long answers are kept, a Refresh button, and a GitHub repositories row in a person's menu.
