use mutualzz_i18n::{t, t_args};
use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, FontWeight, Hsla, Pixels, SharedString, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::channel_access::{
    ChannelAccessContext, channel_access, grant_channel_access, has_overwrite_changes,
    inherited_overwrite_state, is_overwrite_map_synced, set_channel_private, set_overwrite_draft,
};
use mutualzz_client::channel_overwrites::{
    OverwriteDraft, OverwriteState, OverwriteTargetKind, build_overwrite_draft_map,
    channel_permission_groups, dirty_overwrite_keys, draft_for, filter_permission_groups,
    make_overwrite_key, overwrite_state, parse_overwrite_key, remove_draft, sync_overwrite_drafts,
    toggle_overwrite_state,
};
use mutualzz_client::markdown::{MarkdownRole, markdown_plain_text};
use mutualzz_client::permission_groups::{PermissionGroup, PermissionItem};
use mutualzz_client::permissions::{PERMISSION_ADMINISTRATOR, has_permission};
use mutualzz_client::rest_message;
use mutualzz_protocol::{ChannelType, User};
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, Input, InputProps, InputState, InputStateEvent,
    PaperProps, StyledTypography, Tooltip, icon_slot,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, dynamic_elevation, parse_color,
    theme_spacing, with_alpha,
};

use super::{ChannelSettingsModal, overwrite_fingerprint};
use crate::components::paper::{self, paper};
use crate::components::permissions::permission_editor_controls::{
    jump_to_group, permission_bar, permission_editor_controls,
};
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::settings::state::register_draft;
use crate::components::settings::sticky_top::{sticky_column, sticky_top};
use crate::components::settings::types::SettingsDraft;
use crate::components::user::user_avatar::user_avatar_without_menu;
use crate::components::user_settings::settings_field::{
    ActionRowDescription, ActionRowProps, settings_action_row_with, settings_section,
};
use crate::components::{icon_button, toast, tooltip};

const TARGET_COLUMN_WIDTH: f32 = 190.0;
const ADVANCED_CARET_SIZE: f32 = 14.0;
const ROW_RADIUS: f32 = 6.0;
const STATE_BUTTON_SIZE: f32 = 26.0;
const STATE_ICON_SIZE: f32 = 13.0;
const STATE_BORDER: f32 = 2.0;
const STATE_BORDER_IDLE_ALPHA: u8 = 27;
const STATE_BACKGROUND_ALPHA: u8 = 13;
const STATE_ICON_IDLE_ALPHA: u8 = 40;
const ROW_HOVER_ELEVATION: i8 = 4;
const ROW_HOVER_ALPHA: u8 = 60;
const TARGET_SELECTED_ELEVATION: i8 = 6;
const TARGET_SELECTED_ALPHA: u8 = 80;
const PICKER_HOVER_ELEVATION: i8 = 5;
const SHIELD_SIZE: f32 = 13.0;
const TARGET_AVATAR_SIZE: f32 = 16.0;
const HEADER_AVATAR_SIZE: f32 = 20.0;
const HEADER_SHIELD_SIZE: f32 = 16.0;
const PICKER_AVATAR_SIZE: f32 = 18.0;
const DIRTY_DOT_SIZE: f32 = 6.0;

const PICKER_WIDTH_FRACTION: f32 = 0.28;
const PICKER_MAX_WIDTH: f32 = 380.0;
const PICKER_RADIUS: f32 = 10.0;
const PICKER_ELEVATION: i8 = 5;
const PICKER_LIST_MAX_HEIGHT: f32 = 320.0;
const MEMBER_PICKER_PAGE_SIZE: usize = 50;

pub(super) struct TargetEntry {
    pub(super) key: String,
    pub(super) kind: OverwriteTargetKind,
    pub(super) label: String,
    pub(super) color: Option<Hsla>,
    pub(super) user: Option<User>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AddPickerMode {
    Overwrite,
    Access,
}

pub(super) struct AddPicker {
    search: Entity<InputState>,
    mode: AddPickerMode,
}

fn channel_kind(channel_type: ChannelType) -> Option<&'static str> {
    match channel_type {
        ChannelType::Text | ChannelType::Forum => Some("text"),
        ChannelType::Voice => Some("voice"),
        ChannelType::Category => Some("category"),
        _ => None,
    }
}

