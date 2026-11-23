use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, Pixels, Window, div, prelude::*, px, relative};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, IconButton, PaperProps, PaperVariant, StyledTypography, Tooltip,
    resolve_paper_styles,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::small_activity_status::small_activity_status;
use crate::components::status_badge::status_badge_layout;
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge};

const USER_BAR_WIDTH_FRACTION: f32 = 0.975;
const BAR_RADIUS: f32 = 15.0;
const BAR_MIN_WIDTH: f32 = 160.0;
const BAR_ELEVATION: u8 = 1;
const BAR_ELEVATION_EMBOSSED: u8 = 5;
const ACCOUNT_RADIUS: f32 = 6.0;
const AVATAR_SIZE: f32 = 48.0;
const HOVER_TINT_ALPHA: u8 = 10;

pub type UserBarAction = Rc<dyn Fn(&mut Window, &mut App)>;
pub type OpenAccountMenu = Rc<dyn Fn(gpui::Bounds<gpui::Pixels>, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct UserBar {
    pub account: User,
    pub status: String,
    pub summary: Option<crate::components::presence::ActivitySummary>,
    pub rest: RestClient,
    pub on_open_settings: UserBarAction,
    pub on_open_account: Option<OpenAccountMenu>,
}

fn control(
    id: &'static str,
    tooltip: &str,
    icon: IconName,
    on_click: Option<UserBarAction>,
    cx: &App,
) -> gpui::AnyElement {
    Tooltip::new(
        format!("{id}-tooltip"),
        crate::components::tooltip::props(tooltip),
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon).weight(Weight::Fill),
            icon_button::default_props(cx),
        )
        .when_some(on_click, |button, on_click| {
            button.on_click(move |_event, window, cx| on_click(window, cx))
        }),
    )
    .into_any_element()
}

impl RenderOnce for UserBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hover_state = window.use_keyed_state("user-bar-hovered", cx, |_window, _cx| false);
        let hovered = *hover_state.read(cx);
        let bar_width = window
            .use_keyed_state("user-bar-width", cx, |_window, _cx| {
                Rc::new(Cell::new(None::<Pixels>))
            })
            .read(cx)
            .clone();
        let theme = cx.theme();
        let neutral_tint = with_alpha(theme.colors.neutral, HOVER_TINT_ALPHA);
        let bar_props = PaperProps {
            elevation: crate::components::paper::embossed(BAR_ELEVATION_EMBOSSED, BAR_ELEVATION),
            ..paper::default_props()
        };
        let badge_center = f32::from(theme_spacing(2.5) + theme_spacing(1.0))
            + status_badge_layout(AVATAR_SIZE).center_x;
        let badge_position = bar_width
            .get()
            .map_or(0.0, |width| badge_center / f32::from(width).max(1.0));
        let bar_styles = resolve_paper_styles(theme, &bar_props);
        let bar_background = bar_styles
            .color_at(badge_position)
            .unwrap_or_else(|| theme.colors.surface.solid());
        let cut_color = if hovered {
            bar_background.blend(neutral_tint)
        } else {
            bar_background
        };
        let muted = theme.typography.colors.muted;

        let account_panel = paper(
            PaperProps {
                variant: if hovered {
                    PaperVariant::Soft
                } else {
                    PaperVariant::Plain
                },
                color: with_alpha(theme.colors.neutral, 90).into(),
                ..PaperProps::default()
            },
            cx,
        )
        .id("user-bar-account")
        .user_select_none()
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            std::time::Duration::from_millis(200),
            gpui::css_ease,
        )
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.5))
        .w_full()
        .px(theme_spacing(1.0))
        .py(theme_spacing(0.25))
        .min_w_0()
        .rounded(px(ACCOUNT_RADIUS))
        .cursor_pointer()
        .on_hover(move |is_hovered, _window, cx| {
            let is_hovered = *is_hovered;
            hover_state.update(cx, |hovered, cx| {
                *hovered = is_hovered;
                cx.notify();
            });
        })
        .child(user_avatar_with_badge(
            Some(&self.account),
            &self.rest,
            AVATAR_SIZE,
            false,
            AvatarBadge {
                status: &self.status,
                cut_color,
                show_offline: false,
            },
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .min_w_0()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(self.account.display_name().to_owned()),
                        ),
                )
                .when(hovered, |column| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(self.account.username.clone()),
                    )
                })
                .when(!hovered, |column| {
                    column.children(small_activity_status(
                        self.summary.as_ref(),
                        crate::components::small_activity_status::SmallActivityOptions {
                            show_status: true,
                            ..Default::default()
                        },
                        &self.rest,
                        cx,
                    ))
                }),
        );

        let measured_width = bar_width.clone();
        div()
            .on_children_prepainted(move |children_bounds, window, _cx| {
                let width = children_bounds.first().map(|bounds| bounds.size.width);
                if width != measured_width.get() {
                    measured_width.set(width);
                    window.refresh();
                }
            })
            .flex()
            .flex_col()
            .flex_none()
            .mb(theme_spacing(2.0))
            .ml(theme_spacing(1.0))
            .w(relative(USER_BAR_WIDTH_FRACTION))
            .child(
                paper(bar_props, cx)
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px(theme_spacing(2.5))
                    .py(theme_spacing(1.25))
                    .gap(theme_spacing(1.25))
                    .w_full()
                    .min_w(px(BAR_MIN_WIDTH))
                    .rounded(px(BAR_RADIUS))
                    .child({
                        let bounds =
                            Rc::new(std::cell::Cell::new(None::<gpui::Bounds<gpui::Pixels>>));
                        let record = bounds.clone();
                        let open_account = self.on_open_account.clone();
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_children_prepainted(move |children_bounds, _window, _cx| {
                                record.set(children_bounds.first().copied());
                            })
                            .child(account_panel.when_some(open_account, |panel, open| {
                                panel.on_click(move |_event, window, cx| {
                                    if let Some(anchor) = bounds.get() {
                                        open(anchor, window, cx);
                                    }
                                })
                            }))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_none()
                            .items_center()
                            .gap(theme_spacing(0.25))
                            .mr(theme_spacing(1.25))
                            .child(control(
                                "user-bar-mute",
                                &t("chat:voice.controls.mute"),
                                IconName::Microphone,
                                None,
                                cx,
                            ))
                            .child(control(
                                "user-bar-deafen",
                                &t("chat:voice.controls.deafen"),
                                IconName::Headphones,
                                None,
                                cx,
                            ))
                            .child(control(
                                "user-bar-settings",
                                &t("chat:voice.controls.settings"),
                                IconName::Gear,
                                Some(self.on_open_settings),
                                cx,
                            )),
                    ),
            )
    }
}
