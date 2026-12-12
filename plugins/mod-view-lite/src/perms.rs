//! Discord's permissions as a role's Permissions tab groups and words them (Yapfast's own list,
//! crates/yapfast-core/src/application/server_settings/permissions.rs at plugins-next3 round13),
//! so All Granted Permissions can name each permission, its group and what it does.

/// A group, its heading, and its permissions: bit, title, description.
pub const GROUPS: &[(&str, &[(u32, &str, &str)])] = &[
    (
        "General Server Permissions",
        &[
            (10, "View Channels", "Allows members to view channels by default (excluding private channels)."),
            (4, "Manage Channels", "Allows members to create, edit, or delete channels."),
            (28, "Manage Roles", "Allows members to create new roles and edit or delete roles lower than their highest role. Also allows members to change permissions of individual channels that they have access to."),
            (43, "Create Expressions", "Allows members to add custom emoji, stickers, and sounds in this server."),
            (30, "Manage Expressions", "Allows members to edit or remove custom emoji, stickers, and sounds in this server."),
            (7, "View Audit Log", "Allows members to view a record of who made which changes in this server."),
            (19, "View Server Insights", "Allows members to view Server Insights, which shows data on community growth, engagement, and more. This will allow them to see certain data about channel activity, even for channels they cannot access."),
            (29, "Manage Webhooks", "Allows members to create, edit, or delete webhooks, which can post messages from other apps or sites into this server."),
            (5, "Manage Server", "Allow members to change this server's name, switch regions, view all invites, add apps to this server and create and update AutoMod rules."),
        ],
    ),
    (
        "Membership Permissions",
        &[
            (0, "Create Invite", "Allows members to invite new people to this server."),
            (26, "Change Nickname", "Allows members to change their own nickname, a custom name for just this server."),
            (27, "Manage Nicknames", "Allows members to change the nicknames of other members."),
            (1, "Kick, Approve, and Reject Members", "Kick will remove other members from this server. Kicked members will be able to rejoin if they have another invite. If the server enables Member Requirements, this permission enables the ability to approve or reject members who request to join."),
            (2, "Ban Members", "Allows members to permanently ban and delete the message history of other members from this server."),
            (40, "Timeout Members", "When you put a user in timeout they will not be able to send messages in chat, reply within threads, react to messages, or speak in voice or Stage channels."),
        ],
    ),
    (
        "Text Channel Permissions",
        &[
            (11, "Send Messages and Create Posts", "Allow members to send messages in text channels and create posts in forum channels."),
            (38, "Send Messages in Threads and Posts", "Allow members to send messages in threads and in posts on forum channels."),
            (35, "Create Public Threads", "Allow members to create threads that everyone in a channel can view."),
            (36, "Create Private Threads", "Allow members to create invite-only threads."),
            (14, "Embed Links", "Allows links that members share to show embedded content in text channels."),
            (15, "Attach Files", "Allows members to upload files or media in text channels."),
            (6, "Add Reactions", "Allows members to add new emoji reactions to a message. If this permission is disabled, members can still react using any existing reactions on a message."),
            (18, "Use External Emoji", "Allows members to use emoji from other servers, if they’re a Discord Nitro member."),
            (37, "Use External Stickers", "Allows members to use stickers from other servers, if they’re a Discord Nitro member."),
            (17, "Mention @everyone, @here, and All Roles", "Allows members to use @everyone (everyone in the server) or @here (only online members in that channel). They can also @mention all roles, even if the role’s “Allow anyone to mention this role” permission is disabled."),
            (13, "Manage Messages", "Allows members to delete or remove embeds from messages by other members."),
            (51, "Pin Messages", "Allows members to pin or unpin any message."),
            (52, "Bypass Slowmode", "Allows members to send messages without being affected by slowmode."),
            (34, "Manage Threads and Posts", "Allows members to rename, delete, close, and turn on slow mode for threads and posts. They can also view private threads."),
            (16, "Read Message History", "Allows members to read previous messages sent in channels. If this permission is disabled, members only see messages sent when they are online. This does not fully apply to threads and forum posts."),
            (12, "Send Text-to-Speech Messages", "Allows members to send text-to-speech messages by starting a message with /tts. These messages can be heard by anyone focused on the channel."),
            (46, "Send Voice Messages", "Allows members to send voice messages."),
            (49, "Create Polls", "Allows members to create polls."),
        ],
    ),
    (
        "Voice Channel Permissions",
        &[
            (20, "Connect", "Allows members to join voice channels and hear others."),
            (21, "Speak", "Allows members to talk in voice channels. If this permission is disabled, members are default muted until somebody with the “Mute Members” permission un-mutes them."),
            (9, "Video", "Allows members to share their video, screen share, or stream a game in this server."),
            (42, "Use Soundboard", "Allows members to send sounds from server soundboard."),
            (45, "Use External Sounds", "Allows members to use sounds from other servers, if they're a Discord Nitro member."),
            (25, "Use Voice Activity", "Allows members to speak in voice channels by simply talking. If this permission is disabled, members are required to use Push-to-talk. Good for controlling background noise or noisy members."),
            (8, "Priority Speaker", "Allows members to be more easily heard in voice channels. When activated, the volume of others without this permission will be automatically lowered."),
            (22, "Mute Members", "Allows members to mute other members in voice channels for everyone."),
            (23, "Deafen Members", "Allows members to deafen other members in voice channels, which means they won’t be able to speak or hear others."),
            (24, "Move Members", "Allows members to disconnect or move other members between voice channels that the member with this permission has access to."),
            (48, "Set Voice Channel Status", "Allows members to create and edit voice channel status."),
        ],
    ),
    (
        "Apps Permissions",
        &[
            (31, "Use Application Commands", "Allows members to use commands from applications, including slash commands and context menu commands."),
            (39, "Use Activities", "Allows members to use Activities."),
            (50, "Use External Apps", "Allows apps that members have added to their account to post messages. When disabled, the messages will be private."),
        ],
    ),
    (
        "Stage Channel Permissions",
        &[
            (32, "Request to Speak", "Allow requests to speak in Stage channels. Stage moderators manually approve or deny each request."),
        ],
    ),
    (
        "Events Permissions",
        &[
            (44, "Create Events", "Allows members to create events."),
            (33, "Manage Events", "Allows members to edit and cancel events."),
        ],
    ),
    (
        "Advanced Permissions",
        &[
            (3, "Administrator", "Members with this permission will have every permission and will also bypass all channel specific permissions or restrictions (for example, these members would get access to all private channels)."),
        ],
    ),
];
