# Google That

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A /googlethat command that sends a search link for what you type, to the search engine you pick or one of your own, as a bare link, one that shows no preview, or a named link. A port of Equicord's GoogleThat.

**Port of** [GoogleThat](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/googleThat) (Equicord, by Samwich, KrystalSkull, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Hyperlink | Switch, off by default. If the sent link should hyperlink with the query as the label |
| Embed | Switch, on by default. If the sent link should render an embed |
| Default engine | Google / Bing / Yahoo / DuckDuckGo / Baidu / Yandex / Ecosia / Ask / AOL / LetMeGoogleThatForYou (default: Google). The search engine to use |
| Custom engine URL | string. The URL of the engine you wish to use. The query goes on the end, so give it up to and including q= or its like. |

## Commands

- `/googlethat input`: Send a search engine link

## Permissions

- `messages.send`: can send messages as you

## What differs from the original

- The command is /googlethat with one option, as in the original; the message is sent from the command, in the conversation it was typed in.
