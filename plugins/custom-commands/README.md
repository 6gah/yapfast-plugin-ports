# Custom Commands

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Your own tags: saved replies sent with /tag, with {{arguments=defaults}} filled from the command, private answers only you see, tags made and removed with commands or in settings, and an optional inline prefix that expands ;;name as you send. A port of Vencord's CustomCommands.

**Port of** [CustomCommands (formerly MessageTags)](https://github.com/Vendicated/Vencord/tree/main/src/plugins/customCommands) (Vencord, by Ven, Luna, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Tags | A list: Name, Sends, Only to me. Send one with /tag name. A tag's text can take arguments like {{who}} or {{mood=ok}}, filled with args:who=Ada. |
| Inline prefix | string. With a prefix such as ;; a message's ;;name is replaced by the tag as you send. Empty turns it off. |

## Commands

- `/tag name args? private?`: Send one of your tags
- `/tag-add name text`: Make or replace a tag
- `/tag-delete name`: Remove a tag you made with /tag-add
- `/tags`: List your tags

## Permissions

- `messages.send`: can send messages as you
- `messages.intercept`: can change what you send
- `storage`: keeps its own data
- `servers.read`: reads server details

## What differs from the original

- Yapfast's commands are the manifest's, so the tags are sent with one command, `/tag name`, instead of each tag being a command of its own; `args:who=Ada; mood=ok` fills its arguments.
- Tags live in the settings list as well as in /tag-add's store.
- Added: an inline prefix (such as ;;) that expands ;;name as you send.

## Notes

- `private` answers only you, as Vencord's ephemeral does.
