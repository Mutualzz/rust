use std::sync::LazyLock;

use regex::Regex;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileLinkKind {
    Youtube,
    Twitch,
    Spotify,
    Soundcloud,
    Apple,
    Deezer,
    Bandcamp,
    Github,
    Discord,
    Twitter,
    Instagram,
    Tiktok,
    Linkedin,
    Reddit,
    Linktree,
    Website,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileEmbedProvider {
    Youtube,
    Twitch,
    Soundcloud,
    Spotify,
    Apple,
    Deezer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileUrlResourceType {
    Video,
    Channel,
    Playlist,
    Track,
    Album,
    Artist,
    Song,
    Clip,
    Profile,
    Post,
    Repository,
    Invite,
    Page,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedProfileUrl {
    pub kind: ProfileLinkKind,
    pub resource_type: ProfileUrlResourceType,
    pub label: String,
    pub detail: Option<String>,
    pub color: &'static str,
    pub hostname: String,
    pub embed_url: Option<String>,
    pub embed_provider: Option<ProfileEmbedProvider>,
    pub resource_id: Option<String>,
}

const GENERIC_LABELS: [&str; 20] = [
    "",
    "my link",
    "new link",
    "link",
    "website",
    "youtube",
    "twitch",
    "spotify",
    "soundcloud",
    "apple music",
    "deezer",
    "bandcamp",
    "github",
    "discord",
    "x / twitter",
    "instagram",
    "tiktok",
    "linkedin",
    "reddit",
    "linktree",
];

const TWITCH_PARENT: &str = "localhost";

pub fn platform_color(kind: ProfileLinkKind) -> &'static str {
    match kind {
        ProfileLinkKind::Youtube => "#FF0000",
        ProfileLinkKind::Twitch => "#9146FF",
        ProfileLinkKind::Spotify => "#1DB954",
        ProfileLinkKind::Soundcloud => "#FF5500",
        ProfileLinkKind::Apple => "#FA243C",
        ProfileLinkKind::Deezer => "#A238FF",
        ProfileLinkKind::Bandcamp => "#629AA9",
        ProfileLinkKind::Github => "#24292F",
        ProfileLinkKind::Discord => "#5865F2",
        ProfileLinkKind::Twitter => "#1DA1F2",
        ProfileLinkKind::Instagram => "#E4405F",
        ProfileLinkKind::Tiktok => "#EE1D52",
        ProfileLinkKind::Linkedin => "#0A66C2",
        ProfileLinkKind::Reddit => "#FF4500",
        ProfileLinkKind::Linktree => "#43E55E",
        ProfileLinkKind::Website => "#6366F1",
    }
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("static profile link pattern")
}

static YOUTUBE_PATH_VIDEO: LazyLock<Regex> =
    LazyLock::new(|| regex(r"/(?:watch/|embed/|shorts/|live/|v/)([a-zA-Z0-9_-]{11})"));
static YOUTUBE_ID: LazyLock<Regex> = LazyLock::new(|| regex(r"^[a-zA-Z0-9_-]{11}$"));
static YOUTUBE_HANDLE: LazyLock<Regex> = LazyLock::new(|| regex(r"^/@([a-zA-Z0-9._-]+)"));
static YOUTUBE_CHANNEL: LazyLock<Regex> = LazyLock::new(|| regex(r"^/channel/([a-zA-Z0-9_-]+)"));
static YOUTUBE_CUSTOM: LazyLock<Regex> = LazyLock::new(|| regex(r"^/c/([a-zA-Z0-9._-]+)"));
static YOUTUBE_USER: LazyLock<Regex> = LazyLock::new(|| regex(r"^/user/([a-zA-Z0-9._-]+)"));
static TWITCH_VIDEO: LazyLock<Regex> = LazyLock::new(|| regex(r"^/videos/(\d+)"));
static TWITCH_CLIP: LazyLock<Regex> = LazyLock::new(|| regex(r"^/clip/([\w-]+)"));
static TWITCH_CHANNEL: LazyLock<Regex> = LazyLock::new(|| regex(r"^/([a-zA-Z0-9_]+)$"));
static SPOTIFY_RESOURCE: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:/intl-[a-z]{2}(?:-[a-z]{2,4})?)?/(track|album|playlist|artist|episode|show)/([a-zA-Z0-9]+)",
    )
});
static SOUNDCLOUD_SET: LazyLock<Regex> = LazyLock::new(|| regex(r"^/[\w-]+/sets/"));
static SOUNDCLOUD_TRACK: LazyLock<Regex> = LazyLock::new(|| regex(r"^/[\w-]+/[\w-]+"));
static SOUNDCLOUD_PROFILE: LazyLock<Regex> = LazyLock::new(|| regex(r"^/([\w-]+)$"));
static APPLE_RESOURCE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^/[a-z]{2}/(album|playlist|artist|song|music-video)/([^/]+)/(\d+)"));
static DEEZER_RESOURCE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"/(track|album|playlist|artist)/(\d+)"));
static DISCORD_INVITE: LazyLock<Regex> = LazyLock::new(|| regex(r"invite/([\w-]+)"));
static TIKTOK_HANDLE: LazyLock<Regex> = LazyLock::new(|| regex(r"^/@([a-zA-Z0-9._]+)"));

