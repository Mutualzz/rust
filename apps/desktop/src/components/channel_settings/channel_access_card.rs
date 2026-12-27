use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::channel_access::{ChannelAccess, ChannelAccessEntry, revoke_channel_access};
use mutualzz_client::channel_overwrites::{OverwriteTargetKind, make_overwrite_key};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerColor, DividerProps, IconButton, IconButtonProps,
    StyledTypography, Tooltip, divider,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyColor, TypographyLevel, theme_spacing};

use super::ChannelSettingsModal;
use super::permissions::{AddPickerMode, TargetEntry, target_label};
use crate::components::settings::settings_card::settings_card;
use crate::components::user::user_avatar::user_avatar_without_menu;
use crate::components::user_settings::settings_field::{ToggleRowProps, settings_toggle_row_with};
use crate::components::{button, icon_button, tooltip};

const DIVIDER_OPACITY: f32 = 0.25;
const ACCESS_ICON_SIZE: f32 = 18.0;
const ACCESS_ROW_MIN_HEIGHT: f32 = 28.0;

impl ChannelSettingsModal {
    fn access_row(
        &self,
        target: TargetEntry,
        note: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let leading = match target.kind {
            OverwriteTargetKind::Role => Icon::new(IconName::Shield)
                .weight(Weight::Fill)
                .size(px(ACCESS_ICON_SIZE))
                .when_some(target.color, |icon, color| icon.color(color))
                .into_any_element(),
            OverwriteTargetKind::Member => user_avatar_without_menu(
                target.user.as_ref(),
                &self.rest,
                ACCESS_ICON_SIZE,
                false,
                cx,
            )
            .into_any_element(),
        };
        let can_remove = note.is_none() && !self.saving_overwrite;
        let remove_key = target.key.clone();
        let remove_label = t("space:channels.permissions.removeAccess");
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .min_w_0()
            .min_h(px(ACCESS_ROW_MIN_HEIGHT))
            .child(leading)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .typography(TypographyLevel::BodySm)
                    .truncate()
                    .child(target_label(
                        &format!("access-{}", target.key),
                        target.kind,
                        target.label,
                        TypographyLevel::BodySm,
                        cx,
                    )),
            )
            .children(note.map(|note| {
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(note)
            }))
            .when(can_remove, |row| {
                row.child(
                    Tooltip::new(
                        SharedString::from(format!("channel-access-remove-tooltip-{remove_key}")),
                        tooltip::props(remove_label.clone()),
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("channel-access-remove-{remove_key}")),
                            Icon::new(IconName::X),
                            IconButtonProps {
                                color: Color::Danger.into(),
                                size: SizeValue::Size(Size::Sm),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(remove_label)
                        .on_click(cx.listener(
                            move |modal, _event, _window, cx| {
                                let context = modal.access_context(cx);
                                modal.drafts =
                                    revoke_channel_access(&modal.drafts, &remove_key, &context);
                                cx.notify();
                            },
                        )),
                    ),
                )
            })
            .into_any_element()
    }

    fn access_group(
        &self,
        label: String,
        rows: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(label),
            )
            .children(rows)
            .into_any_element()
    }

    pub(super) fn channel_access_card(
        &self,
        access: &ChannelAccess,
        is_category: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, description) = if is_category {
            (
                t("space:channels.permissions.privateCategory"),
                t("space:channels.permissions.privateCategoryHint"),
            )
        } else {
            (
                t("space:channels.permissions.private"),
                t("space:channels.permissions.privateHint"),
            )
        };
        let modal = cx.weak_entity();
        let card = settings_card(cx)
            .gap(theme_spacing(3.0))
            .child(settings_toggle_row_with(
                "channel-access-private",
                ToggleRowProps {
                    title: title.into(),
                    description: Some(description.into()),
                    checked: access.is_private,
                    disabled: self.saving_overwrite,
                    before_switch: None,
                    description_danger: None,
                },
                move |is_private, _window, cx| {
                    let _ = modal.update(cx, |modal, cx| modal.change_private(is_private, cx));
                },
                cx,
            ));
        if !access.is_private {
            return card.into_any_element();
        }

        let owner_id = self.owner_id(cx);
        let mut role_entries: Vec<(i64, &ChannelAccessEntry)> = access
            .entries
            .iter()
            .filter(|entry| entry.kind == OverwriteTargetKind::Role)
            .map(|entry| (self.role_position(&entry.id, cx), entry))
            .collect();
        role_entries.sort_by_key(|(position, _entry)| std::cmp::Reverse(*position));
        let role_rows: Vec<AnyElement> = role_entries
            .into_iter()
            .map(|(_position, entry)| {
                let note = entry
                    .is_administrator
                    .then(|| t("space:roles.permissions.flags.Administrator.label"));
                self.access_row(self.target_entry(&entry.key, cx), note, cx)
            })
            .collect();
        let mut member_rows: Vec<AnyElement> = Vec::new();
        if let Some(owner_id) = owner_id.as_deref() {
            let owner_key = make_overwrite_key(owner_id, OverwriteTargetKind::Member);
            let owner = self.target_entry(&owner_key, cx);
            member_rows.push(self.access_row(owner, Some(t("chat:owner")), cx));
        }
        for entry in &access.entries {
            if entry.kind == OverwriteTargetKind::Member
                && Some(entry.id.as_str()) != owner_id.as_deref()
            {
                member_rows.push(self.access_row(self.target_entry(&entry.key, cx), None, cx));
            }
        }

        let separator = divider(
            DividerProps {
                line_color: DividerColor::Typography(TypographyColor::Muted),
                ..DividerProps::default()
            },
            cx,
        )
        .opacity(DIVIDER_OPACITY);
        let heading = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .font_weight(FontWeight::BOLD)
                    .child(t("space:channels.permissions.whoCanAccess")),
            )
            .child(
                Button::new(
                    "channel-access-add",
                    t("space:channels.permissions.addTargets"),
                    ButtonProps {
                        color: Color::Primary.into(),
                        size: SizeValue::Size(Size::Sm),
                        disabled: self.saving_overwrite,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(|modal, _event, _window, cx| {
                    modal.open_add_picker(AddPickerMode::Access, cx)
                })),
            );
        let roles = (!role_rows.is_empty())
            .then(|| self.access_group(t("space:channels.permissions.roles"), role_rows, cx));
        let members = self.access_group(t("space:channels.permissions.members"), member_rows, cx);
        card.child(separator)
            .child(heading)
            .children(roles)
            .child(members)
            .into_any_element()
    }
}
