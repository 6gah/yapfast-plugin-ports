# PetPet

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Pet anyone: /petpet makes the head-pat GIF from a person's avatar, a picture link or the last picture in the chat, and sends it. Pick the size, speed, squish, shape and background, or right-click a picture or a person. Heads up: it fetches links you give it from any website, reads messages to find the picture, and sends the GIF itself when it is done, which can be more than five seconds after you ask. A port of Vencord's petpet and Equicord's PetPet.

**Port of** [petpet](https://github.com/Vendicated/Vencord/tree/main/src/plugins/petpet) (Vencord, by Ven, u32, GPL-3.0-or-later); [PetPet](https://github.com/Equicord/Equicord/tree/main/src/plugins/petpet) (Equicord, by Ven, u32, GPL-3.0-or-later); [petpet frames (pet0.gif to pet9.gif)](https://github.com/VenPlugs/petpet) (VenPlugs/petpet, a powercord plugin, by Vendicated, Apache-2.0); [the petpet generator the frames come from](https://benisland.neocities.org/petpet/) (Benisland's petpet, by Benisland, not stated). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| The GIF | heading. The defaults for /petpet; each can be given in the command too. |
| Resolution | integer, default 128. Width and height in pixels (Vencord's default is 128). A GIF over about 740 KB is more than one send carries, so it is made smaller on its own. |
| Delay between frames (ms) | integer, default 20. Rounded to the nearest 10. Browsers play anything under 20 ms at 100 ms, so 20 is the least. |
| Times it plays | integer, default 0. 0 plays forever. |
| The picture | heading. How the picture sits under the hand. |
| Size at rest (%) | slider, default 80. Vencord draws it at 80% of the GIF. |
| Squish (%) | slider, default 100. How far the hand squashes it; 100 is Vencord's, 0 never moves it. |
| Shape | Square (as Vencord) / Circle / Rounded square (default: Square (as Vencord)). The picture itself, cut before it is squashed. |
| Hand on the other side | Switch, off by default |
| Background | See-through / A colour (default: See-through). See-through is how Vencord's GIFs are. |
| Background colour | color, default #2b2d31 |
| Whose picture | heading |
| With no user or link | Say no picture was given / Pet my own avatar / Last picture in chat (default: Say no picture was given). Vencord answers "No Image specified!". |
| Menu row on pictures | Switch, on by default. Petpet this picture, in a picture's right-click menu: Yapfast has no attachment option for a command. |
| Menu row on people | Switch, on by default. Petpet their avatar, in a person's menu. |
| When it is made | heading |
| What to do with it | Send it in the chat / Save it as a file (default: Send it in the chat). Vencord puts it in the message box to send; Yapfast can't stage an attachment, so it is sent at once or saved. |
| Words sent with it | string |
| Send it as a spoiler | Switch, off by default |
| File name | string, default petpet.gif |
| Say when it starts | Switch, on by default. A toast while it is being made. |

## Commands

- `/petpet user? url? last? delay? resolution? size? squish? shape?`: Create a petpet gif. Give a user or a url; with neither, the setting says whose picture

## Permissions

- `messages.send`: can send messages as you
- `messages.send.background`: sends messages automatically, without you doing anything. Automated sending can get your Discord account banned.
- `messages.attach`: sends files it makes with the messages it sends, as you
- `messages.read`: reads your messages
- `media.read`: reads attachments and pictures
- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `files.save`: saves files where you choose
- `net.any`: can send your data to any website

## What differs from the original

- Making the GIF takes seconds (about 4 s at 128 px) and Yapfast counts a send as yours only five seconds after your command, so the plugin declares messages.send.background to send it when it is done, which the install review warns about; if a send is still refused, a toast that stays until clicked sends it.
- needs-host-API: command option of type attachment. /petpet's `image` option (a file picked in the command box) can't exist, so a picture in a message has its own menu row, Petpet this picture, and `last` takes the newest picture in the chat.
- needs-host-API: composer.attach (stage a file in the message box). Vencord opens its upload prompt with the GIF so you can add words and send; Yapfast sends it at once, with the words from the Words sent with it setting, or saves it as a file (What to do with it).
- needs-host-API: media.get at a requested size. Vencord asks Discord for a 2048 px avatar; Yapfast hands over only the picture it already holds (often about 128 px), so a big GIF of an avatar is soft. A link or a picture in a message is read at its full size.
- needs-host-API: people.get with the server avatar. The no-server-pfp option is gone: you get the avatar picture Yapfast holds for that person, which may be the one the server shows or the account's own, whichever Yapfast has.
- needs-host-API: messages.attach (or any send) from a body the plugin wrote, over one frame. A send carries 740 KB, so a GIF over that (a big resolution of a busy picture) is made again smaller on its own, and a toast says what size it was sent at.
- The GIF is made inside the plugin, with no canvas or gifenc: its own decoder (PNG, JPEG, GIF, WebP), bilinear drawing, a median-cut palette of 255 colours (from the first frame and the deepest press, drawn small) and the GIF writer. Vencord's numbers are kept: ten frames, the picture at 80% widening 0.02 and shortening 0.05 a step, nudged 0.1 across and 0.08 up. Colours are not identical to gifenc's, and a pixel under half opacity is clear (Vencord's: under 1/255).
- An animated avatar or GIF is pet by its first frame. A picture over 2 million pixels (about 1400 x 1400), or a file over 8 MB, is refused; a GIF is at most 1024 px (the plugin's memory and the quarter second a call may run, so the work is done in many small steps and a big GIF takes a few seconds).
- A link has to be https://, and is fetched from any site (the plugin asks for `net.any`, and says so in its description); Discord's own links are read from Yapfast's picture store instead. Vencord loads any link a browser can.
- An avatar has to have been on screen (a member list, a message or a profile) for Yapfast to hand it over; otherwise the toast says to open it first.
- Errors are toasts. Vencord replies with a bot message in the chat; only a wrong delay or resolution is answered as the command's own error line.
- Added: a settings page for the defaults (resolution up to 1024, frame delay, times it plays), the picture (size at rest, squish, square/circle/rounded shape, hand on the other side, see-through or coloured background), whose picture to pet with no user or link (say none, my avatar, or the last picture), what to do with it (send with words and spoiler, or save), the file name and a start toast; the command takes `size`, `squish`, `shape` and `last` too; and menu rows on a picture and on a person (each can be turned off).

## Notes

- Installing it asks for any website (a link you give /petpet is fetched from there) and for reading messages (to find the picture in a message or the last one in the chat). It reads nothing else and only ever sends the GIF it made, as a message from you.
- frames/ holds Vencord's petpet repository's ten hand frames, Apache-2.0 (frames/LICENSE-petpet-frames.txt), which GPL-3.0 takes.
