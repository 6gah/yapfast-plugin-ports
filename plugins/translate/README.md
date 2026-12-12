# Translate

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Translate any message from its menu, and your own draft before you send it, with Google Translate or DeepL. The translation shows in a dialog and under the message. Pick the languages, the service and how it's shown. A port of Vencord's Translate and BetterDiscord's Translator. Similar: Message Translate (translates every message you read, without a click).

**Port of** [Translate](https://github.com/Vendicated/Vencord/tree/main/src/plugins/translate) (Vencord, by Ven, AshtonMemer, koish1, GPL-3.0-or-later); [Translator](https://betterdiscord.app/plugin/Translator) (BetterDiscord, by DevilBro, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Service | Google Translate / DeepL Free (key) / DeepL Pro (key) / Kagi (key) (default: Google Translate). Translation provider |
| DeepL API key | string. Your DeepL API key (from deepl.com/your-account) |
| Kagi session token | string. Your Kagi session token (from kagi.com/settings?p=user_details) |
| Backup translator | None / Google Translate / DeepL Free (key) / DeepL Pro (key) / Kagi (key) (default: None). Asked once when the service fails (a quota, a wrong key, no answer). |
| Language incoming messages are translated from | string, default auto. Detect language (auto) works it out for each message. |
| Language incoming messages are translated to | string, default en |
| Language your messages are translated from | string, default auto. Detect language (auto) works it out for each draft. |
| Language your messages are translated to | string, default en |
| Show a translation | Under the message / Under message and dialog / In a dialog (default: Under the message). Under message and dialog shows it under the message and in a dialog. |
| Also show the original when translating a received message | Switch, on by default. In the dialog, under the translation. |
| Show the Translate button on the message hover bar | Switch, on by default. Adds a quick Translate button to the message actions bar. |
| Show the Translate button beside the composer | Switch, on by default. Translates your draft in place before you send it. |
| Also send the original when translating your message | Switch, off by default. The original goes under the translation, as an italic quote. |
| Use spoilers instead of quotes for the original | Switch, off by default |
| Prefixes that disable translation | A list: Prefix. Words starting with one of these are left as written (without the prefix). |
| Language prefixes | A list: Prefix, Language. A draft that starts with one of these (e.g. $fr, $de, $jp) is translated into its language, without the prefix. The language is its code: fr, de, ja, zh-TW. |

## Commands

- `/translate text to?`: Translate some text

## Keybinds

- Translate your draft (Settings → Keybinds)

## Permissions

- `network`: connects to the sites it lists, and can have Discord open links to them as you
- `messages.read`: reads your messages
- `servers.read`: reads server details
- `storage`: keeps its own data
- `keybinds`: offers actions you can bind to keys; it never sees your keys
- hosts: `api-free.deepl.com`, `api.deepl.com`, `translate.googleapis.com`, `translate.kagi.com`

## What differs from the original

- No automatic translation of what you send: a send hook has 25 ms and a translation takes a request. The composer button (or its keybind) translates your draft in place before you send.
- Incoming messages are translated from their menu, not automatically.
- The translation shows under the message as soon as it arrives (Yapfast asks the rows again).
- The translation is one muted line under the message, "… (translated from French)", without the original's icon and Dismiss button: a plugin's line under a message is text alone. A dialog with it is a setting.
- The languages are one list (Google Translate's, as Vencord shows it) for every service; Vencord swaps in DeepL's or Kagi's own list.
- From BetterDiscord's Translator: the quick Translate button on the hover bar, sending the original under your translation (quote or spoiler), exception prefixes, language prefixes ($fr) and a backup translator. Its other engines (Microsoft, DeepSeek, OAI-compatible, iTranslate, Yandex, Papago, Baidu) and per-channel button state are not carried over.
- The four language choices are searchable dropdowns on the settings page (a search field over them, 64 languages shown at once), since a manifest select holds 32 options; a language prefix's language is typed as its code (fr, zh-TW).

## Notes

- Google Translate is used through the same keyless endpoint Vencord uses; DeepL needs your own API key.
