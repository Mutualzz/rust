pub const PROFILE_BLOCK_BORDER_WIDTH_MAX: f64 = 8.0;
pub const PROFILE_BLOCK_OPACITY_MIN: f64 = 20.0;
pub const PROFILE_BLOCK_OPACITY_MAX: f64 = 100.0;
pub const PROFILE_BLOCK_BLUR_MAX: f64 = 20.0;
pub const PROFILE_BLOCK_PADDING_MAX: f64 = 32.0;
pub const PROFILE_BLOCK_CORNER_RADIUS_MIN: f64 = 0.0;
pub const PROFILE_BLOCK_CORNER_RADIUS_MAX: f64 = 48.0;
pub const PROFILE_BLOCK_CORNER_RADIUS_DEFAULT: f64 = 8.0;
pub const PROFILE_DIVIDER_CORNER_RADIUS_DEFAULT: f64 = 0.0;
pub const PROFILE_BACKGROUND_GRADIENT_ANGLE: f64 = 160.0;
pub const PROFILE_BACKGROUND_FADE_START: f64 = 80.0;

fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn supports_profile_block_padding(type_name: &str) -> bool {
    matches!(
        type_name,
        "text" | "quote" | "links" | "activity" | "roles" | "connections" | "mutual"
    )
}

pub fn supports_profile_block_text_align(type_name: &str) -> bool {
    matches!(type_name, "text" | "quote")
}

pub fn supports_profile_block_font(type_name: &str) -> bool {
    !matches!(
        type_name,
        "image" | "sticker" | "draw" | "divider" | "gallery" | "embed"
    )
}

pub fn supports_profile_block_background_color(type_name: &str) -> bool {
    type_name != "divider" && type_name != "draw"
}

pub fn clamp_profile_block_corner_radius(value: f64) -> f64 {
    js_round(value.clamp(
        PROFILE_BLOCK_CORNER_RADIUS_MIN,
        PROFILE_BLOCK_CORNER_RADIUS_MAX,
    ))
}

pub fn resolve_profile_block_corner_radius(type_name: &str, corner_radius: Option<f64>) -> f64 {
    match corner_radius {
        Some(radius) => clamp_profile_block_corner_radius(radius),
        None if type_name == "divider" => PROFILE_DIVIDER_CORNER_RADIUS_DEFAULT,
        None => PROFILE_BLOCK_CORNER_RADIUS_DEFAULT,
    }
}