fn state_button(
    id: SharedString,
    state: OverwriteState,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let color = match state {
        OverwriteState::Allow => theme.colors.success,
        OverwriteState::Deny => theme.colors.danger,
        OverwriteState::Neutral => theme.typography.colors.muted,
    };
    let icon = match state {
        OverwriteState::Allow => IconName::Check,
        OverwriteState::Deny => IconName::X,
        OverwriteState::Neutral => IconName::Minus,
    };
    div()
        .id(id)
        .transition_properties(
            &[
                gpui::TransitionProperty::BorderColor,
                gpui::TransitionProperty::Background,
                gpui::TransitionProperty::TextColor,
            ],
            std::time::Duration::from_millis(120),
            gpui::css_ease,
        )
        .flex()
        .items_center()
        .justify_center()
        .size(px(STATE_BUTTON_SIZE))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .border(px(STATE_BORDER))
        .border_color(if active {
            color
        } else {
            with_alpha(color, STATE_BORDER_IDLE_ALPHA)
        })
        .when(active, |button| {
            button.bg(with_alpha(color, STATE_BACKGROUND_ALPHA))
        })
        .text_color(if active {
            color
        } else {
            with_alpha(color, STATE_ICON_IDLE_ALPHA)
        })
        .hover(move |style| {
            style
                .border_color(color)
                .bg(with_alpha(color, STATE_BACKGROUND_ALPHA))
                .text_color(color)
        })
        .on_click(move |_event, window, cx| on_click(window, cx))
        .child(
            Icon::new(icon)
                .weight(Weight::Bold)
                .size(px(STATE_ICON_SIZE)),
        )
        .into_any_element()
}

impl ChannelSettingsModal {
    pub(super) fn sync_overwrites(&mut self, cx: &mut Context<Self>) {
        let channel = self
            .client_state
            .read(cx)
            .channels
            .get(&self.channel_id)
            .cloned();
        let fingerprint = overwrite_fingerprint(channel.as_ref());
        if fingerprint == self.overwrite_fingerprint {
            return;
        }
        self.overwrite_fingerprint = fingerprint;
        let overwrites = channel
            .and_then(|channel| channel.overwrites)
            .unwrap_or_default();
        let synced = build_overwrite_draft_map(&overwrites);
        self.drafts = sync_overwrite_drafts(&self.drafts, &self.bases, &synced);
        self.bases = synced;
    }

    fn everyone_key(&self) -> String {
        make_overwrite_key(&self.space_id, OverwriteTargetKind::Role)
    }

    pub(super) fn access_context(&self, cx: &App) -> ChannelAccessContext {
        self.client_state
            .read(cx)
            .channel_access_context(&self.channel_id)
            .unwrap_or_else(|| ChannelAccessContext {
                space_id: self.space_id.clone(),
                ..ChannelAccessContext::default()
            })
    }

    pub(super) fn owner_id(&self, cx: &App) -> Option<String> {
        self.client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .and_then(|space| space.owner_id.clone())
    }

    pub(super) fn role_position(&self, role_id: &str, cx: &App) -> i64 {
        self.client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .and_then(|space| space.roles.as_ref())
            .and_then(|roles| roles.iter().find(|role| role.id == role_id))
            .map_or(0, |role| role.position)
    }

