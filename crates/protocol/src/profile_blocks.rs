use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileBlockAppearance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_outline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_align: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entrance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_effect: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_effect_color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ProfileLinkItem {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ProfileGalleryImage {
    pub src: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProfileBlockContent {
    Header {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        banner_height: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        banner_focus_y: Option<f64>,
    },
    Text {
        #[serde(default)]
        content: String,
    },
    Image {
        #[serde(default)]
        src: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        object_fit: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        focus_x: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        focus_y: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zoom: Option<f64>,
    },
    Music {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        artists: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preview_url: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track_url: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<serde_json::Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        youtube_url: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spotify_url: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        audio_hash: Option<String>,
    },
    Links {
        #[serde(default)]
        links: Vec<ProfileLinkItem>,
    },
    Activity {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        show_custom_status: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        show_playing: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        show_listening: Option<bool>,
    },
    Roles {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_roles: Option<u32>,
    },
    Connections {},
    Mutual {
        #[serde(default = "default_mutual_mode")]
        mode: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_items: Option<u32>,
    },
    Divider {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style: Option<String>,
    },
    Quote {
        #[serde(default)]
        content: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attribution: Option<String>,
    },
    Draw {
        #[serde(default)]
        svg_data: Option<String>,
        #[serde(default)]
        paths: Option<String>,
        #[serde(default)]
        background_color: Option<String>,
    },
    Sticker {
        #[serde(default)]
        expression_id: String,
    },
    Countdown {
        #[serde(default)]
        target_at: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    Gallery {
        #[serde(default)]
        images: Vec<ProfileGalleryImage>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layout: Option<String>,
    },
    NowPlaying {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hide_when_idle: Option<bool>,
    },
    Embed {
        #[serde(default)]
        kind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
}

fn default_mutual_mode() -> String {
    "spaces".to_owned()
}

impl ProfileBlockContent {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Header { .. } => "header",
            Self::Text { .. } => "text",
            Self::Image { .. } => "image",
            Self::Music { .. } => "music",
            Self::Links { .. } => "links",
            Self::Activity { .. } => "activity",
            Self::Roles { .. } => "roles",
            Self::Connections {} => "connections",
            Self::Mutual { .. } => "mutual",
            Self::Divider { .. } => "divider",
            Self::Quote { .. } => "quote",
            Self::Draw { .. } => "draw",
            Self::Sticker { .. } => "sticker",
            Self::Countdown { .. } => "countdown",
            Self::Gallery { .. } => "gallery",
            Self::NowPlaying { .. } => "nowPlaying",
            Self::Embed { .. } => "embed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileBlock {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub z_index: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_on_desktop: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<ProfileBlockAppearance>,
    #[serde(flatten)]
    pub content: ProfileBlockContent,
}

pub fn parse_profile_blocks(value: &serde_json::Value) -> Vec<ProfileBlock> {
    value
        .as_array()
        .map(|blocks| {
            blocks
                .iter()
                .filter_map(|block| serde_json::from_value(block.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_round_trip_with_their_type_tag() {
        let source = serde_json::json!({
            "id": "a",
            "type": "nowPlaying",
            "x": 1.5,
            "y": 2,
            "width": 30,
            "height": 12,
            "zIndex": 3,
            "hideWhenIdle": true,
            "appearance": { "shadow": "soft", "borderWidth": 2 }
        });
        let block: ProfileBlock = serde_json::from_value(source).unwrap();
        assert_eq!(block.content.type_name(), "nowPlaying");
        assert_eq!(block.z_index, 3.0);
        let encoded = serde_json::to_value(&block).unwrap();
        assert_eq!(encoded["type"], "nowPlaying");
        assert_eq!(encoded["hideWhenIdle"], true);
        assert_eq!(encoded["appearance"]["borderWidth"], 2.0);
        assert!(encoded.get("rotation").is_none());
    }

    #[test]
    fn unknown_block_types_are_skipped_not_fatal() {
        let blocks = parse_profile_blocks(&serde_json::json!([
            { "id": "a", "type": "text", "x": 0, "y": 0, "width": 10, "height": 4, "zIndex": 0, "content": "hi" },
            { "id": "b", "type": "hologram", "x": 0, "y": 0, "width": 10, "height": 4, "zIndex": 1 }
        ]));
        assert_eq!(blocks.len(), 1);
        assert_eq!(
            blocks[0].content,
            ProfileBlockContent::Text {
                content: "hi".to_owned()
            }
        );
    }
}
