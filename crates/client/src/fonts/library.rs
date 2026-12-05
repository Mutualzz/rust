use serde::Deserialize;

pub const FONT_LIBRARY_PAGE_SIZE: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    #[default]
    Popular,
    New,
}

impl LibrarySort {
    pub const ALL: [Self; 2] = [Self::Popular, Self::New];

    pub fn value(self) -> &'static str {
        match self {
            Self::Popular => "popular",
            Self::New => "new",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Popular => "settings:themeCreator.library.popular",
            Self::New => "settings:themeCreator.library.new",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontLicenseKind {
    Unknown,
    Ofl,
    Apache,
    Ufl,
    Cc0,
    Owned,
    #[serde(other)]
    Other,
}

impl FontLicenseKind {
    pub const DECLARABLE: [Self; 5] = [Self::Ofl, Self::Apache, Self::Ufl, Self::Cc0, Self::Owned];

    pub fn value(self) -> &'static str {
        match self {
            Self::Unknown | Self::Other => "unknown",
            Self::Ofl => "ofl",
            Self::Apache => "apache",
            Self::Ufl => "ufl",
            Self::Cc0 => "cc0",
            Self::Owned => "owned",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Unknown | Self::Other => "settings:fonts.licenses.unknown",
            Self::Ofl => "settings:fonts.licenses.ofl",
            Self::Apache => "settings:fonts.licenses.apache",
            Self::Ufl => "settings:fonts.licenses.ufl",
            Self::Cc0 => "settings:fonts.licenses.cc0",
            Self::Owned => "settings:fonts.licenses.owned",
        }
    }

    pub fn is_known(self) -> bool {
        !matches!(self, Self::Unknown | Self::Other)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFontOwner {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
}

impl LibraryFontOwner {
    pub fn display_name(&self) -> &str {
        self.global_name.as_deref().unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiFont {
    pub id: String,
    pub owner_id: String,
    pub display_name: String,
    #[serde(default)]
    pub family_name: Option<String>,
    #[serde(default)]
    pub restricted: bool,
    pub license_kind: FontLicenseKind,
    #[serde(default)]
    pub license_declared: bool,
    pub visibility: String,
    pub status: String,
    #[serde(default)]
    pub use_count: u64,
    #[serde(default)]
    pub owner: Option<LibraryFontOwner>,
}

impl ApiFont {
    pub fn is_public(&self) -> bool {
        self.visibility == "public"
    }

    pub fn is_active(&self) -> bool {
        self.status == "active"
    }

    pub fn can_publish(&self) -> bool {
        !self.is_public() && !self.restricted
    }

    pub fn matches(&self, lower_query: &str) -> bool {
        lower_query.is_empty()
            || self.display_name.to_lowercase().contains(lower_query)
            || self
                .family_name
                .as_deref()
                .is_some_and(|family| family.to_lowercase().contains(lower_query))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct MyFonts {
    #[serde(default)]
    pub fonts: Vec<ApiFont>,
    #[serde(default)]
    pub saved: Vec<ApiFont>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontLibraryPage {
    #[serde(default)]
    pub fonts: Vec<ApiFont>,
    #[serde(default)]
    pub has_more: bool,
}

pub fn font_mime_type(filename: &str) -> Option<&'static str> {
    let extension = filename.rsplit('.').next()?.to_lowercase();
    match extension.as_str() {
        "ttf" => Some("font/ttf"),
        "otf" => Some("font/otf"),
        "woff" => Some("font/woff"),
        "woff2" => Some("font/woff2"),
        _ => None,
    }
}

pub fn format_custom_font_id_ref(font_id: &str) -> String {
    format!("{}{font_id}", super::CUSTOM_FONT_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_mime_types_follow_the_extension() {
        assert_eq!(font_mime_type("Inter.OTF"), Some("font/otf"));
        assert_eq!(font_mime_type("font.woff2"), Some("font/woff2"));
        assert_eq!(font_mime_type("notes.txt"), None);
    }

    #[test]
    fn library_fonts_decode_with_owner_and_unknown_license() {
        let font: ApiFont = serde_json::from_value(serde_json::json!({
            "id": "42",
            "ownerId": "7",
            "hash": "abc",
            "ext": "ttf",
            "displayName": "Nice Sans",
            "familyName": null,
            "restricted": false,
            "licenseKind": "something-new",
            "visibility": "public",
            "status": "active",
            "useCount": 3,
            "owner": { "id": "7", "username": "maker", "globalName": null }
        }))
        .unwrap();
        assert_eq!(font.license_kind, FontLicenseKind::Other);
        assert_eq!(font.owner.unwrap().display_name(), "maker");
        assert_eq!(format_custom_font_id_ref("42"), "font:42");
    }
}
