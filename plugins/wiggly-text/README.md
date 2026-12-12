# Wiggly Text

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A markdown of its own that makes words wiggle: write <~text~>, ^~text~^ or )~text~( and the words between bob, or run through the rainbow, with the delimiters taken off the screen, for everyone who has this plugin on. Pick a style for each, add a pair of your own, and /wiggle writes one into the composer. Nothing you send changes: people without the plugin see the delimiters as typed. A port of Equicord's WigglyText.

**Port of** [WigglyText](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/wigglyText) (Equicord, by nexpid, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Left And Right | Wiggle / Rainbow / Off (default: Wiggle). By typing <~text~> |
| Up And Down | Wiggle / Rainbow / Off (default: Wiggle). By typing ^~text~^ |
| In A Circle | Wiggle / Rainbow / Off (default: Wiggle). By typing )~text~( |
| Custom Open | string. A pair of your own opens with this, such as {~. Leave either side empty for none. |
| Custom Close | string. And closes with this, such as ~}. |
| Custom Style | Wiggle / Rainbow (default: Rainbow). How your own pair is drawn |
| Hide Delimiters | Switch, on by default. Show <~text~> as just its words, as the original does. Only on your screen: what is sent never changes. |
| Own Messages | Switch, on by default. Make your own messages wiggle too |

## Commands

- `/wiggle text way?`: Write wiggly text into the composer

## Permissions

- `messages.read`: reads your messages
- `messages.filter`: can hide messages from you

## What differs from the original

- Yapfast shows each pair as just its words (a decoration's replace takes <~ and ~> off your screen only), as the original draws it. Nothing is rewritten before sending, as in the original, so people without the plugin see the delimiters; copy, reply and edit take the real text. Needs the messages.filter permission, which Yapfast words as able to change what messages say on your screen. Hide Delimiters turns it off.
- When the words between a pair also appear elsewhere in the message, that pair keeps its delimiters and the whole span moves, since a mark styles every place the text says its words. A pair that is also typed inside code (backticks or a fence) keeps its delimiters everywhere, since Yapfast's replace hits every appearance of the text; the marks may still name its words.
- The delimiters are taken off from Discord's own text, so a pair holding a mention or custom emoji loses them too. On a host that sends no raw text, the rendered text is read instead, and such a pair keeps its delimiters.
- Yapfast has one wiggle (each letter bobs a little after the one before it), so left-and-right, up-and-down and in-a-circle all move the same way; each syntax can be drawn as a wiggle or a rainbow, or turned off, instead.
- The original's intensity slider has no match: a mark takes no size or speed (needs-host-API: mark intensity/direction).
- Markdown inside a pair (bold, italics) is split into its pieces, each moving on its own; links, mentions, emoji and code inside never move.
- Added: a style per syntax, a pair of delimiters of your own, hiding the delimiters, leaving your own messages still, and /wiggle, which writes the syntax into the composer.
