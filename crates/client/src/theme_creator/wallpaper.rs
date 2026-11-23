#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperUnit {
    Percent,
    Pixels,
}

impl WallpaperUnit {
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Percent => "%",
            Self::Pixels => "px",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperKey {
    Brightness,
    Saturation,
    Overlay,
    Blur,
    Chrome,
    Content,
    Card,
    Popout,
    Composer,
}

impl WallpaperKey {
    pub const IMAGE: [Self; 4] = [
        Self::Brightness,
        Self::Saturation,
        Self::Overlay,
        Self::Blur,
    ];
    pub const SURFACES: [Self; 5] = [
        Self::Chrome,
        Self::Content,
        Self::Card,
        Self::Popout,
        Self::Composer,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Brightness => "brightness",
            Self::Saturation => "saturation",
            Self::Overlay => "overlay",
            Self::Blur => "blur",
            Self::Chrome => "chrome",
            Self::Content => "content",
            Self::Card => "card",
            Self::Popout => "popout",
            Self::Composer => "composer",
        }
    }

    pub fn max(self) -> u8 {
        match self {
            Self::Brightness | Self::Saturation => 200,
            Self::Blur => 40,
            Self::Overlay
            | Self::Chrome
            | Self::Content
            | Self::Card
            | Self::Popout
            | Self::Composer => 100,
        }
    }

    pub fn unit(self) -> WallpaperUnit {
        match self {
            Self::Blur => WallpaperUnit::Pixels,
            _ => WallpaperUnit::Percent,
        }
    }

    pub fn label_key(self) -> String {
        format!("settings:themeCreator.wallpaper.{}", self.key())
    }

    pub fn description_key(self) -> String {
        format!("settings:themeCreator.wallpaper.{}Description", self.key())
    }
}

pub fn wallpaper_value(wallpaper: Option<&serde_json::Value>, key: WallpaperKey) -> Option<u8> {
    wallpaper?
        .get(key.key())?
        .as_f64()
        .map(|number| number.round().clamp(0.0, f64::from(key.max())) as u8)
}

pub fn with_wallpaper_value(
    wallpaper: Option<&serde_json::Value>,
    key: WallpaperKey,
    value: u8,
) -> serde_json::Value {
    let mut settings = wallpaper
        .and_then(serde_json::Value::as_object)
        .cloned()
        .unwrap_or_default();
    settings.insert(
        key.key().to_owned(),
        serde_json::Value::from(value.min(key.max())),
    );
    serde_json::Value::Object(settings)
}

pub fn without_wallpaper_value(
    wallpaper: Option<&serde_json::Value>,
    key: WallpaperKey,
) -> Option<serde_json::Value> {
    let mut settings = wallpaper
        .and_then(serde_json::Value::as_object)
        .cloned()
        .unwrap_or_default();
    settings.remove(key.key());
    (!settings.is_empty()).then_some(serde_json::Value::Object(settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_and_removing_values_keeps_the_others() {
        let first = with_wallpaper_value(None, WallpaperKey::Blur, 12);
        let both = with_wallpaper_value(Some(&first), WallpaperKey::Overlay, 40);
        assert_eq!(wallpaper_value(Some(&both), WallpaperKey::Blur), Some(12));
        assert_eq!(
            wallpaper_value(Some(&both), WallpaperKey::Overlay),
            Some(40)
        );
        let without_blur = without_wallpaper_value(Some(&both), WallpaperKey::Blur);
        assert_eq!(
            wallpaper_value(without_blur.as_ref(), WallpaperKey::Blur),
            None
        );
        assert_eq!(
            without_wallpaper_value(without_blur.as_ref(), WallpaperKey::Overlay),
            None
        );
    }

    #[test]
    fn values_are_clamped_to_the_validator_maximums() {
        let value = with_wallpaper_value(None, WallpaperKey::Blur, 90);
        assert_eq!(wallpaper_value(Some(&value), WallpaperKey::Blur), Some(40));
    }
}
