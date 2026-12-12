# ClearURLs

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Adds to the tracking removal Yapfast already does (utm_ tags, fbclid, gclid and the like, under Settings > Messages): ClearURLs' rules for 205 sites, referral tags, redirect links, and parameters of your own to always keep or remove, with a choice of where it works. The rule list is ClearURLs' own, fetched from GitHub each time the plugin starts, as Vencord's does. A port of Vencord's and Equicord's ClearURLs and BetterDiscord's LinkCleaner, trimmed to what Yapfast doesn't do itself.

**Port of** [ClearURLs](https://github.com/Vendicated/Vencord/tree/main/src/plugins/clearURLs) (Vencord, by adryd, thororen, GPL-3.0-or-later); [ClearURLs](https://github.com/Equicord/Equicord/tree/main/src/plugins/clearURLs) (Equicord, by adryd, thororen, GPL-3.0-or-later); [LinkCleaner](https://github.com/zrodevkaan/BDPlugins/tree/main/Plugins/LinkCleaner) (BetterDiscord, by kaan, see the original); [ClearURLs rules](https://github.com/ClearURLs/Rules) (ClearURLs, by ClearURLs contributors, LGPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Clean links in edits too | Switch, on by default. The same for a message you edit. Off, only new messages are cleaned. |
| Leave code alone | Switch, on by default. Links inside inline code and code blocks go as you wrote them. Off, they are cleaned too, as the originals do. |
| Say when a link was cleaned | Switch, off by default. A line at the top after a message goes out with cleaned links. |
| Match whole parameter names | Switch, off by default. Off, as in Vencord: a rule matches a parameter when it is found anywhere in its name (the rule ei also takes out height). On, as ClearURLs itself does: only a parameter named exactly so. |
| Mend broken queries | Switch, on by default. LinkCleaner's repair: a second ? in a link becomes &, and youtu.be/id&t=5 becomes youtu.be/id?t=5. |
| Remove referral and affiliate tags | Switch, off by default. ClearURLs keeps these apart from tracking (Amazon's tag, a site's ref). Off, as in Vencord, they stay: they can be how a friend credits a link, or what makes it work. |
| Open redirect links | Switch, off by default. A link that only bounces you through a site (google.com/url?q=...) is swapped for the page it leads to. Off, as in Vencord and LinkCleaner. |
| Sites to leave alone | A list: Site, On. Links on these sites, and their subdomains, are sent exactly as they are. |
| Parameters to always keep | A list: Site, Parameter, Regular expression, On. Never taken out, whatever the rule list says. Leave the site empty for every site. |
| Parameters to always remove | A list: Site, Parameter, Regular expression, On. Your own rules, on top of ClearURLs'. A parameter is matched by its whole name, ignoring case. Leave the site empty for every site. |

## Commands

- `/clean-url url`: Show what ClearURLs would make of a link, without sending anything

## Permissions

- `messages.intercept`: can change what you send
- `servers.read`: reads server details
- `storage`: keeps its own data
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- hosts: `raw.githubusercontent.com`

## What differs from the original

- The rule list is fetched from ClearURLs' data.min.json on GitHub when the plugin starts, as Vencord does. If it can't be fetched, nothing is cleaned until the plugin starts again (the original's start fails the same way).
- Yapfast already removes tracking from links you send: Settings > Messages 'Remove tracking from links you send' (on by default) takes out utm_ tags, fbclid, gclid, dclid, gbraid, wbraid, msclkid, yclid, twclid, ttclid, li_fat_id, mc_cid, mc_eid, _hsenc, _hsmi, mkt_tok and igshid on any site, si on YouTube and Spotify, igsh on Instagram, s, t and ref_src on X, and share_id and utm_name on Reddit, in new messages and edits. So this port doesn't have its own 'Clean links I send' switch, and the rules for those parameters were cut from its copy of ClearURLs' list (the generic ones, and site rules that only repeat them: YouTube gclid, Instagram igshid, onet.pl utm_, deeplearning.ai _hsenc and _hsmi). It adds only what Yapfast doesn't do: the rest of ClearURLs' list (the other generic parameters such as ga_, _ga, _gl, srsltid, spm and mc_tc, and the rules for 200 sites), referral and affiliate tags, redirect links, links in code, your own parameters to keep or remove, sites to skip, and where it works.
- Yapfast's own removal can't be switched off per parameter: a parameter in 'Parameters to always keep' still goes if Yapfast's own switch removes it (utm_ tags, fbclid, gclid and the others above). To keep one of those, turn that switch off in Settings > Messages and let this plugin's rules do the cleaning.
- The link test on the page and /clean-url show only what this plugin does; Yapfast's own removal of the parameters above isn't shown there.
- Match whole parameter names is a setting, off: a rule matches a parameter anywhere in its name, as Vencord does (the rule ei also takes out height). On, a rule matches only the whole name, as ClearURLs itself does.
- Added: Clean links in edits too (Vencord and Equicord do; LinkCleaner does not), Leave code alone, Mend broken queries (LinkCleaner's repair, on), Say when a link was cleaned, Sites to leave alone, Parameters to always keep and always remove (by name or regular expression, for one site or every site), a Where picker (everywhere except, or only in, the servers and channels you pick), a link test on the page and /clean-url.
- Parameters you keep are sent byte for byte as typed: the original rewrites the whole query, changing %20 to + and so on.
- Referral tags and redirect links are ClearURLs features neither Vencord nor LinkCleaner use; they are switches here, off by default so it behaves like them.
- Links that begin with www. but no https:// are not cleaned (Vencord's pattern doesn't match them either; LinkCleaner's does but then can't read them).
- At most 20 links of one message are cleaned: Yapfast waits 25 ms for a message hook, and a link costs about a millisecond. The rest are sent as written.
- Rules that need JavaScript-only regular-expression features would be skipped quietly; none of the current 205 sites' rules do (checked by a test). Patterns use regex-lite's syntax.
- needs-host-API: decoration.replace_text. The originals only clean what you send; cleaning the links in messages you read would need a plugin to replace a message's words as shown, which Yapfast can't do, so it isn't here.

## Notes

- Cleaning happens on this device, before the message is sent: your links are never sent anywhere. Only the public rule list is downloaded, from raw.githubusercontent.com, each time the plugin starts.
- Cleaning only changes your own messages; links others send you are shown as they sent them.
