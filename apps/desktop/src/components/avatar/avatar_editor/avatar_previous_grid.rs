use gpui::{AnyElement, App, CursorStyle, Entity, FontWeight, SharedString, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{IconButton, IconButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::avatar::avatar_editor::avatar_default_grid::{
    avatar_image, selection_ring, selection_ring_color,
};
use crate::components::avatar::use_previous_avatar::{PreviousAvatarRemoved, PreviousAvatarState};
use crate::components::icon_button;

const KEY_RING_RADIUS: f32 = 999.0;

pub fn avatar_previous_grid(
    state: &Entity<PreviousAvatarState>,
    account: &User,
    rest: &RestClient,
    on_removed: &PreviousAvatarRemoved,
    cx: &App,
) -> AnyElement {
    let previous = account.previous_avatars.clone().unwrap_or_default();
    if previous.is_empty() {
        return div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .items_center()
            .child(
                div()
                    .typography(TypographyLevel::H6)
                    .font_weight(FontWeight::BOLD)
                    .child(t("settings:profile.avatar.presets.noPreviousFound")),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(t("settings:profile.avatar.presets.previousAutoSaveHint")),
            )
            .into_any_element();
    }
    let snapshot = state.read(cx);
    let selected = snapshot.selected.clone();
    let focused = snapshot.focused.clone();
    let deleting = snapshot.deleting;
    let cursor = if snapshot.saving {
        CursorStyle::OperationNotAllowed
    } else {
        CursorStyle::PointingHand
    };
    let ring_color = selection_ring_color(cx);
    let items = previous.into_iter().map(|hash| {
        let is_selected = selected.as_deref() == Some(hash.as_str());
        let show_delete = is_selected || focused.as_deref() == Some(hash.as_str());
        let hover_state = state.clone();
        let hover_hash = hash.clone();
        let select_state = state.clone();
        let select_hash = hash.clone();
        let key_state = state.clone();
        let key_hash = hash.clone();
        let delete_state = state.clone();
        let delete_hash = hash.clone();
        let delete_rest = rest.clone();
        let on_removed = on_removed.clone();
        div()
            .id(SharedString::from(format!("previous-avatar-{hash}")))
            .relative()
            .on_hover(move |hovered, _window, cx| {
                let hovered = *hovered;
                let hash = hover_hash.clone();
                hover_state.update(cx, |state, cx| {
                    state.focused = hovered.then_some(hash);
                    cx.notify();
                });
            })
            .child(
                avatar_image(rest.previous_avatar_url(&account.id, &hash))
                    .id(SharedString::from(format!("previous-avatar-image-{hash}")))
                    .when(is_selected, |avatar| {
                        avatar.shadow(selection_ring(ring_color))
                    })
                    .cursor(cursor)
                    .on_click(move |_event, _window, cx| {
                        let hash = select_hash.clone();
                        select_state.update(cx, |state, cx| state.select(hash, cx));
                    }),
            )
            .child(
                mutualzz_ui::KeyTarget::new("previous-avatar-key")
                    .radius(gpui::px(KEY_RING_RADIUS))
                    .on_click(move |_event, _window, cx| {
                        let hash = key_hash.clone();
                        key_state.update(cx, |state, cx| state.select(hash, cx));
                    }),
            )
            .when(show_delete, |item| {
                item.child(
                    div().absolute().top_0().right_0().child(
                        IconButton::new(
                            SharedString::from(format!("delete-previous-{hash}")),
                            Icon::new(IconName::Trash).weight(Weight::Fill),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Danger.into(),
                                disabled: deleting,
                                ..icon_button::default_props(cx)
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            let hash = delete_hash.clone();
                            let rest = delete_rest.clone();
                            let on_removed = on_removed.clone();
                            delete_state
                                .update(cx, |state, cx| state.delete(hash, rest, on_removed, cx));
                        }),
                    ),
                )
            })
    });
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(2.5))
        .justify_center()
        .items_center()
        .children(items)
        .into_any_element()
}
