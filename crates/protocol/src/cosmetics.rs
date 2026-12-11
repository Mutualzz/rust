use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticKind {
    Decoration,
    Nameplate,
    ProfileEffect,
    ProfileFrame,
    #[serde(other)]
    Unknown,
}

pub const COSMETIC_KINDS: [CosmeticKind; 4] = [
    CosmeticKind::Decoration,
    CosmeticKind::Nameplate,
    CosmeticKind::ProfileEffect,
    CosmeticKind::ProfileFrame,
];

impl CosmeticKind {
    pub fn value(self) -> &'static str {
        match self {
            Self::Decoration => "decoration",
            Self::Nameplate => "nameplate",
            Self::ProfileEffect => "profileEffect",
            Self::ProfileFrame => "profileFrame",
            Self::Unknown => "unknown",
        }
    }

    pub fn image_size(self) -> CosmeticImageSize {
        match self {
            Self::Decoration => CosmeticImageSize {
                width: 320,
                height: 320,
                max_height: None,
            },
            Self::Nameplate => CosmeticImageSize {
                width: 640,
                height: 128,
                max_height: None,
            },
            Self::ProfileEffect => CosmeticImageSize {
                width: 720,
                height: 1440,
                max_height: Some(1440),
            },
            Self::ProfileFrame | Self::Unknown => CosmeticImageSize {
                width: 480,
                height: 480,
                max_height: None,
            },
        }
    }

    pub fn layer_types(self) -> &'static [CosmeticLayerType] {
        use CosmeticLayerType::*;
        match self {
            Self::Decoration => &[Ring, Glow, Image, Sparkles, Orbit],
            Self::Nameplate | Self::ProfileEffect => &[Fill, Image, Sparkles, Shimmer],
            Self::ProfileFrame => &[Ring, Glow, Image, Sparkles, Orbit, Shimmer],
            Self::Unknown => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CosmeticImageSize {
    pub width: u32,
    pub height: u32,
    pub max_height: Option<u32>,
}

pub const COSMETIC_DECORATION_AVATAR_AREA: f32 = 256.0;
pub const MIN_DECORATION_ART_AVATAR_SIZE: f32 = 40.0;
pub const COSMETIC_FRAME_UNIT: f32 = 120.0;
pub const COSMETIC_FRAME_IMAGE_SLICE: f32 = 120.0;
pub const COSMETIC_FRAME_IMAGE_OUTSET: f32 = 120.0;
pub const COSMETIC_FRAME_IMAGE_SCALE: f32 = 0.4;
pub const COSMETIC_FRAME_DEFAULT_CARD_RADIUS: f32 = 12.0;
pub const COSMETIC_FRAME_MAX_CARD_RADIUS: f32 = 32.0;
pub const COSMETIC_IMAGE_TYPES: [&str; 3] = ["image/png", "image/gif", "image/webp"];
pub const MAX_COSMETIC_IMAGE_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_COSMETIC_LAYERS: usize = 8;
pub const MAX_COSMETIC_RING_STOPS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticLayerType {
    Ring,
    Glow,
    Image,
    Fill,
    Sparkles,
    Orbit,
    Shimmer,
}

impl CosmeticLayerType {
    pub fn value(self) -> &'static str {
        match self {
            Self::Ring => "ring",
            Self::Glow => "glow",
            Self::Image => "image",
            Self::Fill => "fill",
            Self::Sparkles => "sparkles",
            Self::Orbit => "orbit",
            Self::Shimmer => "shimmer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticAnimationType {
    Rotate,
    Pulse,
    Shift,
    Flow,
    Twinkle,
    #[serde(other)]
    Unknown,
}

impl CosmeticAnimationType {
    pub fn value(self) -> &'static str {
        match self {
            Self::Rotate => "rotate",
            Self::Pulse => "pulse",
            Self::Shift => "shift",
            Self::Flow => "flow",
            Self::Twinkle => "twinkle",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticAnimation {
    #[serde(rename = "type")]
    pub kind: CosmeticAnimationType,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticRingStyle {
    Smooth,
    Bands,
    Dashed,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticRingLayer {
    pub stops: Vec<String>,
    pub thickness: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<CosmeticRingStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dashes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<CosmeticAnimation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticGlowLayer {
    pub color: String,
    pub blur: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<CosmeticAnimation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticImageLayer {
    pub asset_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticFillLayer {
    pub stops: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<CosmeticAnimation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticSparklesLayer {
    pub color: String,
    pub count: u32,
    pub size: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<CosmeticAnimation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticOrbitLayer {
    pub color: String,
    pub count: u32,
    pub size: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<CosmeticAnimation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticShimmerLayer {
    pub color: String,
    pub width: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CosmeticLayer {
    Ring(CosmeticRingLayer),
    Glow(CosmeticGlowLayer),
    Image(CosmeticImageLayer),
    Fill(CosmeticFillLayer),
    Sparkles(CosmeticSparklesLayer),
    Orbit(CosmeticOrbitLayer),
    Shimmer(CosmeticShimmerLayer),
    #[serde(other)]
    Unknown,
}

impl CosmeticLayer {
    pub fn layer_type(&self) -> Option<CosmeticLayerType> {
        Some(match self {
            Self::Ring(_) => CosmeticLayerType::Ring,
            Self::Glow(_) => CosmeticLayerType::Glow,
            Self::Image(_) => CosmeticLayerType::Image,
            Self::Fill(_) => CosmeticLayerType::Fill,
            Self::Sparkles(_) => CosmeticLayerType::Sparkles,
            Self::Orbit(_) => CosmeticLayerType::Orbit,
            Self::Shimmer(_) => CosmeticLayerType::Shimmer,
            Self::Unknown => return None,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticSpec {
    #[serde(default)]
    pub layers: Vec<CosmeticLayer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_radius: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_on_profile_page: Option<bool>,
}

impl CosmeticSpec {
    pub fn frame_card_radius(&self) -> f32 {
        self.card_radius
            .unwrap_or(COSMETIC_FRAME_DEFAULT_CARD_RADIUS)
    }

    pub fn shows_on_profile_page(&self) -> bool {
        self.show_on_profile_page == Some(true)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticAuthor {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticVisibility {
    Private,
    Public,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticStatus {
    Active,
    Removed,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiCosmetic {
    pub id: String,
    pub author_id: String,
    #[serde(default)]
    pub author: Option<CosmeticAuthor>,
    pub kind: CosmeticKind,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub spec: CosmeticSpec,
    pub visibility: CosmeticVisibility,
    pub status: CosmeticStatus,
    #[serde(default)]
    pub use_count: u64,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub remixed_from_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiCosmeticAsset {
    pub id: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub animated: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CosmeticDeletePayload {
    pub id: String,
}

pub type EquippedCosmetics = BTreeMap<CosmeticKind, Option<String>>;

pub fn resolve_equipped_cosmetic_id(
    kind: CosmeticKind,
    user_cosmetics: Option<&EquippedCosmetics>,
    member_cosmetics: Option<&EquippedCosmetics>,
) -> Option<String> {
    if let Some(member_value) = member_cosmetics.and_then(|cosmetics| cosmetics.get(&kind)) {
        return member_value.clone();
    }
    user_cosmetics
        .and_then(|cosmetics| cosmetics.get(&kind))
        .cloned()
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_null_means_none_here_and_missing_means_main() {
        let user: EquippedCosmetics = serde_json::from_str(r#"{"decoration":"1"}"#).unwrap();
        let none_here: EquippedCosmetics = serde_json::from_str(r#"{"decoration":null}"#).unwrap();
        let empty: EquippedCosmetics = serde_json::from_str("{}").unwrap();
        assert_eq!(
            resolve_equipped_cosmetic_id(CosmeticKind::Decoration, Some(&user), Some(&none_here)),
            None
        );
        assert_eq!(
            resolve_equipped_cosmetic_id(CosmeticKind::Decoration, Some(&user), Some(&empty)),
            Some("1".to_owned())
        );
    }

    #[test]
    fn spec_round_trips_layers_and_ignores_unknown_ones() {
        let spec: CosmeticSpec = serde_json::from_str(
            r##"{"layers":[{"type":"ring","stops":["#fff"],"thickness":0.06,"animation":{"type":"rotate","durationMs":4000}},{"type":"laser"}],"cardRadius":20}"##,
        )
        .unwrap();
        assert!(matches!(spec.layers[0], CosmeticLayer::Ring(_)));
        assert_eq!(spec.layers[1], CosmeticLayer::Unknown);
        assert_eq!(spec.frame_card_radius(), 20.0);
        let json = serde_json::to_value(&spec.layers[0]).unwrap();
        assert_eq!(json["type"], "ring");
        assert_eq!(json["animation"]["durationMs"], 4000);
    }
}