fn capture(pattern: &Regex, text: &str, group: usize) -> Option<String> {
    pattern
        .captures(text)
        .and_then(|captures| captures.get(group))
        .map(|found| found.as_str().to_owned())
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let Some(byte) = value
                .get(index + 1..index + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            decoded.push(byte);
            index += 3;
            continue;
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

pub fn slug_to_title(value: &str) -> String {
    let decoded = percent_decode(value);
    let mut spaced = String::with_capacity(decoded.len());
    let mut in_separator = false;
    for character in decoded.chars() {
        if character == '-' || character == '_' {
            if !in_separator {
                spaced.push(' ');
            }
            in_separator = true;
        } else {
            spaced.push(character);
            in_separator = false;
        }
    }
    let is_word = |character: char| character.is_ascii_alphanumeric() || character == '_';
    let mut titled = String::with_capacity(spaced.len());
    let mut previous_word = false;
    for character in spaced.chars() {
        if is_word(character) && !previous_word {
            titled.push(character.to_ascii_uppercase());
        } else {
            titled.push(character);
        }
        previous_word = is_word(character);
    }
    titled
}

fn build(
    kind: ProfileLinkKind,
    resource_type: ProfileUrlResourceType,
    label: &str,
    hostname: &str,
    detail: Option<String>,
    embed: Option<(ProfileEmbedProvider, String)>,
) -> ResolvedProfileUrl {
    let (embed_provider, embed_url) = match embed {
        Some((provider, url)) => (Some(provider), Some(url)),
        None => (None, None),
    };
    ResolvedProfileUrl {
        kind,
        resource_type,
        label: label.to_owned(),
        detail,
        color: platform_color(kind),
        hostname: hostname.to_owned(),
        embed_url,
        embed_provider,
        resource_id: None,
    }
}

fn query_param(parsed: &Url, key: &str) -> Option<String> {
    parsed
        .query_pairs()
        .find(|(name, _value)| name == key)
        .map(|(_name, value)| value.into_owned())
}

fn first_segment(path: &str) -> String {
    path.get(1..)
        .unwrap_or_default()
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn parts(path: &str) -> Vec<&str> {
    path.split('/').filter(|part| !part.is_empty()).collect()
}

fn parse_youtube(parsed: &Url, host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Youtube;
    use ProfileUrlResourceType::{Channel, Page, Playlist, Video};
    if !host.contains("youtube.com") && host != "youtu.be" {
        return None;
    }
    let from_query = query_param(parsed, "v");
    let from_short = (host == "youtu.be").then(|| first_segment(path));
    let video_id = from_query
        .clone()
        .filter(|id| YOUTUBE_ID.is_match(id))
        .or_else(|| capture(&YOUTUBE_PATH_VIDEO, path, 1))
        .or_else(|| from_short.filter(|id| YOUTUBE_ID.is_match(id)));
    if let Some(video_id) = video_id {
        let embed = format!("https://www.youtube.com/embed/{video_id}");
        return Some(build(
            Youtube,
            Video,
            "YouTube Video",
            host,
            Some(video_id),
            Some((ProfileEmbedProvider::Youtube, embed)),
        ));
    }
    if let Some(playlist) = query_param(parsed, "list")
        && (path.contains("/playlist") || from_query.is_some())
    {
        return Some(build(
            Youtube,
            Playlist,
            "YouTube Playlist",
            host,
            Some(playlist),
            None,
        ));
    }
    if let Some(handle) = capture(&YOUTUBE_HANDLE, path, 1) {
        return Some(build(
            Youtube,
            Channel,
            "YouTube Channel",
            host,
            Some(format!("@{handle}")),
            None,
        ));
    }
    for pattern in [&*YOUTUBE_CHANNEL, &*YOUTUBE_CUSTOM, &*YOUTUBE_USER] {
        if let Some(channel) = capture(pattern, path, 1) {
            return Some(build(
                Youtube,
                Channel,
                "YouTube Channel",
                host,
                Some(channel),
                None,
            ));
        }
    }
    if path == "/feed/subscriptions" || path == "/feed/trending" {
        return Some(build(Youtube, Page, "YouTube", host, None, None));
    }
    Some(build(
        Youtube,
        Page,
        "YouTube",
        host,
        (path != "/").then(|| path.to_owned()),
        None,
    ))
}

fn parse_twitch(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Twitch;
    use ProfileUrlResourceType::{Channel, Clip, Page, Video};
    if !host.contains("twitch.tv") {
        return None;
    }
    if let Some(video) = capture(&TWITCH_VIDEO, path, 1) {
        let embed = format!("https://player.twitch.tv/?video={video}&parent={TWITCH_PARENT}");
        return Some(build(
            Twitch,
            Video,
            "Twitch Video",
            host,
            Some(video),
            Some((ProfileEmbedProvider::Twitch, embed)),
        ));
    }
    let clip = capture(&TWITCH_CLIP, path, 1)
        .or_else(|| (host == "clips.twitch.tv").then(|| first_segment(path)));
    if let Some(clip) = clip {
        let embed = format!("https://clips.twitch.tv/embed?clip={clip}&parent={TWITCH_PARENT}");
        return Some(build(
            Twitch,
            Clip,
            "Twitch Clip",
            host,
            Some(clip),
            Some((ProfileEmbedProvider::Twitch, embed)),
        ));
    }
    if let Some(channel) = capture(&TWITCH_CHANNEL, path, 1)
        && !["directory", "downloads", "jobs"].contains(&channel.as_str())
    {
        let embed = format!("https://player.twitch.tv/?channel={channel}&parent={TWITCH_PARENT}");
        return Some(build(
            Twitch,
            Channel,
            "Twitch Channel",
            host,
            Some(channel),
            Some((ProfileEmbedProvider::Twitch, embed)),
        ));
    }
    Some(build(Twitch, Page, "Twitch", host, None, None))
}

fn parse_spotify(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileUrlResourceType::{Album, Artist, Page, Playlist, Track};
    if !host.contains("spotify.com") {
        return None;
    }
    let Some(captures) = SPOTIFY_RESOURCE.captures(path) else {
        return Some(build(
            ProfileLinkKind::Spotify,
            Page,
            "Spotify",
            host,
            None,
            None,
        ));
    };
    let resource = captures[1].to_lowercase();
    let id = captures[2].to_owned();
    let (label, resource_type) = match resource.as_str() {
        "track" | "episode" => ("Spotify Track", Track),
        "album" | "show" => ("Spotify Album", Album),
        "playlist" => ("Spotify Playlist", Playlist),
        _ => ("Spotify Artist", Artist),
    };
    let embed = format!("https://open.spotify.com/embed/{resource}/{id}");
    Some(ResolvedProfileUrl {
        resource_id: Some(id),
        ..build(
            ProfileLinkKind::Spotify,
            resource_type,
            label,
            host,
            None,
            Some((ProfileEmbedProvider::Spotify, embed)),
        )
    })
}

fn parse_linktree(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileUrlResourceType::{Page, Profile};
    if host != "linktr.ee" {
        return None;
    }
    match parts(path).first() {
        Some(handle) => Some(build(
            ProfileLinkKind::Linktree,
            Profile,
            "Linktree",
            host,
            Some(format!("@{handle}")),
            None,
        )),
        None => Some(build(
            ProfileLinkKind::Linktree,
            Page,
            "Linktree",
            host,
            None,
            None,
        )),
    }
}

fn soundcloud_embed(href: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(href.as_bytes()).collect();
    format!(
        "https://w.soundcloud.com/player/?url={}&color=%23ff5500&auto_play=false&hide_related=true&show_comments=false&show_user=true&show_reposts=false&show_teaser=false",
        encoded.replace('+', "%20")
    )
}

fn parse_soundcloud(host: &str, path: &str, href: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Soundcloud;
    use ProfileUrlResourceType::{Artist, Page, Playlist, Track};
    if !host.contains("soundcloud.com") {
        return None;
    }
    if SOUNDCLOUD_SET.is_match(path) {
        let detail = parts(path).last().map(|slug| slug_to_title(slug));
        return Some(build(
            Soundcloud,
            Playlist,
            "SoundCloud Playlist",
            host,
            detail,
            Some((ProfileEmbedProvider::Soundcloud, soundcloud_embed(href))),
        ));
    }
    if SOUNDCLOUD_TRACK.is_match(path) {
        let detail = parts(path).last().map(|slug| slug_to_title(slug));
        return Some(build(
            Soundcloud,
            Track,
            "SoundCloud Track",
            host,
            detail,
            Some((ProfileEmbedProvider::Soundcloud, soundcloud_embed(href))),
        ));
    }
    if let Some(profile) = capture(&SOUNDCLOUD_PROFILE, path, 1)
        && !["discover", "stream", "you", "pages"].contains(&profile.as_str())
    {
        return Some(build(
            Soundcloud,
            Artist,
            "SoundCloud Artist",
            host,
            Some(slug_to_title(&profile)),
            None,
        ));
    }
    Some(build(Soundcloud, Page, "SoundCloud", host, None, None))
}

fn parse_apple(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileUrlResourceType::{Album, Artist, Page, Playlist, Song};
    if !host.contains("music.apple.com") && !host.contains("itunes.apple.com") {
        return None;
    }
    let Some(captures) = APPLE_RESOURCE.captures(path) else {
        return Some(build(
            ProfileLinkKind::Apple,
            Page,
            "Apple Music",
            host,
            None,
            None,
        ));
    };
    let resource = &captures[1];
    let (label, resource_type, embed_type) = match resource {
        "song" | "music-video" => ("Apple Music Song", Song, "song"),
        "album" => ("Apple Music Album", Album, "album"),
        "playlist" => ("Apple Music Playlist", Playlist, "playlist"),
        _ => ("Apple Music Artist", Artist, "artist"),
    };
    let embed = format!(
        "https://embed.music.apple.com/us/{embed_type}/{}",
        &captures[3]
    );
    Some(build(
        ProfileLinkKind::Apple,
        resource_type,
        label,
        host,
        Some(slug_to_title(&captures[2])),
        Some((ProfileEmbedProvider::Apple, embed)),
    ))
}

fn parse_deezer(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileUrlResourceType::{Album, Artist, Page, Playlist, Track};
    if !host.contains("deezer.com") {
        return None;
    }
    let Some(captures) = DEEZER_RESOURCE.captures(path) else {
        return Some(build(
            ProfileLinkKind::Deezer,
            Page,
            "Deezer",
            host,
            None,
            None,
        ));
    };
    let resource = &captures[1];
    let id = captures[2].to_owned();
    let (label, resource_type) = match resource {
        "track" => ("Deezer Track", Track),
        "album" => ("Deezer Album", Album),
        "playlist" => ("Deezer Playlist", Playlist),
        _ => ("Deezer Artist", Artist),
    };
    let embed = format!("https://widget.deezer.com/widget/dark/{resource}/{id}");
    Some(build(
        ProfileLinkKind::Deezer,
        resource_type,
        label,
        host,
        Some(id),
        Some((ProfileEmbedProvider::Deezer, embed)),
    ))
}

fn segment_after<'a>(path: &'a str, marker: &str) -> Option<&'a str> {
    path.split_once(marker)
        .and_then(|(_before, after)| after.split(['/', '?', '#']).next())
        .filter(|segment| !segment.is_empty())
}

fn parse_bandcamp(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Bandcamp;
    use ProfileUrlResourceType::{Album, Artist, Page, Track};
    if !host.contains("bandcamp.com") {
        return None;
    }
    if path.contains("/album/") {
        return Some(build(
            Bandcamp,
            Album,
            "Bandcamp Album",
            host,
            segment_after(path, "/album/").map(slug_to_title),
            None,
        ));
    }
    if path.contains("/track/") {
        return Some(build(
            Bandcamp,
            Track,
            "Bandcamp Track",
            host,
            segment_after(path, "/track/").map(slug_to_title),
            None,
        ));
    }
    if host.ends_with(".bandcamp.com") && host != "bandcamp.com" {
        let artist = host.replace(".bandcamp.com", "");
        return Some(build(
            Bandcamp,
            Artist,
            "Bandcamp Artist",
            host,
            Some(slug_to_title(&artist)),
            None,
        ));
    }
    Some(build(Bandcamp, Page, "Bandcamp", host, None, None))
}

fn parse_github(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Github;
    use ProfileUrlResourceType::{Page, Profile, Repository};
    if host != "github.com" {
        return None;
    }
    let segments = parts(path);
    Some(match segments.as_slice() {
        [owner, repository, ..] => build(
            Github,
            Repository,
            "GitHub Repository",
            host,
            Some(format!("{owner}/{repository}")),
            None,
        ),
        [owner] => build(
            Github,
            Profile,
            "GitHub Profile",
            host,
            Some((*owner).to_owned()),
            None,
        ),
        [] => build(Github, Page, "GitHub", host, None, None),
    })
}

fn parse_discord(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Discord;
    use ProfileUrlResourceType::{Invite, Page};
    if host != "discord.gg" && !host.contains("discord.com") {
        return None;
    }
    let invite = if host == "discord.gg" {
        Some(path.get(1..).unwrap_or_default().to_owned()).filter(|invite| !invite.is_empty())
    } else {
        capture(&DISCORD_INVITE, path, 1)
    };
    Some(match invite {
        Some(invite) => build(Discord, Invite, "Discord Invite", host, Some(invite), None),
        None => build(Discord, Page, "Discord", host, None, None),
    })
}

fn parse_twitter(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Twitter;
    use ProfileUrlResourceType::{Page, Post, Profile};
    if !["twitter.com", "x.com", "mobile.twitter.com"].contains(&host) {
        return None;
    }
    let segments = parts(path);
    Some(match segments.as_slice() {
        [handle, kind, _, ..] if *kind == "status" || *kind == "post" => build(
            Twitter,
            Post,
            "X Post",
            host,
            Some(format!("@{handle}")),
            None,
        ),
        [handle, ..] => build(
            Twitter,
            Profile,
            "X Profile",
            host,
            Some(format!("@{handle}")),
            None,
        ),
        [] => build(Twitter, Page, "X", host, None, None),
    })
}

fn parse_instagram(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Instagram;
    use ProfileUrlResourceType::{Page, Post, Profile};
    if !host.contains("instagram.com") {
        return None;
    }
    let segments = parts(path);
    Some(match segments.first() {
        Some(&"p") | Some(&"reel") => build(Instagram, Post, "Instagram Post", host, None, None),
        Some(handle) => build(
            Instagram,
            Profile,
            "Instagram Profile",
            host,
            Some(format!("@{handle}")),
            None,
        ),
        None => build(Instagram, Page, "Instagram", host, None, None),
    })
}

fn parse_tiktok(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Tiktok;
    use ProfileUrlResourceType::{Page, Profile, Video};
    if !host.contains("tiktok.com") {
        return None;
    }
    if path.contains("/video/") {
        return Some(build(Tiktok, Video, "TikTok Video", host, None, None));
    }
    Some(match capture(&TIKTOK_HANDLE, path, 1) {
        Some(handle) => build(
            Tiktok,
            Profile,
            "TikTok Profile",
            host,
            Some(format!("@{handle}")),
            None,
        ),
        None => build(Tiktok, Page, "TikTok", host, None, None),
    })
}

fn third_segment(path: &str) -> Option<String> {
    path.split('/').nth(2).map(str::to_owned)
}

fn parse_linkedin(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Linkedin;
    use ProfileUrlResourceType::{Page, Profile};
    if !host.contains("linkedin.com") {
        return None;
    }
    Some(if path.starts_with("/in/") {
        build(
            Linkedin,
            Profile,
            "LinkedIn Profile",
            host,
            third_segment(path),
            None,
        )
    } else if path.starts_with("/company/") {
        build(
            Linkedin,
            Page,
            "LinkedIn Company",
            host,
            third_segment(path),
            None,
        )
    } else {
        build(Linkedin, Page, "LinkedIn", host, None, None)
    })
}

fn parse_reddit(host: &str, path: &str) -> Option<ResolvedProfileUrl> {
    use ProfileLinkKind::Reddit;
    use ProfileUrlResourceType::{Page, Profile};
    if !host.contains("reddit.com") {
        return None;
    }
    let third = third_segment(path).unwrap_or_else(|| "undefined".to_owned());
    Some(if path.starts_with("/r/") {
        build(
            Reddit,
            Page,
            "Subreddit",
            host,
            Some(format!("r/{third}")),
            None,
        )
    } else if path.starts_with("/u/") || path.starts_with("/user/") {
        build(
            Reddit,
            Profile,
            "Reddit Profile",
            host,
            Some(format!("u/{third}")),
            None,
        )
    } else {
        build(Reddit, Page, "Reddit", host, None, None)
    })
}

pub fn resolve_profile_url(url: &str) -> Option<ResolvedProfileUrl> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.starts_with("http") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = Url::parse(&candidate).ok()?;
    let raw_host = parsed.host_str()?.to_lowercase();
    let host = raw_host
        .strip_prefix("www.")
        .unwrap_or(&raw_host)
        .to_owned();
    let path = parsed.path().to_owned();
    let href = parsed.as_str().to_owned();
    parse_youtube(&parsed, &host, &path)
        .or_else(|| parse_twitch(&host, &path))
        .or_else(|| parse_spotify(&host, &path))
        .or_else(|| parse_soundcloud(&host, &path, &href))
        .or_else(|| parse_apple(&host, &path))
        .or_else(|| parse_deezer(&host, &path))
        .or_else(|| parse_bandcamp(&host, &path))
        .or_else(|| parse_github(&host, &path))
        .or_else(|| parse_discord(&host, &path))
        .or_else(|| parse_twitter(&host, &path))
        .or_else(|| parse_instagram(&host, &path))
        .or_else(|| parse_tiktok(&host, &path))
        .or_else(|| parse_linkedin(&host, &path))
        .or_else(|| parse_reddit(&host, &path))
        .or_else(|| parse_linktree(&host, &path))
        .or_else(|| {
            let first = host
                .split('.')
                .next()
                .filter(|first| !first.is_empty())
                .unwrap_or("Website");
            Some(build(
                ProfileLinkKind::Website,
                ProfileUrlResourceType::Page,
                &slug_to_title(first),
                &host,
                (path != "/").then(|| path.clone()),
                None,
            ))
        })
}

