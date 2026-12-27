use super::link::{ProfileEmbedProvider, resolve_profile_url};

fn kind_provider(kind: &str) -> Option<ProfileEmbedProvider> {
    match kind {
        "youtube" => Some(ProfileEmbedProvider::Youtube),
        "spotify" => Some(ProfileEmbedProvider::Spotify),
        "appleMusic" => Some(ProfileEmbedProvider::Apple),
        "soundcloud" => Some(ProfileEmbedProvider::Soundcloud),
        _ => None,
    }
}

const EMBED_KINDS: [&str; 4] = ["youtube", "spotify", "appleMusic", "soundcloud"];

pub fn embed_kind_for_url(url: &str) -> Option<&'static str> {
    let provider = resolve_profile_url(url)?.embed_provider?;
    EMBED_KINDS
        .into_iter()
        .find(|kind| kind_provider(kind) == Some(provider))
}

pub fn iframe_embed_url(kind: &str, url: Option<&str>) -> Option<String> {
    let url = url.filter(|url| !url.is_empty())?;
    let expected = kind_provider(kind)?;
    let resolved = resolve_profile_url(url)?;
    if resolved.embed_provider != Some(expected) {
        return None;
    }
    resolved.embed_url
}

pub fn embed_kind_label_key(kind: &str) -> &'static str {
    match kind {
        "appleMusic" => "settings:profile.embed.kinds.appleMusic",
        "github" => "settings:profile.embed.kinds.github",
        "minecraft" => "settings:profile.embed.kinds.minecraft",
        "soundcloud" => "settings:profile.embed.kinds.soundcloud",
        "spotify" => "settings:profile.embed.kinds.spotify",
        "steam" => "settings:profile.embed.kinds.steam",
        "twitch" => "settings:profile.embed.kinds.twitch",
        _ => "settings:profile.embed.kinds.youtube",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embed_kinds_are_detected_from_links() {
        assert_eq!(
            embed_kind_for_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some("youtube")
        );
        assert_eq!(embed_kind_for_url("https://example.com"), None);
    }

    #[test]
    fn embed_urls_need_the_matching_kind() {
        let youtube = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
        assert!(iframe_embed_url("youtube", Some(youtube)).is_some());
        assert_eq!(iframe_embed_url("spotify", Some(youtube)), None);
        assert_eq!(iframe_embed_url("github", Some(youtube)), None);
        assert_eq!(iframe_embed_url("youtube", None), None);
    }
}
