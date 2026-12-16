pub struct PermissionItem {
    pub flag: &'static str,
    pub bit: u64,
    pub label: &'static str,
    pub description: &'static str,
}

pub struct PermissionGroup {
    pub id: &'static str,
    pub title: &'static str,
    pub channel_types: &'static [&'static str],
    pub items: &'static [PermissionItem],
}

pub const SPACE_PERMISSION_GROUPS: &[PermissionGroup] = &[
    PermissionGroup {
        id: "general",
        title: "General Space Permissions",
        channel_types: &[],
        items: &[
            PermissionItem {
                flag: "ViewChannel",
                bit: 131072,
                label: "View Channels",
                description: "Allow members to view channels by default",
            },
            PermissionItem {
                flag: "ManageChannels",
                bit: 4,
                label: "Manage Channels",
                description: "Allow members to create, edit or delete channels",
            },
            PermissionItem {
                flag: "ManageRoles",
                bit: 8,
                label: "Manage Roles",
                description: "Allows members to create new roles and edit or delete roles lower than their highest role",
            },
            PermissionItem {
                flag: "CreateExpressions",
                bit: 64,
                label: "Create Expressions",
                description: "Allow members to create emoji and stickers in this space",
            },
            PermissionItem {
                flag: "ManageExpressions",
                bit: 32,
                label: "Manage Expressions",
                description: "Allow members to edit or delete emoji and stickers in this space",
            },
            PermissionItem {
                flag: "ManageSpace",
                bit: 2,
                label: "Manage Space",
                description: "Allow members to change this space",
            },
        ],
    },
    PermissionGroup {
        id: "membership",
        title: "Membership Permissions",
        channel_types: &[],
        items: &[
            PermissionItem {
                flag: "CreateInvites",
                bit: 65536,
                label: "Create Invites",
                description: "Allow members to invite new people to this space",
            },
            PermissionItem {
                flag: "ChangeNickname",
                bit: 70368744177664,
                label: "Change Nickname",
                description: "Allow members to change their own nickname",
            },
            PermissionItem {
                flag: "ManageNicknames",
                bit: 32768,
                label: "Manage Nicknames",
                description: "Allow members to change other members' nicknames",
            },
            PermissionItem {
                flag: "KickMembers",
                bit: 512,
                label: "Kick Members",
                description: "Kick will remove other members from this space. Kicked members can rejoin if they have another invite.",
            },
            PermissionItem {
                flag: "BanMembers",
                bit: 1024,
                label: "Ban Members",
                description: "Ban will remove members from this space and prevent them from rejoining until they are unbanned",
            },
        ],
    },
    PermissionGroup {
        id: "text",
        title: "Text Channel Permissions",
        channel_types: &[],
        items: &[
            PermissionItem {
                flag: "SendMessages",
                bit: 262144,
                label: "Send Messages",
                description: "Allow members to send messages in text channels",
            },
            PermissionItem {
                flag: "SendMessagesInThreads",
                bit: 8589934592,
                label: "Send Messages in Threads",
                description: "Allow members to send messages in threads and forum topics",
            },
            PermissionItem {
                flag: "CreatePublicThreads",
                bit: 2147483648,
                label: "Create Public Threads",
                description: "Allow members to create threads everyone in the channel can see",
            },
            PermissionItem {
                flag: "CreatePrivateThreads",
                bit: 4294967296,
                label: "Create Private Threads",
                description: "Allow members to create invite-only threads",
            },
            PermissionItem {
                flag: "EmbedLinks",
                bit: 4194304,
                label: "Embed Links",
                description: "Allow members to embed links in messages",
            },
            PermissionItem {
                flag: "AttachFiles",
                bit: 8388608,
                label: "Attach Files",
                description: "Allow members to attach files in messages",
            },
            PermissionItem {
                flag: "AddReactions",
                bit: 536870912,
                label: "Add Reactions",
                description: "Allow members to add emoji reactions to messages",
            },
            PermissionItem {
                flag: "MentionEveryone",
                bit: 268435456,
                label: "Mention Everyone",
                description: "Allow members to mention @everyone and @here in messages",
            },
            PermissionItem {
                flag: "UseExternalEmojis",
                bit: 17179869184,
                label: "Use External Emojis",
                description: "Allow members to use emojis from other spaces or their own in their messages",
            },
            PermissionItem {
                flag: "UseExternalStickers",
                bit: 34359738368,
                label: "Use External Stickers",
                description: "Allow members to use stickers from other spaces in their messages",
            },
            PermissionItem {
                flag: "ManageMessages",
                bit: 1048576,
                label: "Manage Messages",
                description: "Allow members to delete other members messages",
            },
            PermissionItem {
                flag: "PinMessages",
                bit: 2097152,
                label: "Pin Messages",
                description: "Allow members to pin and unpin messages",
            },
            PermissionItem {
                flag: "ManageThreads",
                bit: 1073741824,
                label: "Manage Threads",
                description: "Allow members to rename, lock, archive, pin and delete threads and forum topics, and see every private thread",
            },
            PermissionItem {
                flag: "BypassSlowmode",
                bit: 134217728,
                label: "Bypass Slowmode",
                description: "Allow members to send messages without waiting for slowmode",
            },
            PermissionItem {
                flag: "ReadMessageHistory",
                bit: 524288,
                label: "Read Message History",
                description: "Allow members to read message history",
            },
        ],
    },
    PermissionGroup {
        id: "voice",
        title: "Voice Channel Permissions",
        channel_types: &[],
        items: &[
            PermissionItem {
                flag: "Connect",
                bit: 274877906944,
                label: "Connect",
                description: "Allow members to connect to voice channels",
            },
            PermissionItem {
                flag: "Speak",
                bit: 549755813888,
                label: "Speak",
                description: "Allow members to speak in voice channels",
            },
            PermissionItem {
                flag: "UseVAD",
                bit: 2199023255552,
                label: "Use Voice Activity",
                description: "Allow members to speak using voice activity detection. Without this permission, members must use push-to-talk.",
            },
            PermissionItem {
                flag: "UseSoundboard",
                bit: 17592186044416,
                label: "Use Soundboard",
                description: "Allow members to play sounds from the soundboard in voice channels.",
            },
            PermissionItem {
                flag: "UseExternalSounds",
                bit: 68719476736,
                label: "Use External Sounds",
                description: "Allow members to play sounds from other spaces and their personal sounds.",
            },
            PermissionItem {
                flag: "MuteMembers",
                bit: 4096,
                label: "Mute Members",
                description: "Allow members to mute other members in voice channels",
            },
            PermissionItem {
                flag: "DeafenMembers",
                bit: 8192,
                label: "Deafen Members",
                description: "Allow members to deafen other members in voice channels",
            },
            PermissionItem {
                flag: "MoveMembers",
                bit: 16384,
                label: "Move Members",
                description: "Allow members to move other members between voice channels and disconnect them",
            },
        ],
    },
    PermissionGroup {
        id: "advanced",
        title: "Advanced Permissions",
        channel_types: &[],
        items: &[PermissionItem {
            flag: "Administrator",
            bit: 1,
            label: "Administrator",
            description: "Members with this permission will have every permission. This is a dangerous permission to grant.",
        }],
    },
];