pub fn resolve_profile_block_background_color(background_color: Option<&str>) -> Option<&str> {
    background_color
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileBlockAppearanceInput<'a> {
    pub border_width: Option<f64>,
    pub border_style: Option<&'a str>,
    pub border_color: Option<&'a str>,
    pub shadow: Option<&'a str>,
    pub shadow_color: Option<&'a str>,
    pub opacity: Option<f64>,
    pub blur: Option<f64>,
    pub padding: Option<f64>,
    pub text_align: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileBlockBorder {
    pub width: f64,
    pub style: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileBlockShadow {
    pub offset_y: f64,
    pub blur: f64,
    pub spread: f64,
    pub color: String,
    pub alpha_percent: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileBlockAppearanceStyle {
    pub border: Option<ProfileBlockBorder>,
    pub shadow: Option<ProfileBlockShadow>,
    pub opacity: Option<f64>,
    pub backdrop_blur: Option<f64>,
    pub glass: bool,
    pub padding: Option<f64>,
    pub text_align: Option<String>,
}

fn shadow_preset(name: &str) -> Option<(f64, f64, f64, u8)> {
    match name {
        "soft" => Some((4.0, 16.0, 0.0, 35)),
        "strong" => Some((10.0, 32.0, 0.0, 55)),
        "glow" => Some((0.0, 18.0, 2.0, 80)),
        _ => None,
    }
}

pub fn profile_block_appearance_style(
    appearance: Option<&ProfileBlockAppearanceInput>,
    fallback_color: &str,
) -> ProfileBlockAppearanceStyle {
    let Some(appearance) = appearance else {
        return ProfileBlockAppearanceStyle::default();
    };
    let mut style = ProfileBlockAppearanceStyle::default();
    let border_width =
        js_round(appearance.border_width.unwrap_or(0.0)).clamp(0.0, PROFILE_BLOCK_BORDER_WIDTH_MAX);
    if border_width > 0.0 {
        style.border = Some(ProfileBlockBorder {
            width: border_width,
            style: appearance.border_style.unwrap_or("solid").to_owned(),
            color: appearance
                .border_color
                .filter(|color| !color.is_empty())
                .unwrap_or(fallback_color)
                .to_owned(),
        });
    }
    if let Some((offset_y, blur, spread, alpha_percent)) = appearance.shadow.and_then(shadow_preset)
    {
        style.shadow = Some(ProfileBlockShadow {
            offset_y,
            blur,
            spread,
            color: appearance
                .shadow_color
                .filter(|color| !color.is_empty())
                .unwrap_or("#000000")
                .to_owned(),
            alpha_percent,
        });
    }
    if let Some(opacity) = appearance.opacity.filter(|opacity| *opacity < 100.0) {
        style.opacity =
            Some(opacity.clamp(PROFILE_BLOCK_OPACITY_MIN, PROFILE_BLOCK_OPACITY_MAX) / 100.0);
    }
    let blur = js_round(appearance.blur.unwrap_or(0.0)).clamp(0.0, PROFILE_BLOCK_BLUR_MAX);
    if blur > 0.0 {
        style.backdrop_blur = Some(blur);
        style.glass = true;
    }
    if let Some(padding) = appearance.padding {
        style.padding = Some(js_round(padding).clamp(0.0, PROFILE_BLOCK_PADDING_MAX));
    }
    style.text_align = appearance.text_align.map(str::to_owned);
    style
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileBackgroundImageLayer {
    FadedImage,
    RepeatDown,
    Tile,
    CoverSquare,
}

pub fn profile_background_image_layer(fit: Option<&str>) -> ProfileBackgroundImageLayer {
    match fit {
        Some("fitWidth") => ProfileBackgroundImageLayer::FadedImage,
        Some("repeatDown") => ProfileBackgroundImageLayer::RepeatDown,
        Some("tile") => ProfileBackgroundImageLayer::Tile,
        _ => ProfileBackgroundImageLayer::CoverSquare,
    }
}

pub fn resolve_profile_background_fill<'a>(
    background_color: Option<&'a str>,
    fallback: &'a str,
) -> &'a str {
    background_color
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_clamps_and_builds_presets() {
        let style = profile_block_appearance_style(
            Some(&ProfileBlockAppearanceInput {
                border_width: Some(12.4),
                border_color: Some(""),
                shadow: Some("glow"),
                opacity: Some(5.0),
                blur: Some(3.5),
                padding: Some(40.0),
                ..ProfileBlockAppearanceInput::default()
            }),
            "#123456",
        );
        let border = style.border.unwrap();
        assert_eq!(
            (border.width, border.style.as_str(), border.color.as_str()),
            (8.0, "solid", "#123456")
        );
        let shadow = style.shadow.unwrap();
        assert_eq!(
            (shadow.blur, shadow.spread, shadow.alpha_percent),
            (18.0, 2.0, 80)
        );
        assert_eq!(style.opacity, Some(0.2));
        assert_eq!(style.backdrop_blur, Some(4.0));
        assert!(style.glass);
        assert_eq!(style.padding, Some(32.0));
        assert_eq!(
            profile_block_appearance_style(None, "#000"),
            ProfileBlockAppearanceStyle::default()
        );
    }

    #[test]
    fn corner_radius_defaults_by_type() {
        assert_eq!(resolve_profile_block_corner_radius("divider", None), 0.0);
        assert_eq!(resolve_profile_block_corner_radius("text", None), 8.0);
        assert_eq!(
            resolve_profile_block_corner_radius("text", Some(60.0)),
            48.0
        );
    }

    #[test]
    fn background_layer_follows_the_fit() {
        assert_eq!(
            profile_background_image_layer(Some("fitWidth")),
            ProfileBackgroundImageLayer::FadedImage
        );
        assert_eq!(
            profile_background_image_layer(None),
            ProfileBackgroundImageLayer::CoverSquare
        );
        assert_eq!(resolve_profile_background_fill(Some("  "), "#fff"), "#fff");
    }
}
