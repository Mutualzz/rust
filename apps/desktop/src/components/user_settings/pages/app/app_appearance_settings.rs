use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{
    IconButton, IconButtonProps, StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{
    Size, SizeValue, Theme, TypographyLevel, UiDensityScale, Variant, theme_spacing,
};

use crate::components::settings::settings_card::settings_card;
use crate::components::theme_list::{ThemeList, ThemeListProps, system_theme};
use crate::components::user_settings::settings_field::settings_toggle_row;
use crate::components::{icon_button, tooltip};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppearanceAction {
    SelectTheme(Option<String>),
    DeleteTheme(String),
    CreateTheme,
    BrowseThemes,
    SetPreferEmbossed(bool),
    SelectIcon(Option<String>),
    SetDefaultMemberListVisible(bool),
    ResetChannelListWidth,
    ResetDmChannelListWidth,
    ResetFeedSidebarWidth,
    ResetCollapsedCategories,
    ResetSpaceOrder,
    SetDontShowLinkWarning(bool),
    SetReducedMotion(bool),
    SetCosmeticAnimation(mutualzz_client::cosmetics::CosmeticAnimationMode),
    SetHighContrast(bool),
    SetUiDensity(UiDensityScale),
}

pub type AppearanceHandler = Rc<dyn Fn(AppearanceAction, &mut Window, &mut App)>;

#[derive(Clone, Default)]
pub struct AppearanceValues {
    pub current_theme_id: Option<String>,
    pub user_themes: Vec<Theme>,
    pub removed_theme_ids: Vec<String>,
    pub saved_themes: Vec<Theme>,
    pub icon_themes: Vec<Theme>,
    pub prefer_embossed: bool,
    pub current_icon: Option<String>,
    pub default_member_list_visible: bool,
    pub dont_show_link_warning: bool,
    pub reduced_motion: bool,
    pub cosmetic_animation: mutualzz_client::cosmetics::CosmeticAnimationMode,
    pub high_contrast: bool,
    pub ui_density: UiDensityScale,
}

pub struct AppearanceProps {
    pub values: AppearanceValues,
    pub content_width: f32,
    pub on_action: AppearanceHandler,
}

pub fn appearance_toggle(
    id: &'static str,
    title_key: &str,
    description_key: Option<&str>,
    checked: bool,
    action: fn(bool) -> AppearanceAction,
    on_action: &AppearanceHandler,
    cx: &App,
) -> AnyElement {
    let on_action = on_action.clone();
    settings_toggle_row(
        id,
        &t(title_key),
        description_key.map(t).as_deref(),
        checked,
        move |checked, window, cx| on_action(action(checked), window, cx),
        cx,
    )
    .into_any_element()
}

pub fn app_appearance_settings(props: AppearanceProps, window: &Window, cx: &App) -> AnyElement {
    let AppearanceProps {
        values,
        content_width,
        on_action,
    } = props;
    let create_action = on_action.clone();
    let browse_action = on_action.clone();
    let select_action = on_action.clone();
    let delete_action = on_action;
    let selected_id = values.current_theme_id.clone();
    let current_id = values.current_theme_id;
    settings_card(cx)
        .gap(theme_spacing(2.5))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyLg)
                        .font_weight(FontWeight::BOLD)
                        .child(t("settings:appearance.themes")),
                )
                .child(
                    Tooltip::new(
                        "appearance-create-theme-tooltip",
                        TooltipProps {
                            placement: TooltipPlacement::Top,
                            ..tooltip::props(t("settings:appearance.createCustomTheme"))
                        },
                    )
                    .child(
                        IconButton::new(
                            "appearance-create-theme",
                            Icon::new(IconName::Palette).weight(Weight::Fill),
                            IconButtonProps {
                                variant: Variant::Soft,
                                size: SizeValue::Size(Size::Sm),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("settings:appearance.createCustomTheme"))
                        .on_click(move |_event, window, cx| {
                            create_action(AppearanceAction::CreateTheme, window, cx)
                        }),
                    ),
                )
                .child(
                    Tooltip::new(
                        "appearance-browse-themes-tooltip",
                        TooltipProps {
                            placement: TooltipPlacement::Top,
                            ..tooltip::props(t("settings:appearance.browseThemes"))
                        },
                    )
                    .child(
                        IconButton::new(
                            "appearance-browse-themes",
                            Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold),
                            IconButtonProps {
                                variant: Variant::Soft,
                                size: SizeValue::Size(Size::Sm),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("settings:appearance.browseThemes"))
                        .on_click(move |_event, window, cx| {
                            browse_action(AppearanceAction::BrowseThemes, window, cx)
                        }),
                    ),
                ),
        )
        .child(ThemeList(ThemeListProps {
            id: "appearance-themes",
            width: content_width - f32::from(theme_spacing(4.0)) * 2.0,
            max_height: None,
            selected_id,
            none_label: t("settings:appearance.syncWithSystem"),
            none_theme: system_theme(window),
            custom_themes: values.user_themes,
            removed_theme_ids: values.removed_theme_ids,
            saved_themes: values.saved_themes,
            custom_label: t("settings:appearance.yourThemes"),
            custom_empty_label: None,
            on_select: Rc::new(move |theme_id, window, cx| {
                if theme_id != current_id {
                    select_action(AppearanceAction::SelectTheme(theme_id), window, cx);
                }
            }),
            on_delete: Some(Rc::new(move |theme_id, window, cx| {
                delete_action(AppearanceAction::DeleteTheme(theme_id), window, cx);
            })),
        }))
        .into_any_element()
}
