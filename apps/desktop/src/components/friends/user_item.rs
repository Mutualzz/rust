use gpui::{App, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::{
    RELATIONSHIP_FRIEND, RELATIONSHIP_INCOMING_REQUEST, RELATIONSHIP_OUTGOING_REQUEST,
};
use mutualzz_ui::{ActiveTheme, ButtonColor, IconButton, IconButtonProps, PaperProps, Tooltip};
use mutualzz_ui_core::{Color, Variant, dynamic_elevation, theme_spacing};

use crate::components::friends::{FriendAction, FriendActionHandler, FriendEntry};
use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};

const ITEM_RADIUS: f32 = 6.0;
const AVATAR_SIZE: f32 = 36.0;
const ACTION_PADDING: f32 = 8.0;
const HOVER_ELEVATION: i8 = 1;
const HOVER_ELEVATION_EMBOSSED: i8 = 4;

fn action_button(
    user_id: &str,
    action: FriendAction,
    tooltip: &str,
    icon: Icon,
    on_action: FriendActionHandler,
    cx: &App,
) -> gpui::AnyElement {
    let id = format!("friend-{action:?}-{user_id}");
    let target = user_id.to_owned();
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        crate::components::tooltip::props(tooltip),
    )
    .child(
        IconButton::new(
            SharedString::from(id),
            icon,
            IconButtonProps {
                color: ButtonColor::from(Color::Neutral),
                variant: Variant::Solid,
                padding: px(ACTION_PADDING),
                ..icon_button::default_props(cx)
            },
        )
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            on_action(action, &target, window, cx);
        }),
    )
    .into_any_element()
}

pub fn user_item(
    entry: &FriendEntry,
    rest: &RestClient,
    on_action: FriendActionHandler,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let surface = cx.theme().colors.surface.solid();
    let hover_background = dynamic_elevation(
        surface,
        crate::components::paper::embossed(HOVER_ELEVATION_EMBOSSED, HOVER_ELEVATION),
    );
    let user_id = entry.user.id.clone();
    let open_action = on_action.clone();
    let relationship_type = entry.relationship_type;

    paper(
        PaperProps {
            elevation: crate::components::paper::embossed(3, 0),
            ..paper::default_props()
        },
        cx,
    )
    .id(SharedString::from(format!("friend-{user_id}")))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .border_l_0()
    .border_r_0()
    .rounded(px(ITEM_RADIUS))
    .p(theme_spacing(4.0))
    .flex_row()
    .justify_between()
    .items_center()
    .cursor_pointer()
    .hover(move |item| item.bg(hover_background))
    .on_click({
        let user_id = user_id.clone();
        move |_event, window, cx| open_action(FriendAction::Message, &user_id, window, cx)
    })
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.5))
            .child(user_avatar_with_badge(
                Some(&entry.user),
                rest,
                AVATAR_SIZE,
                false,
                AvatarBadge {
                    member_cosmetics: None,
                    member_avatar: None,
                    status: &entry.status,
                    cut_color: surface,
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
                    .child(user_display_name(
                        UserDisplayNameProps {
                            id: SharedString::from(format!("friend-name-{}", entry.user.id)),
                            text: entry.user.display_name(),
                            user_id: Some(&entry.user.id),
                            style: entry.user.display_name_style.as_ref(),
                            fallback_color: None,
                        },
                        div,
                        window,
                        cx,
                    ))
                    .children(
                        crate::components::small_activity_status::small_activity_status(
                            entry.summary.as_ref(),
                            crate::components::small_activity_status::SmallActivityOptions::default(
                            ),
                            rest,
                            cx,
                        ),
                    ),
            ),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.5))
            .when(relationship_type == RELATIONSHIP_FRIEND, |actions| {
                actions.child(action_button(
                    &user_id,
                    FriendAction::Message,
                    &t("chat:contextMenu.message"),
                    Icon::new(IconName::ChatCircle).weight(Weight::Fill),
                    on_action.clone(),
                    cx,
                ))
            })
            .when(
                relationship_type == RELATIONSHIP_OUTGOING_REQUEST,
                |actions| {
                    actions.child(action_button(
                        &user_id,
                        FriendAction::Cancel,
                        &t("chat:contextMenu.cancelFriendRequest"),
                        Icon::new(IconName::X),
                        on_action.clone(),
                        cx,
                    ))
                },
            )
            .when(
                relationship_type == RELATIONSHIP_INCOMING_REQUEST,
                |actions| {
                    actions
                        .child(action_button(
                            &user_id,
                            FriendAction::Accept,
                            &t("chat:contextMenu.acceptFriendRequest"),
                            Icon::new(IconName::Check),
                            on_action.clone(),
                            cx,
                        ))
                        .child(action_button(
                            &user_id,
                            FriendAction::Decline,
                            &t("chat:contextMenu.declineFriendRequest"),
                            Icon::new(IconName::X),
                            on_action.clone(),
                            cx,
                        ))
                },
            ),
    )
}
