use gpui::{App, Global, SharedString, Window};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::{DEFAULT_FONT_FAMILY, extract_primary_font_family};
use mutualzz_protocol::ApiTheme;
use mutualzz_ui::ActiveTheme;

use crate::stores::{font_store, theme_creator_store, theme_store};

pub fn sync_ui_labels(cx: &mut App) {
    use mutualzz_i18n::t;
    let labels = mutualzz_ui::UiLabels {
        close_modal: t("a11y.closeModal").into(),
        increment: t("a11y.increment").into(),
        decrement: t("a11y.decrement").into(),
        show_password: t("a11y.showPassword").into(),
        select_placeholder: t("select.placeholder").into(),
        previous_month: t("datePicker.previousMonth").into(),
        next_month: t("datePicker.nextMonth").into(),
        previous_year: t("datePicker.previousYear").into(),
        next_year: t("datePicker.nextYear").into(),
        previous_years: t("datePicker.previousYears").into(),
        next_years: t("datePicker.nextYears").into(),
        choose_date: t("datePicker.chooseDate").into(),
        choose_time: t("datePicker.chooseTime").into(),
        hours: t("datePicker.hours").into(),
        minutes: t("datePicker.minutes").into(),
        day_period: t("datePicker.dayPeriod").into(),
        done: t("datePicker.done").into(),
        color_solid: t("colorPicker.solid").into(),
        color_gradient: t("colorPicker.gradient").into(),
        color_stop: t("colorPicker.colorStop").into(),
        add_color_stop: t("colorPicker.addColor").into(),
        remove_color_stop: t("colorPicker.removeColor").into(),
        stop_position: t("colorPicker.position").into(),
        gradient_angle: t("colorPicker.angle").into(),
        theme_colors: t("colorPicker.theme").into(),
        recent_colors: t("colorPicker.recent").into(),
        hue: t("colorPicker.hue").into(),
        saturation: t("colorPicker.saturation").into(),
        change_color_format: t("colorPicker.changeFormat").into(),
    };
    let locale = SharedString::from(mutualzz_i18n::current_locale());
    mutualzz_ui::set_ui_labels(labels, Some(locale), cx);
}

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

fn sync_system_theme(cx: &mut App) {
    theme_creator_store::sync_prefers_dark(cx);
    if cx.theme_type().is_none() {
        mutualzz_ui::change_theme(None, cx);
    }
}

pub fn follow_system_theme(window: &Window, cx: &mut App) {
    sync_system_theme(cx);
    window
        .observe_window_appearance(|window, cx| {
            sync_system_theme(cx);
            window.refresh();
        })
        .detach();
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
            let removed = custom_themes
                .iter()
                .any(|custom| custom.id == theme_id && custom.is_removed());
            if removed {
                return None;
            }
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
