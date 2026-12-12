# Message Colors

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Shows colour codes like #FF0042, rgb(255, 0, 66) or hsl(340, 100%, 50%) in their own colour, right in the message. A port of Equicord's MessageColors.

**Port of** [MessageColors](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageColors) (Equicord, by Hen, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Render type | Text color / Block nearby / Background color (default: Text color). How to show the colour of a code |
| Enable short hex codes | Switch, on by default. Enable 3 char hex-code like #39f |
| Which codes count | Hex codes, rgb() and hsl() / Only long hex codes / Only hex codes (default: Hex codes, rgb() and hsl()). Short hex codes like #39f count when the switch above is on, except with Only long hex codes. |
| Most codes coloured in one message | integer, default 16 |
| Colour codes in your own messages too | Switch, on by default |

## Permissions

- `messages.read`: reads your messages

## What differs from the original

- Block nearby draws a row of small swatches under the message, each with its code, in place of a block beside each code in the text: a plugin can colour words in the text but can't set a block into it. The original's Block view (left, right or both sides) has nothing to choose between for that reason.
- Codes inside code blocks, inline code and links are skipped, and so are short all-digit codes such as #123, which are nearly always issue numbers.
- A colour's alpha (#rrggbbaa) is left out: the code shows in the solid colour.
- In the Text colour view, a colour that would vanish on the chat's ground (under 20% or over 85% lightness, such as #1e1e2e on a dark theme) is shown on a ground of itself with black or white words, as the Background view does.
- At most 16 codes are coloured in one message.
