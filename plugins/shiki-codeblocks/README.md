# Shiki Codeblocks

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Syntax colouring for code blocks in messages: keywords, strings, numbers, comments, types and function names for about thirty languages, coloured by your theme. A port of Vencord's ShikiCodeblocks.

**Port of** [ShikiCodeblocks](https://github.com/Vendicated/Vencord/tree/main/src/plugins/shikiCodeblocks.desktop) (Vencord, by Vap, GPL-3.0-or-later); [ShikiCodeblocks](https://github.com/Equicord/Equicord/tree/main/src/plugins/shikiCodeblocks.desktop) (Equicord, by Vap, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Colour blocks that name no language | Switch, on by default. As a C-like language: comments, strings and numbers come out right for most code. |
| Colour function names | Switch, on by default |
| Colour capitalised names as types | Switch, on by default |
| Types look like | Types (the theme's own colour) / Function names / Keywords (default: Types (the theme's own colour)). Some themes draw types close to comments; draw them in the function or keyword colour instead. |
| Colour operators and punctuation | Switch, on by default |
| Ignored languages | string, default ansi, txt, text, plain. Comma separated list of languages to leave to Yapfast's default code blocks |

## Permissions

- `messages.read`: reads your messages

## What differs from the original

- Vencord runs Shiki with VS Code grammars and themes; this is a small tokenizer with a table per language (about thirty names: Rust, JS/TS, Python, Go, C/C++, C#, Java, Kotlin, Swift, Lua/Luau, shell, SQL, JSON, YAML/TOML, HTML/XML, CSS, PHP, Ruby, and more), coloured with your Yapfast theme's tones rather than a separate code theme.
- No copy button or language icon: Yapfast draws the block itself and a plugin only colours it. So the original's theme, custom theme, background opacity and language icon settings aren't offered, and neither is Try Discord's highlighter: Yapfast has no highlighter of its own to fall back on.
- Ignored languages is Equicord's setting; it starts as ansi, txt, text and plain, since a block with an unknown language is otherwise coloured as C-like code. Added: colour blocks with no language, and switches for function names, capitalised types and operators.
