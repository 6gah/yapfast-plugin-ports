# More Commands

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Slash commands for dice, coins, choices, a magic 8-ball, random numbers, cat and dog pictures, text transforms, mock, uwu, Morse code, script letters, kaomoji faces, word counts and the time. A port of Equicord's MoreCommands.

**Port of** [MoreCommands](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/moreCommands) (Equicord, by ArjixWasTaken, Amy, Samu, zyqunix, Shady Goat, thororen, Korbo, verticalsync., Samwich, Fafa, Jacob.Tm, voidbbg, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Add Freaky Ending | Switch, off by default. Add 👅 or ❤️ at the end |
| Uwu Every Message | Switch, off by default. Make every single message uwuified (messages with code blocks are left alone) |
| Send Answers | Switch, on by default. Send the answer to the conversation. Off shows it only to you. |
| Ask answers | A list: Answer. Answers for /ask: one is picked at random. |

## Commands

- `/choose choices`: Pick one of several options at random
- `/rolldice sides? count?`: Roll one or more dice
- `/flipcoin`: Flip a coin
- `/ask question`: Ask a yes or no question and get an answer
- `/randomanimal animal`: Send a random animal picture
- `/randomnumber min max`: A random whole number between two values
- `/transform text how? repeat?`: Change the case of some text, repeat it or reverse it
- `/wordcount text`: Count the words and letters in some text
- `/gettime hours?`: What time it is in UTC
- `/ping`: Answers Pong!, only to you
- `/echo message?`: Shows a line only to you
- `/lenny message?`: Sends a message with a lenny face
- `/mock message`: Sends text in mOcKiNg case
- `/slap victim`: Slaps someone or something with a large trout
- `/freaky message?`: Sends text in flowing script letters
- `/morse text`: Turns text into Morse code, or Morse code back into text
- `/uwuify message`: Sends text the uwu way
- `/face face message?`: Sends a kaomoji face

## Permissions

- `messages.intercept`: can change what you send
- `messages.send`: can send messages as you
- `network`: connects to the sites it lists, and can have Discord open links to them as you
- hosts: `api.thecatapi.com`, `api.thedogapi.com`

## What differs from the original

- Left out: systeminfo and getuptime (a plugin cannot read the computer), nekos, anime-boys, gifroulette and imgtogif (other services and pictures), friendcloud (Yapfast doesn't give plugins who you talk to most), countdown, the Unicode normalize option of transform, and uwuifying all of Discord's own text.
- Added: a switch to show an answer only to you instead of sending it, your own answers for /ask, several dice at once, and more ways to transform text. The original's 23 face commands are one /face command with the face to pick.
- The cat and dog pictures come from the same public services the original used; the link is sent, not the picture.
- /ping and /echo answer only to you, as the original's did as Clyde.
