use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{App, Entity, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DividerColor, DividerProps, HorizontalAlign,
    PaperProps, StyledTypography, divider,
};
use mutualzz_ui_core::{Color, TypographyColor, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;
use crate::components::user_settings::{SETTINGS_CATEGORIES, UserSettingsPage};

const SIDEBAR_WIDTH: f32 = 200.0;
const DIVIDER_OPACITY: f32 = 0.25;
const BUTTON_PADDING: f32 = 5.0;
const PROFILE_AVATAR_SIZE: f32 = 48.0;
const PROFILE_TOP_PADDING: f32 = 16.0;
const PAGE_BUTTON_GAP: f32 = 5.0;
const PENCIL_ICON_SIZE: f32 = 12.0;
const PRIVACY_URL: &str = "https://mutualzz.com/privacy";
const TERMS_URL: &str = "https://mutualzz.com/tos";
const CREDITS_URL: &str = "https://mutualzz.com/credits";

pub type SettingsAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct SettingsSidebarProps {
    pub current_user: Option<User>,
    pub rest: RestClient,
    pub page_state: Entity<UserSettingsPage>,
    pub on_open_support: SettingsAction,
    pub on_log_out: SettingsAction,
}

fn muted_divider(cx: &App) -> impl IntoElement {
    divider(
        DividerProps {
            line_color: DividerColor::Typography(TypographyColor::Muted),
            ..DividerProps::default()
        },
        cx,
    )
    .opacity(DIVIDER_OPACITY)
}

fn page_button(
    page: UserSettingsPage,
    current: UserSettingsPage,
    page_state: Entity<UserSettingsPage>,
) -> impl IntoElement {
    let selected = page == current;
    Button::new(
        SharedString::from(format!("settings-page-{page:?}")),
        page.label(),
        ButtonProps {
            variant: if selected {
                Variant::Soft
            } else {
                Variant::Plain
            },
            horizontal_align: HorizontalAlign::Left,
            padding: Some(px(BUTTON_PADDING)),
            disabled: selected,
            ..button::default_props()
        },
    )
    .start_decorator(Icon::new(page.icon()).weight(Weight::Fill))
    .on_click(move |_event, _window, cx| {
        page_state.update(cx, |current, cx| {
            *current = page;
            cx.notify();
        });
    })
}

fn footer_link(id: &'static str, label: &str, url: &'static str, cx: &App) -> gpui::AnyElement {
    let info = cx.theme().colors.info;
    div()
        .id(id)
        .typography(TypographyLevel::BodyXs)
        .text_color(info)
        .cursor_pointer()
        .hover(|link| link.underline())
        .child(label.to_owned())
        .on_click(move |_event, _window, cx| cx.open_url(url))
        .into_any_element()
}

fn profile_content(props: &SettingsSidebarProps, cx: &App) -> impl IntoElement {
    let text_colors = cx.theme().typography.colors;
    let display_name = props
        .current_user
        .as_ref()
        .map(|user| user.display_name().to_owned())
        .unwrap_or_default();
    div()
        .flex()
        .flex_row()
        .flex_1()
        .w_full()
        .items_center()
        .gap(theme_spacing(1.875))
        .child(user_avatar(
            props.current_user.as_ref(),
            &props.rest,
            PROFILE_AVATAR_SIZE,
            false,
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(theme_spacing(0.625))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .text_color(text_colors.primary)
                        .child(display_name),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .typography(TypographyLevel::BodyXs)
                        .text_color(text_colors.muted)
                        .child(t("settings:pages.avatarAndProfile"))
                        .child(
                            Icon::new(IconName::Pencil)
                                .size(px(PENCIL_ICON_SIZE))
                                .color(text_colors.muted),
                        ),
                ),
        )
}

pub fn user_settings_sidebar(props: SettingsSidebarProps, cx: &App) -> impl IntoElement {
    let text_colors = cx.theme().typography.colors;
    let danger = cx.theme().colors.danger;
    let current = *props.page_state.read(cx);
    let profile_state = props.page_state.clone();
    let on_open_support = props.on_open_support.clone();
    let on_log_out = props.on_log_out.clone();

    let profile_button = Button::new(
        "settings-profile",
        "",
        ButtonProps {
            color: ButtonColor::from(Color::Neutral),
            variant: if current == UserSettingsPage::Profile {
                Variant::Soft
            } else {
                Variant::Plain
            },
            horizontal_align: HorizontalAlign::Left,
            padding: Some(px(BUTTON_PADDING)),
            full_width: true,
            ..button::default_props()
        },
    )
    .content(profile_content(&props, cx))
    .on_click(move |_event, _window, cx| {
        profile_state.update(cx, |current, cx| {
            *current = UserSettingsPage::Profile;
            cx.notify();
        });
    });

    let categories: Vec<_> =
        SETTINGS_CATEGORIES
            .iter()
            .enumerate()
            .map(|(index, category)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.5))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(text_colors.muted)
                                    .mb(theme_spacing(1.25))
                                    .child(t(category.title_key)),
                            )
                            .child(div().flex().flex_col().gap(px(PAGE_BUTTON_GAP)).children(
                                category.pages.iter().map(|page| {
                                    page_button(*page, current, props.page_state.clone())
                                }),
                            )),
                    )
                    .when(index + 1 < SETTINGS_CATEGORIES.len(), |section| {
                        section.child(muted_divider(cx))
                    })
            })
            .collect();

    paper(
        PaperProps {
            elevation: crate::components::paper::embossed(5, 0),
            ..paper::default_props()
        },
        cx,
    )
    .id("user-settings-sidebar")
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .border_t_0()
    .border_l_0()
    .border_b_0()
    .flex_col()
    .flex_none()
    .w(px(SIDEBAR_WIDTH))
    .h_full()
    .overflow_y_scroll()
    .px(theme_spacing(2.5))
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(theme_spacing(2.5))
            .pb(theme_spacing(2.5))
            .child(div().pt(px(PROFILE_TOP_PADDING)).child(profile_button))
            .children(categories),
    )
    .child(muted_divider(cx))
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .py(theme_spacing(2.5))
            .child(
                Button::new(
                    "user-settings-support",
                    t("settings:helpAndSupport"),
                    ButtonProps {
                        color: ButtonColor::from(Color::Info),
                        variant: Variant::Plain,
                        horizontal_align: HorizontalAlign::Left,
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::Lifebuoy).weight(Weight::Fill))
                .on_click(move |_event, window, cx| on_open_support(window, cx)),
            )
            .child(
                Button::new(
                    "user-settings-log-out",
                    t("settings:logOut"),
                    ButtonProps {
                        color: ButtonColor::from(Color::Danger),
                        variant: Variant::Plain,
                        horizontal_align: HorizontalAlign::Left,
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::SignOut).weight(Weight::Fill))
                .on_click(move |_event, window, cx| on_log_out(window, cx)),
            ),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .pb(theme_spacing(4.0))
            .font_family(MONOSPACE_FONT)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .mb(theme_spacing(2.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(text_colors.muted)
                            .child(format!("Mutualzz v{}", env!("CARGO_PKG_VERSION"))),
                    )
                    .when(cfg!(debug_assertions), |version| {
                        version.child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(danger)
                                .child(t("settings:developmentBuild")),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(theme_spacing(1.0))
                    .child(footer_link(
                        "settings-privacy",
                        &t("settings:privacyPolicy"),
                        PRIVACY_URL,
                        cx,
                    ))
                    .child(footer_link(
                        "settings-terms",
                        &t("settings:termsOfService"),
                        TERMS_URL,
                        cx,
                    ))
                    .child(footer_link(
                        "settings-credits",
                        &t("settings:credits"),
                        CREDITS_URL,
                        cx,
                    )),
            ),
    )
}
