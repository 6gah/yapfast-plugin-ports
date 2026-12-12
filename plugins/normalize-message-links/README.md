# Normalize Message Links

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Yapfast's Copy Message Link already gives a plain discord.com link, with no ptb. or canary. in it, which is all the original does (Equicord's NormalizeMessageLinks changes what Copy Message Link copies), so this port has nothing left to change. It stays so the original's name is found, and does nothing.

**Port of** [NormalizeMessageLinks](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/normalizeMessageLinks) (Equicord, by bb010g, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Permissions


## What differs from the original

- The original changes the host of the link Copy Message Link puts on the clipboard. Yapfast's own Copy Message Link already builds a discord.com link whatever app you are on, so there is nothing for the port to change and it does nothing. An earlier version rewrote ptb. and canary. links in messages you send, which the original never does; that is removed.
