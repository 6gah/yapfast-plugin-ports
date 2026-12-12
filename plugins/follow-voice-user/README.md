# Follow Voice User

> **Early development:** this ported plugin is very early, wasnt fully quality checked, and its looks and settings will be overhauled.

Follow a friend in voice chat: pick Follow User on a friend, and when they move into another call a bar offers to follow them there, and leaving when they leave is an option. A port of Equicord's FollowVoiceUser.

**Port of** [FollowVoiceUser](https://github.com/Equicord/Equicord/tree/8d63e9694b2ef5195806b3f8b2e03135a4b4ea2c/src/equicordplugins/followVoiceUser) (Equicord, by TheArmagan, GPL-3.0-or-later). Re-implemented from the original's behaviour; no code of it is used.

## Settings

| Setting | |
| --- | --- |
| Only follow the user when you are in a voice channel | Switch, on by default |
| Leave when user leaves | Switch, off by default. Leave the voice channel when the user leaves. (That can cause you to sometimes enter infinite leave/join loop) |

## Permissions

- `people.read`: reads people's profiles
- `servers.read`: reads server details
- `voice.read`: sees your calls
- `voice.control`: changes your microphone, speakers, their volumes and noise suppression, and can join or leave calls for you

## What differs from the original

- Checked against Yapfast's own features: Yapfast has no follow-a-friend into voice feature (its call dock, voice channel rows and Active Now only show where friends are), so the whole plugin is ported.
- The original switches the account's call by itself the moment the followed friend changes channel. Yapfast lets a plugin join a call only on a click (voice.join needs a recent user gesture), so a toast under the banners says who moved and where, with a Join button; one click follows. Leaving when they leave needs no click and happens by itself, as in the original.
- The original adds a Follow User checkbox to a friend's user menu. Yapfast's plugin menu rows are fixed rows with no check mark, so Follow User toggles: choosing it again on the followed friend stops following, and a toast says which happened. The row shows on every other person's menu and a non-friend gets a toast saying only a friend can be followed (the original hides the row for non-friends; a menu row can't test friendship).
- Who moved is read from the voice_join and voice_leave events, which cover any voice channel or DM call the sidebar lists, not only the account's own call, as the original's voice state updates do. Following is kept in memory only, as in the original: a restart stops it.

## Notes

- The Join button is the click voice.join needs; with Only follow the user when you are in a voice channel on (the default) the toast shows only while this account is in a call.
