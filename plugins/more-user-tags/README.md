# More User Tags

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Small tags beside names in chat and the member list: Owner (in chat; the member list already has Yapfast's crown), Admin, Staff, Mod, VC Mod and Chat Mod from the server's own permissions, a tag of your choosing for any role, and tags for people you pick. Yapfast already tags bots (APP), so there's no bot tag. Words and colours are yours. A port of Equicord's MoreUserTags and BetterDiscord's StaffTag.

**Port of** [MoreUserTags](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/moreUserTags) (Equicord, by Cyn, TheSun, RyanCaoDev, LordElias, AutumnVN, Hen, meowabyte, GPL-3.0-or-later); [StaffTag](https://betterdiscord.app/plugin/StaffTag) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Don't show for bots | Switch, off by default. Don't show the Admin, Staff and Mod tags on bots (Yapfast marks them APP itself) |
| Ignore Myself | Switch, off by default. Doesn't add the Owner/Admin/Management Tag for yourself |
| Owner Tag | string, default OWNER. Owns the server. Text on the tag in chat, empty shows none. The member list already marks the owner with Yapfast's crown, so the tag isn't drawn there. |
| Show in messages | Switch, on by default |
| Admin Tag | string, default ADMIN. Has the administrator permission. Text on the tag, empty shows none. |
| Show in messages | Switch, on by default |
| Show in member list and profiles | Switch, on by default. Yapfast has no plugin tags on profiles yet, so this is the member list. |
| Staff Tag | string, default STAFF. Can manage the server, channels or roles. Text on the tag, empty shows none. |
| Show in messages | Switch, on by default |
| Show in member list and profiles | Switch, on by default. Yapfast has no plugin tags on profiles yet, so this is the member list. |
| Mod Tag | string, default MOD. Can manage messages or kick/ban people. Text on the tag, empty shows none. |
| Show in messages | Switch, on by default |
| Show in member list and profiles | Switch, on by default. Yapfast has no plugin tags on profiles yet, so this is the member list. |
| VC Mod Tag | string, default VC MOD. Can manage voice chats. Text on the tag, empty shows none. |
| Show in messages | Switch, on by default |
| Show in member list and profiles | Switch, on by default. Yapfast has no plugin tags on profiles yet, so this is the member list. |
| Chat Mod Tag | string, default CHAT MOD. Can timeout people. Text on the tag, empty shows none. |
| Show in messages | Switch, on by default |
| Show in member list and profiles | Switch, on by default. Yapfast has no plugin tags on profiles yet, so this is the member list. |
| Your Tag | string. Shown on you. Empty shows none. |
| Tag for people you tagged from their menu | string, default TAGGED |
| Role and people tags in messages too | Switch, on by default. Off, the tags you give roles and people show in the member list only. |
| Role Tags (old) | A list: Role ID, Tag, Color. Moved to the plugin's page. |
| Tags for People (old) | A list: User ID, Tag, Color. Moved to the plugin's page. |

## Permissions

- `storage`: keeps its own data
- `servers.read`: reads server details
- `people.read`: reads people's profiles

## What differs from the original

- Yapfast already marks bots with its APP tag (author line and member list) and the server's owner with a crown in the member list, so this port has no Bot tag and draws no Owner tag in the member list (the crown stands for it, and for the owner's permission tags, there). It adds only what Yapfast lacks: the Owner tag in chat, the Admin, Staff, Mod, VC Mod and Chat Mod tags, tags for roles and tags for people you pick.
- Tags show in the member list and, once the member list has shown that member, after their name in chat (Show in messages); Yapfast draws no plugin tags on profiles, so Show in member list and profiles is the member list.
- Each tag is a section of the page, as the original's card: its name, the example tag, its text, Show in messages and Show in member list and profiles. Dont Show For Bots is the original's; Hide [APP] text, Replaces app for bot and the Webhook tag are not here because Yapfast draws its own APP tag on bots (author line and member list) and no webhooks in the list.
- StaffTag's Ignore Myself is here; its crown icon, role colour and black font aren't (a plugin's tag has a tone, not a colour or an icon), nor its group owner, thread and forum creator tags or its voice list place.
- Roles and people with a tag of their own are picked by name (a server, then its role; a person with their avatar), each with its words and colour; the role and person IDs typed in the old lists moved into them once.
- Added: tags for people you pick, a tag for yourself, and whether role and people tags show in chat too.
- StaffTag's tag texts default empty (its code fills OWNER, ADMIN ...); here the words are the defaults themselves.