pub fn format_profile_url_label(resolved: &ResolvedProfileUrl) -> String {
    match &resolved.detail {
        Some(detail) => format!("{} \u{b7} {detail}", resolved.label),
        None => resolved.label.clone(),
    }
}

pub fn is_generic_link_label(label: &str) -> bool {
    GENERIC_LABELS.contains(&label.trim().to_lowercase().as_str())
}

pub fn is_auto_profile_link_label(label: &str, resolved: &ResolvedProfileUrl) -> bool {
    if is_generic_link_label(label) {
        return true;
    }
    let normalized = label.trim().to_lowercase();
    if normalized == resolved.label.to_lowercase()
        || normalized == format_profile_url_label(resolved).to_lowercase()
    {
        return true;
    }
    resolved
        .resource_id
        .as_ref()
        .is_some_and(|id| normalized == format!("{} \u{b7} {id}", resolved.label).to_lowercase())
}

pub fn needs_profile_link_title(label: &str, resolved: &ResolvedProfileUrl) -> bool {
    resolved.kind == ProfileLinkKind::Spotify
        && resolved.resource_id.is_some()
        && is_auto_profile_link_label(label, resolved)
}

pub fn should_auto_update_link_label(current_label: &str, previous_url: Option<&str>) -> bool {
    if is_generic_link_label(current_label) {
        return true;
    }
    let Some(previous) = previous_url.and_then(resolve_profile_url) else {
        return false;
    };
    let current = current_label.trim().to_lowercase();
    current == format_profile_url_label(&previous).trim().to_lowercase()
        || current == previous.label.trim().to_lowercase()
}

