use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, Hsla, SharedString, Stateful, Window, div, prelude::*, px, rgb,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, icon_slot};
use mutualzz_ui_core::{SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing};

use crate::components::message::blocked_messages_notice::BlockedMessagesNotice;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;

const CARD_RADIUS: f32 = 8.0;
const CARD_PADDING_Y: f32 = 3.0;
const CARD_PADDING_X: f32 = 3.5;
const CARD_GAP: f32 = 3.0;
const AVATAR_SIZE: f32 = 28.0;
const MOBILE_ICON_SIZE: f32 = 12.0;
const MOBILE_ICON_COLOR: u32 = 0xFAA81A;
const JUMP_ICON_SIZE: f32 = 13.0;
const JUMP_GAP: f32 = 1.0;
const JUMP_IDLE_OPACITY: f32 = 0.45;

pub type ResultClick = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct MessageSearchResultRowProps {
    pub id: SharedString,
    pub author: Option<User>,
    pub display_name: String,
    pub author_color: Option<Hsla>,
    pub is_mobile: bool,
    pub time_label: String,
    pub content: AnyElement,
    pub on_click: ResultClick,
}

fn result_card(id: SharedString, cx: &App) -> Stateful<mutualzz_ui::Surface> {
    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: 1,
            surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
            ..paper::default_props()
        },
        cx,
    )
    .id(id)
    .flex_row()
    .items_start()
    .gap(theme_spacing(CARD_GAP))
    .py(theme_spacing(CARD_PADDING_Y))
    .px(theme_spacing(CARD_PADDING_X))
    .rounded(px(CARD_RADIUS))
    .min_w_0()
    .overflow_hidden()
}

pub fn blocked_search_result_row(
    id: SharedString,
    on_show: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let notice_id = SharedString::from(format!("{id}-blocked"));
    result_card(id, cx)
        .child(BlockedMessagesNotice::new(notice_id, on_show))
        .into_any_element()
}

pub fn message_search_result_row(
    props: MessageSearchResultRowProps,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let MessageSearchResultRowProps {
        id,
        author,
        display_name,
        author_color,
        is_mobile,
        time_label,
        content,
        on_click,
    } = props;
    let group = SharedString::from(format!("{id}-group"));
    result_card(id, cx)
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .group(group.clone())
        .cursor_pointer()
        .on_click(move |_event, window, cx| on_click(window, cx))
        .child(user_avatar(author.as_ref(), rest, AVATAR_SIZE, false, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.4))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(0.5))
                                .min_w_0()
                                .child(
                                    div()
                                        .typography(TypographyLevel::LabelSm)
                                        .font_weight(FontWeight::BOLD)
                                        .when_some(author_color, |name, color| {
                                            name.text_color(color)
                                        })
                                        .truncate()
                                        .child(display_name),
                                )
                                .when(is_mobile, |row| {
                                    row.child(
                                        icon_slot(
                                            MOBILE_ICON_SIZE,
                                            Icon::new(IconName::DeviceMobile).weight(Weight::Fill),
                                        )
                                        .text_color(rgb(MOBILE_ICON_COLOR)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_none()
                                .items_center()
                                .gap(theme_spacing(0.75))
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(time_label),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_none()
                                        .items_center()
                                        .gap(theme_spacing(JUMP_GAP))
                                        .text_color(muted)
                                        .id("jump-hint")
                                        .transition_properties(
                                            &[gpui::TransitionProperty::Opacity],
                                            std::time::Duration::from_millis(120),
                                            gpui::css_ease,
                                        )
                                        .opacity(JUMP_IDLE_OPACITY)
                                        .group_hover(group, |hint| hint.opacity(1.0))
                                        .child(icon_slot(
                                            JUMP_ICON_SIZE,
                                            Icon::new(IconName::ArrowBendUpLeft)
                                                .weight(Weight::Bold),
                                        ))
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_color(muted)
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(t("chat:pins.jump")),
                                        ),
                                ),
                        ),
                )
                .child(content),
        )
        .into_any_element()
}
