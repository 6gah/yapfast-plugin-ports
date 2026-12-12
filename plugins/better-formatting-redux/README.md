# Better Formatting

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Formatting for the message you are writing: bold, italic, underline, strikethrough, code, spoiler, quote and code block, plus BetterFormattingRedux's own superscript, smallcaps, full width, upsidedown, varied caps, leet, extra thicc, first caps, uppercase and lowercase, converted from their wrappers (^^like this^^) when you send. Three buttons beside the composer you choose, and key bindings for every format. A port of BetterDiscord's BetterFormattingRedux.

**Port of** [BetterFormattingRedux](https://betterdiscord.app/plugin/BetterFormattingRedux) (BetterDiscord, by Zerebos, see the original). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| First button | Nothing / Bold / Italic / Underline / Strikethrough / Spoiler / Code / Codeblock / Quote / Superscript / Smallcaps / Full width / Upsidedown / Varied caps / Leet (1337) / Extra thicc / First caps / Uppercase / Lowercase (default: Bold) |
| Second button | Nothing / Bold / Italic / Underline / Strikethrough / Spoiler / Code / Codeblock / Quote / Superscript / Smallcaps / Full width / Upsidedown / Varied caps / Leet (1337) / Extra thicc / First caps / Uppercase / Lowercase (default: Italic) |
| Third button | Nothing / Bold / Italic / Underline / Strikethrough / Spoiler / Code / Codeblock / Quote / Superscript / Smallcaps / Full width / Upsidedown / Varied caps / Leet (1337) / Extra thicc / First caps / Uppercase / Lowercase (default: Strikethrough) |
| Toolbar style | Text / Icons (default: Icons). Switches between icons and text as the toolbar buttons. |
| Superscript | Switch, on by default. Text between two Superscript wrappers is converted when you send. |
| Smallcaps | Switch, on by default. Text between two Smallcaps wrappers is converted when you send. |
| Full width | Switch, on by default. Text between two Full width wrappers is converted when you send. |
| Upsidedown | Switch, on by default. Text between two Upsidedown wrappers is converted when you send. |
| Varied caps | Switch, on by default. Text between two Varied caps wrappers is converted when you send. |
| Leet (1337) | Switch, off by default. Text between two Leet (1337) wrappers is converted when you send. |
| Extra thicc | Switch, off by default. Text between two Extra thicc wrappers is converted when you send. |
| First caps | Switch, off by default. Text between two First caps wrappers is converted when you send. |
| Uppercase | Switch, off by default. Text between two Uppercase wrappers is converted when you send. |
| Lowercase | Switch, off by default. Text between two Lowercase wrappers is converted when you send. |
| Superscript wrapper | string, default ^^. The wrapper for superscripted text. |
| Smallcaps wrapper | string, default %%. The wrapper to make Smallcaps. |
| Full width wrapper | string, default ##. The wrapper for E X P A N D E D  T E X T. |
| Upsidedown wrapper | string, default &&. The wrapper to flip the text upsidedown. |
| Varied caps wrapper | string, default ==. The wrapper to VaRy the capitalization. |
| Leet (1337) wrapper | string, default ++. The wrapper to talk in 13375p34k. |
| Extra thicc wrapper | string, default $$. The wrapper to get 乇乂下尺卂 下卄工匚匚. |
| First caps wrapper | string, default --. The wrapper to capitalize the first letter. |
| Uppercase wrapper | string, default >>. The wrapper to convert to uppercase. |
| Lowercase wrapper | string, default <<. The wrapper to convert to lowercase. |
| Fullwidth style | T H I S / ｔｈｉｓ (default: ｔｈｉｓ). Which style of fullwidth formatting should be used. |
| Reorder upsidedown text | Switch, on by default. Having this enabled reorders the upside down text to make it in-order. |
| Start VaRiEd caps with capital | Switch, on by default. Enabling this starts a varied text string with a capital. |
| Format chaining | Inner / Outer (default: Outer). Swaps priority of wrappers between inner first and outer first. Outer: ^^a %%b%%^^ makes the smallcaps first, then superscripts the lot. |
| What gets formatted | The whole draft / The last line / The last word (default: The whole draft). A plugin isn't told where your selection is, so a button formats one of these instead. |
| Take a format off again when it's already there | Switch, on by default |

## Keybinds

- Make the draft bold (Settings → Keybinds)
- Make the draft italic (Settings → Keybinds)
- Underline the draft (Settings → Keybinds)
- Strike through the draft (Settings → Keybinds)
- Put the draft in inline code (Settings → Keybinds)
- Hide the draft in a spoiler (Settings → Keybinds)
- Quote the draft (Settings → Keybinds)
- Put the draft in a code block (Settings → Keybinds)
- Superscript the draft (Settings → Keybinds)
- Put the draft in smallcaps (Settings → Keybinds)
- Make the draft full width (Settings → Keybinds)
- Turn the draft upside down (Settings → Keybinds)
- Vary the draft's capitals (Settings → Keybinds)
- Write the draft in leet (Settings → Keybinds)
- Make the draft extra thicc (Settings → Keybinds)
- Capitalise the draft's first letters (Settings → Keybinds)
- Put the draft in uppercase (Settings → Keybinds)
- Put the draft in lowercase (Settings → Keybinds)

## Permissions

- `keybinds`: offers actions you can bind to keys; it never sees your keys
- `servers.read`: reads server details
- `messages.intercept`: can change what you send

## What differs from the original

- A plugin is not told where the cursor or the selection is, so the original’s wrapping of the selected text is replaced by a choice of the whole draft, its last line or its last word.
- The composer takes three plugin buttons, so the toolbar is three buttons whose format you choose (any of the eighteen); every format has a key binding in Settings > Keybinds. There is no toolbar to open on hover or click, to close on send, to move left or right, or to set the opacity and font size of: Yapfast draws the composer's buttons.
- Added: a Quote format, what a button formats (draft, last line or last word) and taking a format off again.
- Wrappers are not converted inside code, after a backslash, or inside <...> (mentions, emoji).
