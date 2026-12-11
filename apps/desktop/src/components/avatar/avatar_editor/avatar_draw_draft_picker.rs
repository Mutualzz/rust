use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Entity, FontWeight, Image, ImageFormat, SharedString, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_i18n::{t, t_count};
use mutualzz_ui::{
    Button, ButtonProps, IconButton, IconButtonProps, Select, SelectOption, SelectProps,
    StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::avatar::use_avatar_draw::AvatarDrawState;
use crate::components::icon_button;
use crate::stores::draft_store::DraftStore;

const THUMBNAIL_SIZE: f32 = 40.0;
const INLINE_SELECT_WIDTH: f32 = 200.0;

fn draft_options(cx: &App) -> Vec<SelectOption> {
    cx.global::<DraftStore>()
        .avatars
        .iter()
        .map(|draft| {
            let id: SharedString = draft.id.clone().into();
            let thumbnail = Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                draft.image.clone().into_bytes(),
            ));
            let label = id.clone();
            SelectOption {
                value: id.clone(),
                label: id,
                variant: Some(Variant::Plain),
                content: Some(Rc::new(
                    move |_window: &mut gpui::Window, _cx: &mut gpui::App| {
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .justify_between()
                            .items_center()
                            .gap(theme_spacing(1.0))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .child(label.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .size(px(THUMBNAIL_SIZE))
                                    .child(img(thumbnail.clone()).size_full()),
                            )
                            .into_any_element()
                    },
                )),
            }
        })
        .collect()
}

fn drafts_placeholder(count: usize) -> SharedString {
    if count == 0 {
        t("settings:profile.avatar.draw.noSavedDrafts").into()
    } else {
        t_count(
            "settings:profile.avatar.draw.draftsPlaceholder",
            count as i64,
            &[],
        )
        .into()
    }
}

pub fn avatar_draw_draft_picker(
    state: &Entity<AvatarDrawState>,
    compact: bool,
    inline: bool,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let saving = snapshot.saving;
    let has_selection = snapshot.selected_draft_id.is_some();
    let count = cx.global::<DraftStore>().avatars.len();
    let control_size = if compact || inline {
        Size::Sm
    } else {
        Size::Md
    };
    let select_state = state.clone();
    let select = Select::new(
        "avatar-draw-drafts",
        SelectProps {
            size: SizeValue::Size(control_size),
            disabled: count == 0 || saving,
            ..SelectProps::default()
        },
        draft_options(cx),
        None,
    )
    .placeholder(drafts_placeholder(count))
    .on_change(move |value, _window, cx| {
        select_state.update(cx, |state, cx| {
            state.load_draft(&value, cx);
            cx.notify();
        });
    });
    let delete_state = state.clone();
    let delete = move |_event: &gpui::ClickEvent, _window: &mut gpui::Window, cx: &mut App| {
        delete_state.update(cx, |state, cx| {
            state.delete_selected_draft(cx);
            cx.notify();
        });
    };

    if inline {
        let delete_label = t("settings:profile.avatar.draw.deleteDraft");
        return div()
            .flex()
            .flex_row()
            .items_center()
            .flex_shrink_0()
            .gap(theme_spacing(0.5))
            .child(div().w(px(INLINE_SELECT_WIDTH)).child(select))
            .when(has_selection, |row| {
                row.child(
                    mutualzz_ui::Tooltip::new(
                        "avatar-draw-delete-draft-tooltip",
                        crate::components::tooltip::props(delete_label),
                    )
                    .child(
                        IconButton::new(
                            "avatar-draw-delete-draft",
                            Icon::new(IconName::Trash),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Danger.into(),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("settings:profile.avatar.draw.deleteDraft"))
                        .on_click(delete),
                    ),
                )
            })
            .into_any_element();
    }

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("settings:profile.avatar.draw.savedDrafts")),
        )
        .child(select)
        .when(has_selection, |column| {
            column.child(
                Button::new(
                    "avatar-draw-delete-draft",
                    t("settings:profile.avatar.draw.deleteDraft"),
                    ButtonProps {
                        color: Color::Danger.into(),
                        variant: Variant::Outlined,
                        size: SizeValue::Size(control_size),
                        ..ButtonProps::default()
                    },
                )
                .on_click(delete),
            )
        })
        .into_any_element()
}
