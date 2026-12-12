# Polish Wording

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Tidies your messages as you send them: puts the apostrophes back in dont and youre, optionally expands contractions, capitalises sentences, and adds full stops. Code, links and the words you list are left alone. Heads up: it changes what you send, and the full-stop switch can annoy people. A port of Equicord's PolishWording.

**Port of** [PolishWording](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/polishWording) (Equicord, by Samwich, WKoA, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Quick disable | Switch, off by default. Turns off message modifying without turning the plugin off. |
| Words that will not be capitalised | string. Comma separated. |
| Ensure contractions contain apostrophes | Switch, on by default. dont becomes don't, youre becomes you're. Words that are also words without the apostrophe (ill, shed, wed) are left alone. |
| Expand contractions | Switch, off by default. don't becomes do not. |
| Capitalise sentences | Switch, off by default |
| Punctuate sentences | Switch, off by default. Adds a full stop at the end of each line that ends in a letter or number. |
| How often a full stop is added (%) | slider, default 100. Percent period frequency (this majorly annoys some people). |

## Permissions

- `messages.intercept`: can change what you send

## What differs from the original

- Words that are real words without their apostrophe (ill, shed, wed, its, lets, were, id) are never turned into contractions.
- A full stop is added by chance at the frequency you set, from the clock, since a plugin has no random numbers.

## Notes

- Code spans and links are left as they are in every step.
