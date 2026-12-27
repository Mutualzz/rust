use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Skeleton, SkeletonLength,
    SkeletonProps, SkeletonVariant, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::friends::{FriendActionHandler, FriendEntry, user_item::user_item};
use crate::components::icon_button;
use crate::components::notification_center::inbox_parts::{InboxAction, inbox_empty_state};
use crate::components::skeletons::skeleton_group::{pick_text_width, skeleton_group};
use crate::components::user::user_avatar::user_avatar;

const ROW_GAP: f32 = 3.0;
const ROW_PADDING_BLOCK: f32 = 2.5;
const ROW_PADDING_INLINE: f32 = 3.0;
const ROW_RADIUS: f32 = 8.0;
const LEADING_SIZE: f32 = 32.0;
const BUBBLE_ICON_SIZE: f32 = 18.0;
const NEW_DOT_SIZE: f32 = 8.0;
const DISMISS_ICON_SIZE: f32 = 12.0;
const DISMISS_PADDING: f32 = 4.0;
const SECTION_PADDING_INLINE: f32 = 3.0;
const SKELETON_COUNT: usize = 5;
const SKELETON_LINE_FONT_SIZE: f32 = 13.0;
const SKELETON_TIME_FONT_SIZE: f32 = 11.0;
const SKELETON_TIME_WIDTH: f32 = 48.0;

pub enum NotificationLeading {
    Actor(Box<User>),
    Icon(IconName),
}

pub struct NotificationRow {
    pub id: String,
    pub leading: NotificationLeading,
    pub text: String,
    pub time: String,
    pub is_new: bool,
    pub today: bool,
    pub on_open: Option<InboxAction>,
}

pub struct ForYouData {
    pub incoming: Vec<FriendEntry>,
    pub notifications: Vec<NotificationRow>,
    pub loaded: bool,
    pub loading: bool,
    pub has_more: bool,
}

pub type DismissHandler = Rc<dyn Fn(String, &mut App)>;

pub struct ForYouHandlers {
    pub on_friend_action: FriendActionHandler,
    pub on_dismiss: DismissHandler,
    pub on_load_more: InboxAction,
}

fn section_label(text: &str, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::LabelXs)
        .text_color(cx.theme().typography.colors.muted)
        .font_weight(FontWeight::BOLD)
        .px(theme_spacing(SECTION_PADDING_INLINE))
        .letter_spacing(gpui::px(0.4))
        .child(text.to_uppercase())
        .into_any_element()
}

fn icon_bubble(icon: IconName, cx: &App) -> AnyElement {
    let colors = cx.theme().colors;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(LEADING_SIZE))
        .rounded_full()
        .bg(colors.surface.solid())
        .text_color(colors.primary)
        .child(
            Icon::new(icon)
                .weight(if matches!(icon, IconName::TextAa | IconName::Sparkle) {
                    Weight::Bold
                } else {
                    Weight::Fill
                })
                .size(px(BUBBLE_ICON_SIZE)),
        )
        .into_any_element()
}

