# Badges

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

A Badges row in a person's menu that opens a window with all their Discord badges, each with its picture and what it says; a bot's badge keeps its link. A light take on Yapfast's own badge window, made from the badges their profile already carries.

**Port of** [Badge window](https://github.com/yapfast/yapfast/pull/350) (Yapfast, by 6gah, see the pull request). Re-implemented from the original's behaviour; no code of it is used.

## Permissions

- `people.read`: reads people's profiles
- `open.app`: opens other apps

## What differs from the original

- This is a light take on Yapfast's own badge window, not a Vencord plugin. Checked first: Yapfast already draws a person's badges on their card and full profile, each with its words on hover (a levelling badge with Discord's level card), and nothing yet opens a badge window; this adds that window.
- It opens from a Badges row in a person's menu (and so from a profile's more menu), not from a click on a badge. needs-host-API: a native badge click hook (the host telling a plugin which profile badge was clicked, with its person), which also blocks the pull request's clicked badge coming first with its row marked.
- The rows come from the badges the profile already carries (people.badges): each badge's picture and what it says, in Discord's order, and a bot's badge keeps its link as an Open button. needs-host-API: a badge directory read (what GET /users/{id}/badges gives: rarity, the level reached, when it was got, every level as pills, for your own window every badge there is with how far the next level is), so the rarity line, the Unlocked date, the level pills, the Not unlocked yet rows and the progress bar are missing.
- Your own window is titled Your Badges and lists the badges you have, not every badge there is. Others' is titled with their name, then Badges; the title, the Loading the badges... line and the reason Discord gave when it says no are the pull request's words.
- The rows are Yapfast's native list rows (picture, name), so the 48 px pictures, the 15 px semibold name and the open-first ordering of the pull request's own window can't be matched exactly; it has no settings, as the pull request adds none.
