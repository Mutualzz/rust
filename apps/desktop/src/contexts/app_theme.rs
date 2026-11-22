use gpui::{App, Global, SharedString};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::{DEFAULT_FONT_FAMILY, extract_primary_font_family};
use mutualzz_protocol::ApiTheme;

use crate::stores::{font_store, theme_store};

#[derive(Default)]
struct AppFont {
    value: Option<String>,
    owner_id: Option<String>,
}

impl Global for AppFont {}

#[derive(Default)]
struct AppWallpaper {
    url: Option<SharedString>,
}

impl Global for AppWallpaper {}

pub fn wallpaper_url(cx: &App) -> Option<SharedString> {
    cx.try_global::<AppWallpaper>()
        .and_then(|wallpaper| wallpaper.url.clone())
}

fn set_wallpaper(theme: Option<&ApiTheme>, rest: Option<&RestClient>, cx: &mut App) {
    let url = theme.zip(rest).and_then(|(theme, rest)| {
        theme
            .background_image
            .as_deref()
            .filter(|hash| !hash.is_empty())
            .map(|hash| SharedString::from(rest.theme_background_url(&theme.id, hash)))
    });
    mutualzz_ui::set_wallpaper_active(url.is_some(), cx);
    cx.set_global(AppWallpaper { url });
}

pub fn override_wallpaper(url: SharedString, cx: &mut App) {
    mutualzz_ui::set_wallpaper_active(true, cx);
    cx.set_global(AppWallpaper { url: Some(url) });
}

pub fn app_font_family(cx: &App) -> SharedString {
    cx.try_global::<AppFont>()
        .and_then(|font| {
            font_store::resolved_family(font.value.as_deref(), font.owner_id.as_deref(), cx)
        })
        .unwrap_or_else(|| SharedString::from(crate::fonts::FONT_FAMILY))
}

fn set_app_font(
    theme: Option<&ApiTheme>,
    account_id: Option<&str>,
    rest: Option<&RestClient>,
    cx: &mut App,
) {
    let value = theme
        .and_then(|theme| theme.typography.font_family.as_deref())
        .and_then(extract_primary_font_family)
        .filter(|family| family != DEFAULT_FONT_FAMILY);
    let owner_id = theme
        .and_then(|theme| theme.author_id.clone())
        .or_else(|| account_id.map(str::to_owned));
    if let Some(rest) = rest {
        font_store::ensure_font(value.as_deref(), owner_id.as_deref(), rest, cx);
    }
    cx.set_global(AppFont { value, owner_id });
}

pub fn apply_user_theme(user_theme_id: Option<&str>, cx: &mut App) {
    let selected = user_theme_id.and_then(theme_store::find_theme).cloned();
    set_app_font(None, None, None, cx);
    set_wallpaper(None, None, cx);
    mutualzz_ui::change_theme(selected, cx);
}

pub fn apply_app_theme(
    user_theme_id: Option<&str>,
    space_theme_id: Option<&str>,
    custom_themes: &[ApiTheme],
    account_id: Option<&str>,
    rest: &RestClient,
    cx: &mut App,
) {
    let pick = |theme_id: Option<&str>| {
        theme_id.and_then(|theme_id| {
            theme_store::resolve_theme(theme_id, custom_themes).map(|theme| {
                let custom = custom_themes.iter().find(|custom| custom.id == theme_id);
                (theme, custom)
            })
        })
    };
    let selected = match space_theme_id {
        Some(space_theme_id) => pick(Some(space_theme_id)).or_else(|| pick(user_theme_id)),
        None => pick(user_theme_id),
    };
    let custom = selected.as_ref().and_then(|(_theme, custom)| *custom);
    set_app_font(custom, account_id, Some(rest), cx);
    set_wallpaper(custom, Some(rest), cx);
    mutualzz_ui::change_theme(selected.map(|(theme, _custom)| theme), cx);
}