fn notification_entry(
    row: NotificationRow,
    rest: &RestClient,
    on_dismiss: DismissHandler,
    cx: &App,
) -> AnyElement {
    let surface = cx.theme().colors.surface.solid();
    let muted = cx.theme().typography.colors.muted;
    let primary = cx.theme().colors.primary;
    let leading = match row.leading {
        NotificationLeading::Actor(actor) => {
            user_avatar(Some(&actor), rest, LEADING_SIZE, false, cx).into_any_element()
        }
        NotificationLeading::Icon(icon) => icon_bubble(icon, cx),
    };
    let dismiss_id = row.id.clone();
    div()
        .id(SharedString::from(format!("inbox-notification-{}", row.id)))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            std::time::Duration::from_millis(120),
            gpui::css_ease,
        )
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(ROW_GAP))
        .py(theme_spacing(ROW_PADDING_BLOCK))
        .px(theme_spacing(ROW_PADDING_INLINE))
        .rounded(px(ROW_RADIUS))
        .hover(move |style| style.bg(surface))
        .when_some(row.on_open, |entry, on_open| {
            entry
                .cursor_pointer()
                .on_click(move |_event, window, cx| on_open(window, cx))
        })
        .child(leading)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .typography(TypographyLevel::BodySm)
                .child(row.text),
        )
        .child(
            div()
                .flex_none()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(row.time),
        )
        .when(row.is_new, |entry| {
            entry.child(
                div()
                    .flex_none()
                    .size(px(NEW_DOT_SIZE))
                    .rounded_full()
                    .bg(primary),
            )
        })
        .child(
            Tooltip::new(
                SharedString::from(format!("inbox-dismiss-tooltip-{}", row.id)),
                crate::components::tooltip::props(t("common:notifications.dismiss")),
            )
            .child(
                IconButton::new(
                    SharedString::from(format!("inbox-dismiss-{}", row.id)),
                    Icon::new(IconName::X),
                    IconButtonProps {
                        size: SizeValue::Pixels(DISMISS_ICON_SIZE),
                        padding: px(DISMISS_PADDING),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(move |_event, _window, cx| {
                    cx.stop_propagation();
                    on_dismiss(dismiss_id.clone(), cx);
                }),
            ),
        )
        .into_any_element()
}

fn notification_list_skeleton() -> AnyElement {
    skeleton_group(
        "inbox-notification-skeleton",
        mutualzz_i18n::t("common:notifications.loading"),
        SKELETON_COUNT,
        0.25,
        |index| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .px(theme_spacing(1.0))
                .py(theme_spacing(0.75))
                .child(Skeleton::new(
                    SharedString::from(format!("inbox-notification-skeleton-{index}-avatar")),
                    SkeletonProps {
                        variant: SkeletonVariant::Circular,
                        width: Some(SkeletonLength::Pixels(LEADING_SIZE)),
                        height: Some(LEADING_SIZE),
                        ..SkeletonProps::default()
                    },
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(Skeleton::new(
                            SharedString::from(format!("inbox-notification-skeleton-{index}-text")),
                            SkeletonProps {
                                width: Some(SkeletonLength::Fraction(pick_text_width(index, 2))),
                                font_size: Some(SKELETON_LINE_FONT_SIZE),
                                ..SkeletonProps::default()
                            },
                        ))
                        .child(Skeleton::new(
                            SharedString::from(format!("inbox-notification-skeleton-{index}-time")),
                            SkeletonProps {
                                width: Some(SkeletonLength::Pixels(SKELETON_TIME_WIDTH)),
                                font_size: Some(SKELETON_TIME_FONT_SIZE),
                                ..SkeletonProps::default()
                            },
                        )),
                )
                .into_any_element()
        },
    )
    .into_any_element()
}

pub fn for_you_tab(
    data: ForYouData,
    handlers: ForYouHandlers,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if data.incoming.is_empty() && data.notifications.is_empty() && data.loaded {
        return inbox_empty_state(
            IconName::Bell,
            &t("common:notifications.emptyForYouTitle"),
            &t("common:notifications.emptyForYouDescription"),
            cx,
        );
    }
    let (today, earlier): (Vec<NotificationRow>, Vec<NotificationRow>) =
        data.notifications.into_iter().partition(|row| row.today);
    let incoming: Vec<AnyElement> = data
        .incoming
        .iter()
        .map(|entry| {
            user_item(entry, rest, handlers.on_friend_action.clone(), window, cx).into_any_element()
        })
        .collect();
    let section =
        |label: &str, rows: Vec<NotificationRow>, on_dismiss: &DismissHandler, cx: &App| {
            (!rows.is_empty()).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.25))
                    .child(section_label(label, cx))
                    .children(
                        rows.into_iter()
                            .map(|row| notification_entry(row, rest, on_dismiss.clone(), cx)),
                    )
            })
        };
    let today_section = section(
        &t("common:notifications.today"),
        today,
        &handlers.on_dismiss,
        cx,
    );
    let earlier_section = section(
        &t("common:notifications.earlier"),
        earlier,
        &handlers.on_dismiss,
        cx,
    );
    let on_load_more = handlers.on_load_more;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .when(!incoming.is_empty(), |column| {
            column.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(section_label(&t("common:notifications.friendRequests"), cx))
                    .children(incoming),
            )
        })
        .when(!data.loaded, |column| {
            column.child(notification_list_skeleton())
        })
        .children(today_section)
        .children(earlier_section)
        .when(data.has_more, |column| {
            column.child(
                Button::new(
                    "inbox-load-more",
                    t("common:notifications.loadMore"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Plain,
                        disabled: data.loading,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    on_load_more(window, cx);
                }),
            )
        })
        .into_any_element()
}