    pub(super) fn open_permissions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let overwrites = self
            .channel(cx)
            .and_then(|channel| channel.overwrites.clone())
            .unwrap_or_default();
        self.overwrite_fingerprint = overwrite_fingerprint(self.channel(cx));
        self.bases = build_overwrite_draft_map(&overwrites);
        self.drafts = self.bases.clone();
        self.selected_key = self.everyone_key();
        self.show_advanced_permissions = false;
        self.permission_search
            .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        cx.notify();
    }

    fn known_members(&self, cx: &App) -> Vec<(String, String, User)> {
        self.client_state
            .read(cx)
            .known_space_member_users(&self.space_id)
            .into_iter()
            .map(|(user, nickname)| {
                (
                    user.id.clone(),
                    nickname
                        .map(str::to_owned)
                        .unwrap_or_else(|| user.display_name().to_owned()),
                    user.clone(),
                )
            })
            .collect()
    }

    pub(super) fn target_entry(&self, key: &str, cx: &App) -> TargetEntry {
        let state = self.client_state.read(cx);
        let (id, kind) = parse_overwrite_key(key);
        match kind {
            OverwriteTargetKind::Role => {
                let role = state
                    .spaces
                    .iter()
                    .find(|space| space.id == self.space_id)
                    .and_then(|space| space.roles.as_ref())
                    .and_then(|roles| roles.iter().find(|role| role.id == id));
                TargetEntry {
                    key: key.to_owned(),
                    kind,
                    label: role.map_or_else(|| id.clone(), |role| role.name.clone()),
                    color: role
                        .and_then(|role| role.color.as_deref())
                        .and_then(parse_color),
                    user: None,
                }
            }
            OverwriteTargetKind::Member => {
                let (label, user) = self
                    .known_members(cx)
                    .into_iter()
                    .find(|(user_id, _name, _user)| *user_id == id)
                    .map(|(_user_id, name, user)| (name, user))
                    .or_else(|| {
                        state
                            .users
                            .get(&id)
                            .map(|user| (user.display_name().to_owned(), user.clone()))
                    })
                    .unzip();
                TargetEntry {
                    key: key.to_owned(),
                    kind,
                    label: label.unwrap_or(id),
                    color: None,
                    user,
                }
            }
        }
    }

    fn target_entries(&self, cx: &App) -> Vec<TargetEntry> {
        let everyone_key = self.everyone_key();
        std::iter::once(&everyone_key)
            .chain(
                self.drafts
                    .iter()
                    .map(|(key, _draft)| key)
                    .filter(|key| **key != everyone_key),
            )
            .map(|key| self.target_entry(key, cx))
            .collect()
    }

    fn pick_target(&mut self, id: &str, kind: OverwriteTargetKind, cx: &mut Context<Self>) {
        let Some(picker) = self.add_picker.take() else {
            return;
        };
        let key = make_overwrite_key(id, kind);
        match picker.mode {
            AddPickerMode::Overwrite => {
                if draft_for(&self.drafts, &key).is_none() {
                    set_overwrite_draft(
                        &mut self.drafts,
                        &key,
                        OverwriteDraft::default(),
                        &self.space_id,
                    );
                }
                self.selected_key = key;
            }
            AddPickerMode::Access => self.drafts = grant_channel_access(&self.drafts, &key),
        }
        cx.notify();
    }

    pub(super) fn change_private(&mut self, is_private: bool, cx: &mut Context<Self>) {
        let context = self.access_context(cx);
        let mut next = set_channel_private(&self.drafts, is_private, &context);
        let state = self.client_state.read(cx);
        if is_private && let Some(user_id) = state.current_user.as_ref().map(|user| &user.id) {
            let role_ids = state
                .own_space_member(&self.space_id)
                .map(|member| member.role_ids())
                .unwrap_or_default();
            let is_always_allowed = state.owns_space(&self.space_id)
                || has_permission(
                    state.own_space_permissions(&self.space_id),
                    PERMISSION_ADMINISTRATOR,
                );
            if !is_always_allowed
                && !channel_access(&next, &context).includes_member(user_id, &role_ids)
            {
                next = grant_channel_access(
                    &next,
                    &make_overwrite_key(user_id, OverwriteTargetKind::Member),
                );
            }
        }
        self.drafts = next;
        cx.notify();
    }

    fn reset_overwrites(&mut self, cx: &mut Context<Self>) {
        self.drafts = self.bases.clone();
        cx.notify();
    }

    fn save_overwrites(&mut self, cx: &mut Context<Self>) {
        if self.saving_overwrite || !has_overwrite_changes(&self.drafts, &self.bases) {
            return;
        }
        self.saving_overwrite = true;
        cx.notify();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let drafts = self.drafts.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.replace_channel_overwrites(&channel_id, &drafts).await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.saving_overwrite = false;
                match result {
                    Ok(channel) => {
                        modal.client_state.update(cx, |state, cx| {
                            state.upsert_channel(channel);
                            cx.notify();
                        });
                        modal.sync_overwrites(cx);
                    }
                    Err(error) => toast::show_error(rest_message(&error), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn open_add_picker(&mut self, mode: AddPickerMode, cx: &mut Context<Self>) {
        let search =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("space:channels.searchTargets")));
        let space_id = self.space_id.clone();
        let client_state = self.client_state.clone();
        self._subscriptions.push(cx.subscribe(
            &search,
            move |_modal, input, _event: &InputStateEvent, cx| {
                let query = input.read(cx).text().to_owned();
                crate::stores::member_search::search(&client_state, &space_id, &query, cx);
                cx.notify();
            },
        ));
        crate::stores::member_search::request_some(
            &self.client_state,
            &self.space_id,
            MEMBER_PICKER_PAGE_SIZE,
            cx,
        );
        self.add_picker = Some(AddPicker { search, mode });
        cx.notify();
    }

    fn target_item(
        &self,
        entry: TargetEntry,
        selected: bool,
        dirty: bool,
        can_remove: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let surface = theme.colors.surface.solid();
        let selected_background = with_alpha(
            dynamic_elevation(surface, TARGET_SELECTED_ELEVATION),
            TARGET_SELECTED_ALPHA,
        );
        let hover_background = if selected {
            selected_background
        } else {
            with_alpha(
                dynamic_elevation(surface, ROW_HOVER_ELEVATION),
                ROW_HOVER_ALPHA,
            )
        };
        let select_key = entry.key.clone();
        let remove_key = entry.key.clone();
        let leading = match entry.kind {
            OverwriteTargetKind::Role => Icon::new(IconName::Shield)
                .weight(Weight::Fill)
                .size(px(SHIELD_SIZE))
                .when_some(entry.color, |icon, color| icon.color(color))
                .into_any_element(),
            OverwriteTargetKind::Member => user_avatar_without_menu(
                entry.user.as_ref(),
                &self.rest,
                TARGET_AVATAR_SIZE,
                false,
                cx,
            )
            .into_any_element(),
        };
        div()
            .id(SharedString::from(format!(
                "overwrite-target-{}",
                entry.key
            )))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(1.5))
            .px(theme_spacing(1.5))
            .py(theme_spacing(1.25))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .when(selected, |row| row.bg(selected_background))
            .hover(move |style| style.bg(hover_background))
            .on_click(cx.listener(move |modal, _event, window, cx| {
                modal.selected_key = select_key.clone();
                modal
                    .permission_search
                    .update(cx, |input, cx| input.set_content(String::new(), window, cx));
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .gap(theme_spacing(1.5))
                    .child(leading)
                    .child(div().typography(TypographyLevel::BodySm).truncate().child(
                        target_label(
                            &entry.key,
                            entry.kind,
                            entry.label,
                            TypographyLevel::BodySm,
                            cx,
                        ),
                    ))
                    .when(dirty, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .size(px(DIRTY_DOT_SIZE))
                                .rounded_full()
                                .bg(theme.colors.warning),
                        )
                    }),
            )
            .children(can_remove.then(|| {
                IconButton::new(
                    SharedString::from(format!("overwrite-remove-{}", entry.key)),
                    Icon::new(IconName::Trash).weight(Weight::Fill),
                    IconButtonProps {
                        variant: Variant::Plain,
                        color: Color::Danger.into(),
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(cx.listener(move |modal, _event, _window, cx| {
                    cx.stop_propagation();
                    remove_draft(&mut modal.drafts, &remove_key);
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    fn permission_row(
        &self,
        key: &str,
        draft: OverwriteDraft,
        inherited: OverwriteState,
        item: &'static PermissionItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.typography.colors.muted;
        let current = overwrite_state(&draft, item.bit);
        let inherited_hint = match inherited {
            _ if current != OverwriteState::Neutral => None,
            OverwriteState::Allow => Some((
                t("space:channels.permissions.inheritedAllow"),
                theme.colors.success,
            )),
            OverwriteState::Deny => Some((
                t("space:channels.permissions.inheritedDeny"),
                theme.colors.danger,
            )),
            OverwriteState::Neutral => None,
        };
        let buttons: Vec<AnyElement> = [
            OverwriteState::Allow,
            OverwriteState::Neutral,
            OverwriteState::Deny,
        ]
        .into_iter()
        .map(|state| {
            let modal = cx.weak_entity();
            let key = key.to_owned();
            state_button(
                SharedString::from(format!("overwrite-{}-{}-{state:?}", key, item.flag)),
                state,
                current == state,
                move |_window, cx| {
                    let key = key.clone();
                    let _ = modal.update(cx, |modal, cx| {
                        let draft = draft_for(&modal.drafts, &key).copied().unwrap_or_default();
                        set_overwrite_draft(
                            &mut modal.drafts,
                            &key,
                            toggle_overwrite_state(&draft, item.bit, state),
                            &modal.space_id,
                        );
                        cx.notify();
                    });
                },
                cx,
            )
        })
        .collect();
        div()
            .id(SharedString::from(format!("overwrite-row-{}", item.flag)))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .child(item.label),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(item.description),
                    )
                    .children(inherited_hint.map(|(hint, color)| {
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(color)
                            .child(hint)
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .children(buttons),
            )
            .into_any_element()
    }

    fn jump_to_permission_group(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.permission_search
            .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        self.permission_group_jump = Some(jump_to_group(
            self.settings.read(cx).scroll().clone(),
            self.permission_group_bounds.clone(),
            index,
            cx,
        ));
        cx.notify();
    }

    fn permission_sections(
        &mut self,
        key: &str,
        draft: OverwriteDraft,
        context: &ChannelAccessContext,
        groups: Vec<&'static PermissionGroup>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let search = self.permission_search.read(cx).text().to_owned();
        let visible = filter_permission_groups(&groups, &search);
        let nothing_found = visible.is_empty();
        let sections: Vec<AnyElement> = visible
            .into_iter()
            .map(|(group, items)| {
                let rows = items
                    .into_iter()
                    .map(|item| {
                        let inherited = inherited_overwrite_state(
                            context.parent_drafts.as_ref(),
                            key,
                            item.bit,
                        );
                        self.permission_row(key, draft, inherited, item, cx)
                    })
                    .collect();
                settings_section(group.title, rows, cx).into_any_element()
            })
            .collect();
        let group_ids: Vec<&'static str> = groups.iter().map(|group| group.id).collect();
        let jump = cx.weak_entity();
        let bar = permission_bar(cx)
            .child(permission_editor_controls(
                "channel-permission-search",
                &self.permission_search,
                &groups,
                move |group_id, window, cx| {
                    let Some(index) = group_ids.iter().position(|id| *id == group_id) else {
                        return;
                    };
                    let _ = jump.update(cx, |modal, cx| {
                        modal.jump_to_permission_group(index, window, cx)
                    });
                },
            ))
            .into_any_element();
        let bounds_cell = self.permission_group_bounds.clone();
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, _window, _cx| {
                *bounds_cell.borrow_mut() = children;
            })
            .when(nothing_found, |column| {
                column.child(
                    div()
                        .text_color(muted)
                        .text_center()
                        .py(theme_spacing(4.0))
                        .child(t("space:roles.permissions.emptySearch")),
                )
            })
            .children(sections)
            .into_any_element();
        let scroll = self.settings.read(cx).scroll().clone();
        sticky_top(
            "channel-permission-bar",
            &scroll,
            theme_spacing(2.5),
            bar,
            content,
            window,
            cx,
        )
    }

    fn category_sync_card(&self, category_name: &str, cx: &mut Context<Self>) -> AnyElement {
        let category = markdown_plain_text(category_name, MarkdownRole::Label);
        let arguments: [(&str, &dyn std::fmt::Display); 1] = [("category", &category)];
        if is_overwrite_map_synced(&self.drafts) {
            return settings_card(cx)
                .children(card_heading(
                    Some(t_args("space:channels.permissions.synced", &arguments).into()),
                    Some(t("space:channels.permissions.syncedHint").into()),
                    cx,
                ))
                .into_any_element();
        }
        let modal = cx.weak_entity();
        settings_card(cx)
            .child(settings_action_row_with(
                ActionRowProps {
                    id: "channel-permissions-sync".into(),
                    title: t_args("space:channels.permissions.notSynced", &arguments).into(),
                    description: Some(ActionRowDescription::Text(
                        t("space:channels.permissions.notSyncedHint").into(),
                    )),
                    action_label: t("space:channels.permissions.sync").into(),
                    action_color: Some(Color::Primary),
                    action_disabled: self.saving_overwrite,
                },
                move |_window, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.drafts.clear();
                        cx.notify();
                    });
                },
                cx,
            ))
            .into_any_element()
    }

    fn selected_target_header(&self, entry: &TargetEntry, cx: &mut Context<Self>) -> AnyElement {
        let leading = match entry.kind {
            OverwriteTargetKind::Role => icon_slot(
                HEADER_SHIELD_SIZE,
                Icon::new(IconName::Shield).weight(Weight::Fill),
            )
            .when_some(entry.color, |slot, color| slot.text_color(color))
            .into_any_element(),
            OverwriteTargetKind::Member => user_avatar_without_menu(
                entry.user.as_ref(),
                &self.rest,
                HEADER_AVATAR_SIZE,
                false,
                cx,
            )
            .into_any_element(),
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .child(leading)
            .child(
                div()
                    .typography(TypographyLevel::TitleSm)
                    .font_weight(FontWeight::BOLD)
                    .child(target_label(
                        &format!("selected-{}", entry.key),
                        entry.kind,
                        entry.label.clone(),
                        TypographyLevel::TitleSm,
                        cx,
                    )),
            )
            .into_any_element()
    }

    fn target_column(
        &self,
        entries: Vec<TargetEntry>,
        active_key: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let everyone_key = self.everyone_key();
        let dirty_keys = dirty_overwrite_keys(&self.drafts, &self.bases);
        let target_items: Vec<AnyElement> = entries
            .into_iter()
            .map(|entry| {
                let selected = entry.key == active_key;
                let dirty = dirty_keys.contains(&entry.key);
                let can_remove = entry.key != everyone_key;
                self.target_item(entry, selected, dirty, can_remove, cx)
            })
            .collect();
        let add_label = t("space:channels.permissions.addOverwrite");
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(t("space:channels.overwrites")),
                    )
                    .child(
                        Tooltip::new(
                            "channel-overwrite-add-tooltip",
                            tooltip::props(add_label.clone()),
                        )
                        .child(
                            IconButton::new(
                                "channel-overwrite-add",
                                Icon::new(IconName::Plus),
                                IconButtonProps {
                                    variant: Variant::Plain,
                                    size: SizeValue::Size(Size::Sm),
                                    ..icon_button::default_props(cx)
                                },
                            )
                            .aria_label(add_label)
                            .on_click(cx.listener(
                                |modal, _event, _window, cx| {
                                    modal.open_add_picker(AddPickerMode::Overwrite, cx)
                                },
                            )),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .children(target_items),
            )
            .into_any_element()
    }

    fn advanced_permissions(
        &mut self,
        context: &ChannelAccessContext,
        channel_type: ChannelType,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entries = self.target_entries(cx);
        let active_index = entries
            .iter()
            .position(|entry| entry.key == self.selected_key)
            .unwrap_or_default();
        let active_key = entries[active_index].key.clone();
        let active_draft = draft_for(&self.drafts, &active_key)
            .copied()
            .unwrap_or_default();
        let header = self.selected_target_header(&entries[active_index], cx);
        let targets = self.target_column(entries, &active_key, cx);
        let scroll = self.settings.read(cx).scroll().clone();
        let targets = sticky_column("channel-overwrite-targets", &scroll, targets, window, cx);
        let groups = channel_permission_groups(channel_kind(channel_type).unwrap_or("text"));
        let sections =
            self.permission_sections(&active_key, active_draft, context, groups, window, cx);
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(3.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w(px(TARGET_COLUMN_WIDTH))
                    .child(targets),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(theme_spacing(2.5))
                    .child(header)
                    .child(sections),
            )
            .into_any_element()
    }

    fn advanced_toggle(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_open = self.show_advanced_permissions;
        div()
            .id("channel-permissions-advanced")
            .role(gpui::Role::Button)
            .aria_expanded(is_open)
            .flex()
            .flex_row()
            .self_start()
            .items_center()
            .gap(theme_spacing(1.0))
            .cursor_pointer()
            .on_click(cx.listener(|modal, _event, _window, cx| {
                modal.show_advanced_permissions = !modal.show_advanced_permissions;
                cx.notify();
            }))
            .child(
                div()
                    .typography(TypographyLevel::TitleSm)
                    .font_weight(FontWeight::BOLD)
                    .child(t("space:channels.permissions.advanced")),
            )
            .child(icon_slot(
                ADVANCED_CARET_SIZE,
                Icon::new(if is_open {
                    IconName::CaretDown
                } else {
                    IconName::CaretRight
                })
                .weight(Weight::Bold),
            ))
            .into_any_element()
    }

    pub(super) fn permissions_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let channel_type = self
            .channel(cx)
            .map_or(ChannelType::Text, |channel| channel.channel_type);
        let is_category = channel_type == ChannelType::Category;
        let category_name = if is_category {
            None
        } else {
            let state = self.client_state.read(cx);
            state
                .channels
                .get(&self.channel_id)
                .and_then(|channel| channel.parent_id.as_ref())
                .and_then(|parent_id| state.channels.get(parent_id))
                .map(|parent| parent.name.clone().unwrap_or_default())
        };
        let context = self.access_context(cx);
        let access = channel_access(&self.drafts, &context);
        if has_overwrite_changes(&self.drafts, &self.bases) {
            let reset = cx.weak_entity();
            let save = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving: self.saving_overwrite,
                    can_save: true,
                    on_save: Rc::new(move |_window, cx| {
                        let _ = save.update(cx, |modal, cx| modal.save_overwrites(cx));
                    }),
                    on_reset: Rc::new(move |_window, cx| {
                        let _ = reset.update(cx, |modal, cx| modal.reset_overwrites(cx));
                    }),
                },
                cx,
            );
        }
        let sync_card = category_name.map(|name| self.category_sync_card(&name, cx));
        let access_card = self.channel_access_card(&access, is_category, cx);
        let toggle = self.advanced_toggle(cx);
        let advanced = self
            .show_advanced_permissions
            .then(|| self.advanced_permissions(&context, channel_type, window, cx));
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .pt(theme_spacing(1.0))
            .children(sync_card)
            .child(access_card)
            .child(toggle)
            .children(advanced)
            .into_any_element()
    }

    pub(super) fn add_overwrite_picker(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let AddPicker { search, mode } = self.add_picker.as_ref()?;
        let (search, mode) = (search.clone(), *mode);
        let theme = cx.theme().clone();
        let muted = theme.typography.colors.muted;
        let hover = with_alpha(
            dynamic_elevation(theme.colors.surface.solid(), PICKER_HOVER_ELEVATION),
            ROW_HOVER_ALPHA,
        );
        let query = search.read(cx).text().to_lowercase();
        let existing: HashSet<String> = match mode {
            AddPickerMode::Overwrite => self
                .drafts
                .iter()
                .map(|(key, _draft)| key.clone())
                .collect(),
            AddPickerMode::Access => channel_access(&self.drafts, &self.access_context(cx))
                .entries
                .into_iter()
                .map(|entry| entry.key)
                .chain(
                    self.owner_id(cx)
                        .map(|owner_id| make_overwrite_key(&owner_id, OverwriteTargetKind::Member)),
                )
                .collect(),
        };
        let roles: Vec<(String, String, Option<Hsla>)> = {
            let state = self.client_state.read(cx);
            let mut roles: Vec<&mutualzz_protocol::Role> = state
                .spaces
                .iter()
                .find(|space| space.id == self.space_id)
                .and_then(|space| space.roles.as_ref())
                .map(|roles| {
                    roles
                        .iter()
                        .filter(|role| role.id != self.space_id)
                        .collect()
                })
                .unwrap_or_default();
            roles.sort_by_key(|role| role.position);
            roles
                .into_iter()
                .filter(|role| !existing.contains(&format!("r:{}", role.id)))
                .filter(|role| {
                    query.is_empty()
                        || mutualzz_client::role_name_plain(&role.name)
                            .to_lowercase()
                            .contains(&query)
                })
                .map(|role| {
                    (
                        role.id.clone(),
                        role.name.clone(),
                        role.color.as_deref().and_then(parse_color),
                    )
                })
                .collect()
        };
        let members: Vec<(String, String, User)> = self
            .known_members(cx)
            .into_iter()
            .filter(|(user_id, _name, _user)| !existing.contains(&format!("u:{user_id}")))
            .filter(|(_user_id, name, user)| {
                query.is_empty()
                    || name.to_lowercase().contains(&query)
                    || user.username.to_lowercase().contains(&query)
            })
            .collect();
        let has_roles = !roles.is_empty();
        let has_members = !members.is_empty();
        let pick_row = |id: SharedString| {
            div()
                .id(id)
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .px(theme_spacing(1.5))
                .py(theme_spacing(1.25))
                .rounded(px(ROW_RADIUS))
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        if has_roles {
            rows.push(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .px(theme_spacing(1.0))
                    .child(t("space:channels.permissions.roles"))
                    .into_any_element(),
            );
            for (role_id, name, color) in roles {
                let add_id = role_id.clone();
                rows.push(
                    pick_row(SharedString::from(format!("overwrite-pick-role-{role_id}")))
                        .on_click(cx.listener(move |modal, _event, _window, cx| {
                            modal.pick_target(&add_id, OverwriteTargetKind::Role, cx)
                        }))
                        .child(
                            Icon::new(IconName::Shield)
                                .weight(Weight::Fill)
                                .size(px(SHIELD_SIZE))
                                .when_some(color, |icon, color| icon.color(color)),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .child(target_label(
                                    &format!("pick-{role_id}"),
                                    OverwriteTargetKind::Role,
                                    name,
                                    TypographyLevel::BodySm,
                                    cx,
                                )),
                        )
                        .into_any_element(),
                );
            }
        }
        if has_members {
            rows.push(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .px(theme_spacing(1.0))
                    .when(has_roles, |label| label.mt(theme_spacing(1.0)))
                    .child(t("space:channels.permissions.members"))
                    .into_any_element(),
            );
            for (user_id, name, user) in members {
                let add_id = user_id.clone();
                rows.push(
                    pick_row(SharedString::from(format!(
                        "overwrite-pick-member-{user_id}"
                    )))
                    .on_click(cx.listener(move |modal, _event, _window, cx| {
                        modal.pick_target(&add_id, OverwriteTargetKind::Member, cx)
                    }))
                    .child(user_avatar_without_menu(
                        Some(&user),
                        &self.rest,
                        PICKER_AVATAR_SIZE,
                        false,
                        cx,
                    ))
                    .child(div().typography(TypographyLevel::BodySm).child(name))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(user.username.clone()),
                    )
                    .into_any_element(),
                );
            }
        }
        if !has_roles && !has_members {
            rows.push(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .text_center()
                    .py(theme_spacing(2.0))
                    .child(t("space:channels.permissions.noResults"))
                    .into_any_element(),
            );
        }
        let width =
            (f32::from(window.viewport_size().width) * PICKER_WIDTH_FRACTION).min(PICKER_MAX_WIDTH);
        let card = paper(
            PaperProps {
                elevation: PICKER_ELEVATION,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(2.5))
        .p(theme_spacing(4.0))
        .w(px(width))
        .rounded(px(PICKER_RADIUS))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(div().typography(TypographyLevel::H5).child(match mode {
                    AddPickerMode::Overwrite => t("space:channels.permissions.addOverwrite"),
                    AddPickerMode::Access => t("space:channels.permissions.addTargets"),
                }))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("space:channels.permissions.selectTargetHint")),
                ),
        )
        .child(Input::new(
            "channel-overwrite-picker-search",
            &search,
            InputProps {
                full_width: true,
                ..InputProps::default()
            },
        ))
        .child(
            div()
                .id("channel-overwrite-picker-list")
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .max_h(px(PICKER_LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .children(rows),
        );
        let close = cx.weak_entity();
        Some(
            mutualzz_ui::Modal::new(
                SharedString::from("add-channel-overwrite"),
                Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |modal, cx| {
                        modal.add_picker = None;
                        cx.notify();
                    });
                }),
                card,
            )
            .show_close_button(false)
            .into_any_element(),
        )
    }
}

pub(super) fn target_label(
    key: &str,
    kind: OverwriteTargetKind,
    label: String,
    level: TypographyLevel,
    cx: &App,
) -> AnyElement {
    if kind != OverwriteTargetKind::Role {
        return label.into_any_element();
    }
    crate::components::role::role_name::RoleName::new(
        format!("overwrite-role-name-{key}"),
        label,
        mutualzz_ui::ActiveTheme::theme(cx)
            .typography
            .colors
            .primary,
    )
    .level(level)
    .into_any_element()
}
