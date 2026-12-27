use chrono::{Duration, Local, Timelike, Utc};
use mutualzz_i18n::t;
use mutualzz_protocol::{ProfileBlock, ProfileBlockContent, ProfileLinkItem};
use mutualzz_ui_core::profile_canvas::{
    CanvasRect, PROFILE_COUNTDOWN_DEFAULT_DAYS, ProfileBlockKind, default_block_rect, next_z_index,
};

const DEFAULT_LINK_URL: &str = "https://example.com";

pub const PALETTE_BLOCKS: [(ProfileBlockKind, &str); 17] = [
    (ProfileBlockKind::Header, "settings:profile.blocks.header"),
    (ProfileBlockKind::Text, "settings:profile.blocks.text"),
    (ProfileBlockKind::Quote, "settings:profile.blocks.quote"),
    (ProfileBlockKind::Image, "settings:profile.blocks.image"),
    (ProfileBlockKind::Gallery, "settings:profile.blocks.gallery"),
    (ProfileBlockKind::Sticker, "settings:profile.blocks.sticker"),
    (
        ProfileBlockKind::Countdown,
        "settings:profile.blocks.countdown",
    ),
    (ProfileBlockKind::Music, "settings:profile.blocks.music"),
    (
        ProfileBlockKind::NowPlaying,
        "settings:profile.blocks.nowPlaying",
    ),
    (ProfileBlockKind::Embed, "settings:profile.blocks.embed"),
    (ProfileBlockKind::Links, "settings:profile.blocks.links"),
    (
        ProfileBlockKind::Connections,
        "settings:profile.blocks.connections",
    ),
    (
        ProfileBlockKind::Activity,
        "settings:profile.blocks.activity",
    ),
    (ProfileBlockKind::Roles, "settings:profile.blocks.roles"),
    (ProfileBlockKind::Mutual, "settings:profile.blocks.mutual"),
    (ProfileBlockKind::Divider, "settings:profile.blocks.divider"),
    (ProfileBlockKind::Draw, "settings:profile.blocks.draw"),
];

fn countdown_target() -> String {
    let target = Local::now() + Duration::days(PROFILE_COUNTDOWN_DEFAULT_DAYS);
    let on_the_hour = target
        .with_minute(0)
        .and_then(|time| time.with_second(0))
        .and_then(|time| time.with_nanosecond(0))
        .unwrap_or(target);
    on_the_hour
        .with_timezone(&Utc)
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

fn default_content(kind: ProfileBlockKind) -> ProfileBlockContent {
    match kind {
        ProfileBlockKind::Header => ProfileBlockContent::Header {
            banner_height: Some(58.0),
            banner_focus_y: Some(50.0),
        },
        ProfileBlockKind::Text => ProfileBlockContent::Text {
            content: t("settings:profile.widgets.defaults.text"),
        },
        ProfileBlockKind::Image => ProfileBlockContent::Image {
            src: String::new(),
            object_fit: Some("cover".to_owned()),
            focus_x: None,
            focus_y: None,
            zoom: None,
        },
        ProfileBlockKind::Music => ProfileBlockContent::Music {
            title: Some(t("settings:profile.widgets.defaults.musicTitle")),
            artists: None,
            image: None,
            preview_url: None,
            track_url: None,
            track: None,
            youtube_url: None,
            spotify_url: None,
            audio_hash: None,
        },
        ProfileBlockKind::Links => ProfileBlockContent::Links {
            links: vec![ProfileLinkItem {
                label: t("settings:profile.widgets.defaults.linkLabel"),
                url: DEFAULT_LINK_URL.to_owned(),
            }],
        },
        ProfileBlockKind::Activity => ProfileBlockContent::Activity {
            show_custom_status: Some(true),
            show_playing: None,
            show_listening: None,
        },
        ProfileBlockKind::Roles => ProfileBlockContent::Roles { max_roles: Some(6) },
        ProfileBlockKind::Connections => ProfileBlockContent::Connections {},
        ProfileBlockKind::Mutual => ProfileBlockContent::Mutual {
            mode: "spaces".to_owned(),
            max_items: Some(6),
        },
        ProfileBlockKind::Divider => ProfileBlockContent::Divider {
            style: Some("line".to_owned()),
        },
        ProfileBlockKind::Quote => ProfileBlockContent::Quote {
            content: t("settings:profile.widgets.defaults.quoteContent"),
            variant: Some("default".to_owned()),
            attribution: None,
        },
        ProfileBlockKind::Draw => ProfileBlockContent::Draw {
            svg_data: None,
            paths: None,
            background_color: None,
        },
        ProfileBlockKind::Sticker => ProfileBlockContent::Sticker {
            expression_id: String::new(),
        },
        ProfileBlockKind::NowPlaying => ProfileBlockContent::NowPlaying {
            hide_when_idle: None,
        },
        ProfileBlockKind::Embed => ProfileBlockContent::Embed {
            kind: "youtube".to_owned(),
            url: None,
        },
        ProfileBlockKind::Gallery => ProfileBlockContent::Gallery {
            images: Vec::new(),
            layout: Some("grid".to_owned()),
        },
        ProfileBlockKind::Countdown => ProfileBlockContent::Countdown {
            target_at: countdown_target(),
            title: None,
        },
    }
}

pub fn create_default_block(
    kind: ProfileBlockKind,
    canvas: CanvasRect,
    point: Option<(f64, f64)>,
) -> ProfileBlock {
    let rect = default_block_rect(kind, canvas, point);
    ProfileBlock {
        id: uuid::Uuid::new_v4().to_string(),
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        z_index: 1.0,
        corner_radius: None,
        background_color: None,
        locked: None,
        hidden: None,
        visibility: None,
        group_id: None,
        rotation: None,
        hidden_on_desktop: None,
        appearance: None,
        content: default_content(kind),
    }
}

pub fn add_block_at_point(
    blocks: &[ProfileBlock],
    kind: ProfileBlockKind,
    canvas: CanvasRect,
    point: Option<(f64, f64)>,
) -> Vec<ProfileBlock> {
    let mut block = create_default_block(kind, canvas, point);
    block.z_index = next_z_index(blocks.iter().map(|existing| existing.z_index));
    let mut next = blocks.to_vec();
    next.push(block);
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn added_blocks_go_on_top_with_a_fresh_id() {
        let canvas = CanvasRect {
            width: 1600.0,
            height: 900.0,
        };
        let first = add_block_at_point(&[], ProfileBlockKind::Text, canvas, None);
        let second = add_block_at_point(&first, ProfileBlockKind::Header, canvas, None);
        assert_eq!(second.len(), 2);
        assert_eq!(second[1].z_index, 2.0);
        assert_ne!(second[0].id, second[1].id);
        assert_eq!(second[1].y, 2.0);
        assert_eq!(second[1].content.type_name(), "header");
    }

    #[test]
    fn every_palette_block_serializes_with_its_type() {
        let canvas = CanvasRect {
            width: 1600.0,
            height: 900.0,
        };
        for (kind, _label) in PALETTE_BLOCKS {
            let block = create_default_block(kind, canvas, None);
            let value = serde_json::to_value(&block).unwrap();
            assert_eq!(value["type"], block.content.type_name());
        }
    }
}