pub fn profile_link_kind_label(kind: ProfileLinkKind) -> &'static str {
    match kind {
        ProfileLinkKind::Youtube => "YouTube",
        ProfileLinkKind::Twitch => "Twitch",
        ProfileLinkKind::Spotify => "Spotify",
        ProfileLinkKind::Soundcloud => "SoundCloud",
        ProfileLinkKind::Apple => "Apple Music",
        ProfileLinkKind::Deezer => "Deezer",
        ProfileLinkKind::Bandcamp => "Bandcamp",
        ProfileLinkKind::Github => "GitHub",
        ProfileLinkKind::Discord => "Discord",
        ProfileLinkKind::Twitter => "X / Twitter",
        ProfileLinkKind::Instagram => "Instagram",
        ProfileLinkKind::Tiktok => "TikTok",
        ProfileLinkKind::Linkedin => "LinkedIn",
        ProfileLinkKind::Reddit => "Reddit",
        ProfileLinkKind::Linktree => "Linktree",
        ProfileLinkKind::Website => "Website",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(url: &str) -> String {
        format_profile_url_label(&resolve_profile_url(url).unwrap())
    }

    #[test]
    fn platforms_resolve_to_their_labels() {
        assert_eq!(
            label("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            "YouTube Video \u{b7} dQw4w9WgXcQ"
        );
        assert_eq!(
            label("youtu.be/dQw4w9WgXcQ"),
            "YouTube Video \u{b7} dQw4w9WgXcQ"
        );
        assert_eq!(
            label("https://youtube.com/@creator"),
            "YouTube Channel \u{b7} @creator"
        );
        assert_eq!(
            label("https://twitch.tv/streamer"),
            "Twitch Channel \u{b7} streamer"
        );
        assert_eq!(
            label("https://open.spotify.com/track/abc123"),
            "Spotify Track"
        );
        assert_eq!(
            label("https://open.spotify.com/intl-de/artist/abc123"),
            "Spotify Artist"
        );
        assert_eq!(
            label("https://linktr.ee/someone"),
            "Linktree \u{b7} @someone"
        );
        assert_eq!(
            label("https://soundcloud.com/some-artist/cool-track"),
            "SoundCloud Track \u{b7} Cool Track"
        );
        assert_eq!(
            label("https://music.apple.com/us/album/great-album/12345"),
            "Apple Music Album \u{b7} Great Album"
        );
        assert_eq!(
            label("https://github.com/owner/repo"),
            "GitHub Repository \u{b7} owner/repo"
        );
        assert_eq!(label("https://discord.gg/abc"), "Discord Invite \u{b7} abc");
        assert_eq!(
            label("https://x.com/someone/status/1"),
            "X Post \u{b7} @someone"
        );
        assert_eq!(
            label("https://www.reddit.com/r/rust"),
            "Subreddit \u{b7} r/rust"
        );
        assert_eq!(
            label("https://my-site.example.com/about"),
            "My Site \u{b7} /about"
        );
        assert_eq!(resolve_profile_url("   "), None);
    }

    #[test]
    fn embeds_are_built_for_supported_providers() {
        let video = resolve_profile_url("https://youtube.com/shorts/dQw4w9WgXcQ").unwrap();
        assert_eq!(
            video.embed_url.as_deref(),
            Some("https://www.youtube.com/embed/dQw4w9WgXcQ")
        );
        assert_eq!(video.color, "#FF0000");
        let github = resolve_profile_url("github.com/me").unwrap();
        assert_eq!(github.embed_url, None);
    }

    #[test]
    fn generic_labels_get_replaced() {
        assert!(is_generic_link_label(" My Link "));
        assert!(!is_generic_link_label("Portfolio"));
        assert!(should_auto_update_link_label(
            "GitHub Profile",
            Some("https://github.com/me")
        ));
        assert_eq!(slug_to_title("hello-world_again"), "Hello World Again");
    }
}
