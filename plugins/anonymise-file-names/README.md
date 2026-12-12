# Anonymise File Names

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Renames the files you upload so their names say nothing about you: random characters, one name for every file, the time, the date in a format you write, or your own pattern with the original name, a prefix and a suffix. Everywhere, or only in the servers, channels and DMs you pick (or everywhere except them), with a button beside the composer, and optional SPOILER_ files. A port of Vencord's and Equicord's AnonymiseFileNames and BetterDiscord's FileNameRandomization.

**Port of** [AnonymiseFileNames](https://github.com/Vendicated/Vencord/tree/main/src/plugins/anonymiseFileNames) (Vencord, by fawn, GPL-3.0-or-later); [AnonymiseFileNames](https://github.com/Equicord/Equicord/tree/main/src/plugins/anonymiseFileNames) (Equicord, by fawn, GPL-3.0-or-later); [FileNameRandomization](https://github.com/zrodevkaan/BDPlugins/blob/586d86b9df7d56a7cb11a80490f8f8db7f39bafa/Plugins/FileNameRandomization/FileNameRandomization.plugin.js) (BetterDiscord, by kaan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Anonymise file names | Switch, on by default. The master switch (Anonymise by default). Off, your files go up under their own names whatever else is set here. |
| How a name is made | Random characters / One name for all files / Unix time (ms) / Date and time format / Custom pattern (default: Random characters). Random characters makes a new name each time. One name for all files reuses a single name. Unix time (ms) uses the time in milliseconds. Date and time format uses a format you write. Custom pattern fills in placeholders. |
| Random characters length | integer, default 7. How many random characters a name has. |
| Random characters from | Digits, consonants / Letters and digits / Letters only / Digits only / Hexadecimal (default: Digits, consonants). Vencord's set is digits and consonants, which never spell a word. BetterDiscord's is every letter and digit. |
| Consistent file name | string, default image. Every file is called this, then its own extension. |
| Date format | string, default YYYY-MM-DD_HH-mm-ss-SSS. YYYY, MM, DD, HH, mm, ss and SSS are replaced, in your own time zone. Anything else stays as written. |
| Pattern | string, default {prefix}{random}{suffix}. Placeholders: {prefix} {suffix} {random} {timestamp} {date} {original}. {date} uses the date format above. |
| Date format for {date} | string, default YYYY-MM-DD_HH-mm-ss. The same letters as above. |
| Prefix | string. Put before the name. In a pattern it is the {prefix} placeholder, where you place it. |
| Suffix | string. Put after the name, before the extension. In a pattern it is the {suffix} placeholder. |
| Letter case | Leave as generated / Lowercase / Uppercase (default: Leave as generated). Applied to the whole new name. |
| Keep the original name in it | Switch, off by default. Adds the file's own name (without its extension) after the new one. Anonymising then hides nothing: it is for a tidy, unique name. A pattern places the original itself with {original}. |
| File extension | Keep as it is / Make lowercase (default: Keep as it is) |
| Which kinds of files | Every file / Only the extensions listed / All except listed (default: Every file). All except listed anonymises every file except the extensions in the list. |
| Extensions | string, default png, jpg, jpeg, gif, webp. Separated by commas or spaces, with or without the dot: png, jpg, mp4. A .tar.gz counts as gz. |
| Send files as spoilers | Switch, off by default. Starts every new name with SPOILER_, so Discord hides the picture until it is clicked (Equicord's Spoiler messages). Also /spoiler. For one file, use the eye on that file in the composer. |
| Show the button beside the composer | Switch, on by default. The shield, which turns red while file names are not anonymised in this conversation. Its tooltip says why. A click turns anonymising on or off everywhere. |
| Rows in the composer's menu | Switch, on by default. Right-click the composer: turn anonymising or spoilers on or off. |
| Say what changed | Switch, on by default. A line at the top when a click, menu row, command or keybind turns something on or off. |

## Commands

- `/anonymise-file-names value?`: Turn anonymising uploaded file names on or off (default is toggle)
- `/spoiler value?`: Send your files as spoilers or not (default is toggle)

## Keybinds

- Turn anonymising file names on or off (Settings → Keybinds)
- Turn sending files as spoilers on or off (Settings → Keybinds)

## Permissions

- `uploads.intercept`: can read and change files you upload, or send them to another site instead
- `servers.read`: reads server details
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `storage`: keeps its own data

## What differs from the original

- Yapfast's composer already has an eye on each attached file that names that one file SPOILER_; the Send files as spoilers switch and /spoiler are different, since they start every new name with SPOILER_.
- The settings are the union of the three originals: Vencord's anonymise by default, method (random characters, consistent, timestamp), random length and consistent name; Equicord's Date method with its format, and Spoiler messages with /spoiler; BetterDiscord's custom pattern with {prefix}, {suffix}, {random}, {timestamp} and {original}, prefix, suffix, case option and the on/off button beside the composer. Added: {date} in a pattern, a choice of random characters (Vencord's digits and consonants, BetterDiscord's letters and digits, letters, digits, hex), a lowercase option for the extension, only or except a list of extensions, and a preview with Try again.
- Where it works is a list of servers, channels and DMs picked by name and icon, with a switch for "everywhere except these" or "only in these". None of the originals has this.
- BetterDiscord's Use Unix Timestamp and Preserve Original Filename switches are the Timestamp method and the {original} placeholder of the pattern. Keep the original name in it adds the original after the new name for the other methods. In BetterDiscord's pattern {timestamp} always gives the time; it was empty unless the switch was on.
- A new name never holds a character a path can't (/ \ : * ? " < > |): each becomes _. An empty name becomes the timestamp, as Equicord's Date method does.
- The date is written in your computer's time zone (Yapfast's app.locale), to the millisecond. A timestamp is made when Yapfast asks, and two files in one millisecond differ by one.
- The button beside the composer is Yapfast's shield, in the danger tone (drawn selected, as the composer only shows a tone then) while file names are not anonymised here; its tooltip says why. One click turns anonymising on or off everywhere, as BetterDiscord's does; the menu rows, keybinds and commands do the same, and the same for spoilers.
- Equicord's Spoiler messages (SPOILER_ before the name) also applies to files in places the list leaves out and while anonymising is off, as it does in Equicord. A file already called SPOILER_... is not prefixed twice.
- Equicord's use of FixFileExtensions' extension map is not here: Yapfast has its own port of FixFileExtensions, which renames in the same chain.
- needs-host-API: a toggle on each pending attachment's own tile (Vencord's and Equicord's per-upload anonymise button in the attachment action bar). Here the button beside the composer turns it on or off for every upload, and the list and extensions decide per place and kind of file.
- Yapfast asks for the name when the file is picked, 50 ms for the plugin: only the name changes, never the bytes.

## Notes

- Only the file's name changes. What you type with it, and the file, go as they were.
- The names are not secret random numbers: they only have to be unlike each other. A timestamp or date name tells people when you sent it.