pub const CHANNEL_PERMISSION_GROUPS: &[PermissionGroup] = &[
    PermissionGroup {
        id: "general",
        title: "General Channel Permissions",
        channel_types: &["text", "voice", "category"],
        items: &[
            PermissionItem {
                flag: "ViewChannel",
                bit: 131072,
                label: "View Channel",
                description: "Allow members to view this channel",
            },
            PermissionItem {
                flag: "ManageChannels",
                bit: 4,
                label: "Manage Channel",
                description: "Allow members to edit or delete this channel",
            },
            PermissionItem {
                flag: "ManageRoles",
                bit: 8,
                label: "Manage Permissions",
                description: "Allow members to edit this channel's permission overwrites",
            },
        ],
    },
    PermissionGroup {
        id: "text",
        title: "Text Channel Permissions",
        channel_types: &["text", "category"],
        items: &[
            PermissionItem {
                flag: "SendMessages",
                bit: 262144,
                label: "Send Messages",
                description: "Allow members to send messages in this channel",
            },
            PermissionItem {
                flag: "SendMessagesInThreads",
                bit: 8589934592,
                label: "Send Messages in Threads",
                description: "Allow members to send messages in threads and forum topics",
            },
            PermissionItem {
                flag: "CreatePublicThreads",
                bit: 2147483648,
                label: "Create Public Threads",
                description: "Allow members to create threads everyone in the channel can see",
            },
            PermissionItem {
                flag: "CreatePrivateThreads",
                bit: 4294967296,
                label: "Create Private Threads",
                description: "Allow members to create invite-only threads",
            },
            PermissionItem {
                flag: "EmbedLinks",
                bit: 4194304,
                label: "Embed Links",
                description: "Allow members to embed links",
            },
            PermissionItem {
                flag: "AttachFiles",
                bit: 8388608,
                label: "Attach Files",
                description: "Allow members to attach files",
            },
            PermissionItem {
                flag: "MentionEveryone",
                bit: 268435456,
                label: "Mention Everyone",
                description: "Allow members to @mention @everyone and @here",
            },
            PermissionItem {
                flag: "AddReactions",
                bit: 536870912,
                label: "Add Reactions",
                description: "Allow members to add emoji reactions to messages",
            },
            PermissionItem {
                flag: "UseExternalEmojis",
                bit: 17179869184,
                label: "Use External Emojis",
                description: "Allow members to use emojis from other spaces",
            },
            PermissionItem {
                flag: "UseExternalStickers",
                bit: 34359738368,
                label: "Use External Stickers",
                description: "Allow members to use stickers from other spaces",
            },
            PermissionItem {
                flag: "ManageMessages",
                bit: 1048576,
                label: "Manage Messages",
                description: "Allow members to delete others' messages",
            },
            PermissionItem {
                flag: "PinMessages",
                bit: 2097152,
                label: "Pin Messages",
                description: "Allow members to pin and unpin messages",
            },
            PermissionItem {
                flag: "ManageThreads",
                bit: 1073741824,
                label: "Manage Threads",
                description: "Allow members to rename, lock, archive, pin and delete threads and forum topics, and see every private thread",
            },
            PermissionItem {
                flag: "BypassSlowmode",
                bit: 134217728,
                label: "Bypass Slowmode",
                description: "Allow members to send messages in this channel without waiting for slowmode",
            },
            PermissionItem {
                flag: "ReadMessageHistory",
                bit: 524288,
                label: "Read Message History",
                description: "Allow members to read past messages",
            },
        ],
    },
    PermissionGroup {
        id: "voice",
        title: "Voice Channel Permissions",
        channel_types: &["voice", "category"],
        items: &[
            PermissionItem {
                flag: "Connect",
                bit: 274877906944,
                label: "Connect",
                description: "Allow members to connect to this voice channel",
            },
            PermissionItem {
                flag: "Speak",
                bit: 549755813888,
                label: "Speak",
                description: "Allow members to speak in this voice channel",
            },
            PermissionItem {
                flag: "UseVAD",
                bit: 2199023255552,
                label: "Use Voice Activity",
                description: "Allow members to speak using voice activity detection. Without this permission, members must use push-to-talk.",
            },
            PermissionItem {
                flag: "UseSoundboard",
                bit: 17592186044416,
                label: "Use Soundboard",
                description: "Allow members to play sounds from the soundboard in voice channels.",
            },
            PermissionItem {
                flag: "UseExternalSounds",
                bit: 68719476736,
                label: "Use External Sounds",
                description: "Allow members to play sounds from other spaces and their personal sounds.",
            },
            PermissionItem {
                flag: "MuteMembers",
                bit: 4096,
                label: "Mute Members",
                description: "Allow members to mute other members in this voice channel",
            },
            PermissionItem {
                flag: "DeafenMembers",
                bit: 8192,
                label: "Deafen Members",
                description: "Allow members to deafen other members in this voice channel",
            },
            PermissionItem {
                flag: "MoveMembers",
                bit: 16384,
                label: "Move Members",
                description: "Allow members to move other members between voice channels and disconnect them",
            },
        ],
    },
];
