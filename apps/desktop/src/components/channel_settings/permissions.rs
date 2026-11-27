use mutualzz_i18n::t;
use std::collections::HashSet;
use std::rc::Rc;

use gpui::{AnyElement, App, Context, FontWeight, Hsla, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::channel_overwrites::{
    OverwriteDraft, OverwriteState, OverwriteTargetKind, build_overwrite_draft_map,
    channel_permission_groups, dirty_overwrite_keys, draft_for, filter_permission_groups,
    make_overwrite_key, overwrite_state, parse_overwrite_key, remove_draft, set_draft,
    sync_overwrite_drafts, toggle_overwrite_state,
};
use mutualzz_protocol::{ChannelType, User};
use mutualzz_ui::{
    ActiveTheme, DividerProps, IconButton, IconButtonProps, Input, InputProps, InputState,
    InputStateEvent, PaperProps, Select, SelectOption, SelectProps, StyledTypography, icon_slot,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, dynamic_elevation, parse_color,
    theme_spacing, with_alpha,
};

use super::{ChannelSettingsModal, overwrite_fingerprint, unsaved_changes_bar};
use crate::components::icon_button;
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar_without_menu;

const TARGET_COLUMN_WIDTH: f32 = 160.0;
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
const EMPTY_SHIELD_SIZE: f32 = 40.0;
const DIRTY_DOT_SIZE: f32 = 6.0;
const ITEM_DIVIDER_OPACITY: f32 = 0.15;
const GROUP_DIVIDER_OPACITY: f32 = 0.35;
const GROUP_DIVIDER_MARGIN: f32 = 4.0;
const CONTROLS_GAP: f32 = 10.0;
const PICKER_WIDTH_FRACTION: f32 = 0.28;
const PICKER_MAX_WIDTH: f32 = 380.0;
const PICKER_RADIUS: f32 = 10.0;
const PICKER_ELEVATION: i8 = 5;
const PICKER_LIST_MAX_HEIGHT: f32 = 320.0;
const MEMBER_PICKER_PAGE_SIZE: usize = 50;
const GROUP_SCROLL_OFFSET: usize = 2;

struct TargetEntry {
    key: String,
    kind: OverwriteTargetKind,
    label: String,
    color: Option<Hsla>,
    user: Option<User>,
}

fn channel_kind(channel_type: ChannelType) -> Option<&'static str> {
    match channel_type {
        ChannelType::Text => Some("text"),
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
        self.bases = synced.clone();
        let keep = self
            .selected_key
            .as_ref()
            .is_some_and(|key| draft_for(&synced, key).is_some());
        if !keep {
            self.selected_key = synced.first().map(|(key, _draft)| key.clone());
        }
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

    fn target_entries(&self, cx: &App) -> Vec<TargetEntry> {
        let state = self.client_state.read(cx);
        let space = state.spaces.iter().find(|space| space.id == self.space_id);
        let members = self.known_members(cx);
        self.drafts
            .iter()
            .map(|(key, _draft)| {
                let (id, kind) = parse_overwrite_key(key);
                match kind {
                    OverwriteTargetKind::Role => {
                        let role = space
                            .and_then(|space| space.roles.as_ref())
                            .and_then(|roles| roles.iter().find(|role| role.id == id));
                        TargetEntry {
                            key: key.clone(),
                            kind,
                            label: role
                                .map(|role| role.name.clone())
                                .unwrap_or_else(|| id.clone()),
                            color: role
                                .and_then(|role| role.color.as_deref())
                                .and_then(parse_color),
                            user: None,
                        }
                    }
                    OverwriteTargetKind::Member => {
                        let member = members
                            .iter()
                            .find(|(user_id, _name, _user)| *user_id == id);
                        TargetEntry {
                            key: key.clone(),
                            kind,
                            label: member
                                .map(|(_id, name, _user)| name.clone())
                                .unwrap_or_else(|| id.clone()),
                            color: None,
                            user: member.map(|(_id, _name, user)| user.clone()),
                        }
                    }
                }
            })
            .collect()
    }

    fn add_overwrite(&mut self, id: &str, kind: OverwriteTargetKind, cx: &mut Context<Self>) {
        let key = make_overwrite_key(id, kind);
        if draft_for(&self.drafts, &key).is_none() {
            set_draft(&mut self.drafts, &key, OverwriteDraft::default());
        }
        self.selected_key = Some(key);
        self.add_picker_search = None;
        cx.notify();
    }

    fn reset_selected_overwrite(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.selected_key.clone() else {
            return;
        };
        let base = draft_for(&self.bases, &key).copied().unwrap_or_default();
        set_draft(&mut self.drafts, &key, base);
        cx.notify();
    }

    fn save_selected_overwrite(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.selected_key.clone() else {
            return;
        };
        let Some(draft) = draft_for(&self.drafts, &key).copied() else {
            return;
        };
        if self.saving_overwrite {
            return;
        }
        self.saving_overwrite = true;
        cx.notify();
        let (target_id, kind) = parse_overwrite_key(&key);
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.put_channel_overwrite(
                &channel_id,
                &target_id,
                kind.query_value(),
                draft.allow,
                draft.deny,
            )
            .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.saving_overwrite = false;
                if let Ok(channel) = result {
                    modal.client_state.update(cx, |state, cx| {
                        state.upsert_channel(channel);
                        cx.notify();
                    });
                    set_draft(&mut modal.bases, &key, draft);
                    modal.overwrite_fingerprint = overwrite_fingerprint(modal.channel(cx));
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete_overwrite(&mut self, key: String, cx: &mut Context<Self>) {
        let saved = draft_for(&self.bases, &key).is_some();
        let (target_id, kind) = parse_overwrite_key(&key);
        let finish = move |modal: &mut ChannelSettingsModal,
                           cx: &mut Context<ChannelSettingsModal>| {
            remove_draft(&mut modal.drafts, &key);
            remove_draft(&mut modal.bases, &key);
            if modal.selected_key.as_deref() == Some(key.as_str()) {
                modal.selected_key = modal.drafts.first().map(|(key, _draft)| key.clone());
            }
            modal.overwrite_fingerprint = overwrite_fingerprint(modal.channel(cx));
            cx.notify();
        };
        if !saved {
            finish(self, cx);
            return;
        }
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.delete_channel_overwrite(&channel_id, &target_id, kind.query_value())
                .await
        });
        cx.spawn(async move |modal, cx| {
            let Ok(channel) = request.await else {
                return;
            };
            let _ = modal.update(cx, |modal, cx| {
                modal.client_state.update(cx, |state, cx| {
                    state.upsert_channel(channel);
                    cx.notify();
                });
                finish(modal, cx);
            });
        })
        .detach();
    }

    fn open_add_picker(&mut self, cx: &mut Context<Self>) {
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
        self.add_picker_search = Some(search);
        cx.notify();
    }

    fn target_item(
        &self,
        entry: TargetEntry,
        selected: bool,
        dirty: bool,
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
            .on_click(cx.listener(move |modal, _event, _window, cx| {
                modal.selected_key = Some(select_key.clone());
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
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .truncate()
                            .child(entry.label),
                    )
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
            .child(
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
                    modal.delete_overwrite(remove_key.clone(), cx);
                })),
            )
            .into_any_element()
    }

    fn permission_row(
        &self,
        key: &str,
        draft: OverwriteDraft,
        item: &'static mutualzz_client::permission_groups::PermissionItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let hover = with_alpha(
            dynamic_elevation(theme.colors.surface.solid(), ROW_HOVER_ELEVATION),
            ROW_HOVER_ALPHA,
        );
        let current = overwrite_state(&draft, item.bit);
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
                        if let Some(draft) = draft_for(&modal.drafts, &key).copied() {
                            set_draft(
                                &mut modal.drafts,
                                &key,
                                toggle_overwrite_state(&draft, item.bit, state),
                            );
                            cx.notify();
                        }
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
            .px(theme_spacing(2.0))
            .py(theme_spacing(1.25))
            .rounded(px(ROW_RADIUS))
            .hover(move |style| style.bg(hover))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(theme_spacing(0.25))
                    .child(
                        div()
                            .typography(TypographyLevel::LabelSm)
                            .font_weight(FontWeight::BOLD)
                            .child(item.label),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(theme.typography.colors.muted)
                            .child(item.description),
                    ),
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

    pub(super) fn permissions_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let muted = theme.typography.colors.muted;
        let dirty_keys = dirty_overwrite_keys(&self.drafts, &self.bases);
        let entries = self.target_entries(cx);
        let selected_entry_index = self
            .selected_key
            .as_ref()
            .and_then(|key| entries.iter().position(|entry| &entry.key == key));
        let selected_header = selected_entry_index.map(|index| {
            let entry = &entries[index];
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
                        .typography(TypographyLevel::LabelSm)
                        .font_family(MONOSPACE_FONT)
                        .font_weight(FontWeight::BOLD)
                        .child(entry.label.clone()),
                )
                .into_any_element()
        });
        let target_items: Vec<AnyElement> = entries
            .into_iter()
            .map(|entry| {
                let selected = self.selected_key.as_deref() == Some(entry.key.as_str());
                let dirty = dirty_keys.contains(&entry.key);
                self.target_item(entry, selected, dirty, cx)
            })
            .collect();
        let is_empty = target_items.is_empty();
        let kind = self
            .channel(cx)
            .and_then(|channel| channel_kind(channel.channel_type))
            .unwrap_or("text");
        let groups = channel_permission_groups(kind);
        let search = self.permission_search.read(cx).text().to_owned();
        let visible_groups = filter_permission_groups(&groups, &search);
        let selected_draft = self
            .selected_key
            .as_ref()
            .and_then(|key| draft_for(&self.drafts, key).copied());
        let is_selected_dirty = self
            .selected_key
            .as_ref()
            .is_some_and(|key| dirty_keys.contains(key));
        let mut content: Vec<AnyElement> = Vec::new();
        match (self.selected_key.clone(), selected_draft) {
            (Some(key), Some(draft)) => {
                content.push(selected_header.unwrap_or_else(|| div().into_any_element()));
                let category_options: Vec<SelectOption> = groups
                    .iter()
                    .map(|group| SelectOption {
                        value: group.id.into(),
                        label: group.title.into(),
                        variant: None,
                        content: None,
                    })
                    .collect();
                let jump = cx.weak_entity();
                let group_ids: Vec<&'static str> = groups.iter().map(|group| group.id).collect();
                content.push(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(CONTROLS_GAP))
                        .child(
                            div()
                                .flex_1()
                                .on_key_down({
                                    let search = self.permission_search.clone();
                                    move |event: &gpui::KeyDownEvent, window, cx| {
                                        if event.keystroke.key == "escape" {
                                            search.update(cx, |input, cx| input.clear(window, cx));
                                        }
                                    }
                                })
                                .child(
                                    Input::new(
                                        "channel-permission-search",
                                        &self.permission_search,
                                        InputProps {
                                            full_width: true,
                                            ..InputProps::default()
                                        },
                                    )
                                    .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                                ),
                        )
                        .when(groups.len() > 1, |row| {
                            row.child(
                                Select::new(
                                    "channel-permission-jump",
                                    SelectProps {
                                        size: SizeValue::Size(Size::Sm),
                                        ..SelectProps::default()
                                    },
                                    category_options,
                                    None,
                                )
                                .placeholder(t("space:roles.permissions.jumpToCategory"))
                                .on_change(
                                    move |value, window, cx| {
                                        let Some(index) =
                                            group_ids.iter().position(|id| *id == value.as_ref())
                                        else {
                                            return;
                                        };
                                        let _ = jump.update(cx, |modal, cx| {
                                            modal.permission_search.update(cx, |input, cx| {
                                                input.set_content(String::new(), window, cx)
                                            });
                                            modal.permission_group_jump = Some(
                                                crate::components::smooth_scroll::smooth_scroll_into_view(
                                                    modal.permissions_scroll.clone(),
                                                    move |handle| {
                                                        handle.bounds_for_item(GROUP_SCROLL_OFFSET + index)
                                                    },
                                                    cx,
                                                ),
                                            );
                                            cx.notify();
                                        });
                                    },
                                ),
                            )
                        })
                        .into_any_element(),
                );
                if visible_groups.is_empty() {
                    content.push(
                        div()
                            .text_color(muted)
                            .text_center()
                            .py(theme_spacing(4.0))
                            .child(t("space:roles.permissions.emptySearch"))
                            .into_any_element(),
                    );
                }
                let group_count = visible_groups.len();
                for (group_index, (group, items)) in visible_groups.into_iter().enumerate() {
                    let item_count = items.len();
                    let rows: Vec<AnyElement> = items
                        .into_iter()
                        .enumerate()
                        .flat_map(|(item_index, item)| {
                            let row = self.permission_row(&key, draft, item, cx);
                            let divider = (item_index + 1 < item_count).then(|| {
                                mutualzz_ui::divider(DividerProps::default(), cx)
                                    .opacity(ITEM_DIVIDER_OPACITY)
                                    .into_any_element()
                            });
                            std::iter::once(row).chain(divider)
                        })
                        .collect();
                    content.push(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(1.0))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(theme.typography.colors.secondary)
                                    .font_weight(FontWeight::BOLD)
                                    .px(theme_spacing(2.0))
                                    .child(group.title),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(0.25))
                                    .children(rows),
                            )
                            .when(group_index + 1 < group_count, |column| {
                                column.child(
                                    div().mt(px(GROUP_DIVIDER_MARGIN)).child(
                                        mutualzz_ui::divider(DividerProps::default(), cx)
                                            .opacity(GROUP_DIVIDER_OPACITY),
                                    ),
                                )
                            })
                            .into_any_element(),
                    );
                }
            }
            _ => {
                content.push(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap(theme_spacing(2.0))
                        .child(icon_slot(
                            EMPTY_SHIELD_SIZE,
                            Icon::new(IconName::Shield).weight(Weight::Thin),
                        ))
                        .child(
                            div()
                                .text_color(muted)
                                .text_center()
                                .typography(TypographyLevel::BodySm)
                                .child(t("space:channels.permissions.selectTargetHintLeft")),
                        )
                        .into_any_element(),
                );
            }
        }
        if is_selected_dirty {
            let reset = cx.weak_entity();
            let save = cx.weak_entity();
            content.push(unsaved_changes_bar(
                "channel-overwrite",
                self.saving_overwrite,
                Rc::new(move |_window, cx| {
                    let _ = reset.update(cx, |modal, cx| modal.reset_selected_overwrite(cx));
                }),
                Rc::new(move |_window, cx| {
                    let _ = save.update(cx, |modal, cx| modal.save_selected_overwrite(cx));
                }),
                cx,
            ));
        }
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .child(
                paper(
                    PaperProps {
                        elevation: paper::embossed(3, 1),
                        ..paper::default_props()
                    },
                    cx,
                )
                .border_l_0()
                .border_t_0()
                .border_b_0()
                .flex_col()
                .flex_none()
                .gap(theme_spacing(2.0))
                .w(px(TARGET_COLUMN_WIDTH))
                .py(theme_spacing(2.5))
                .px(theme_spacing(1.25))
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
                            IconButton::new(
                                "channel-overwrite-add",
                                Icon::new(IconName::Plus),
                                IconButtonProps {
                                    variant: Variant::Plain,
                                    size: SizeValue::Size(Size::Sm),
                                    ..icon_button::default_props(cx)
                                },
                            )
                            .on_click(
                                cx.listener(|modal, _event, _window, cx| modal.open_add_picker(cx)),
                            ),
                        ),
                )
                .child(
                    div()
                        .id("channel-overwrite-targets")
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .overflow_y_scroll()
                        .when(is_empty, |list| {
                            list.child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .text_center()
                                    .py(theme_spacing(2.0))
                                    .child(t("space:channels.permissions.noOverwritesYet")),
                            )
                        })
                        .children(target_items),
                ),
            )
            .child(
                div()
                    .id("channel-permission-editor")
                    .track_scroll(&self.permissions_scroll)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap(theme_spacing(2.5))
                    .px(theme_spacing(4.0))
                    .py(theme_spacing(2.5))
                    .overflow_y_scroll()
                    .children(content),
            )
            .into_any_element()
    }

    pub(super) fn add_overwrite_picker(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let search = self.add_picker_search.clone()?;
        let theme = cx.theme().clone();
        let muted = theme.typography.colors.muted;
        let hover = with_alpha(
            dynamic_elevation(theme.colors.surface.solid(), PICKER_HOVER_ELEVATION),
            ROW_HOVER_ALPHA,
        );
        let query = search.read(cx).text().to_lowercase();
        let existing: HashSet<String> = self
            .drafts
            .iter()
            .map(|(key, _draft)| key.clone())
            .collect();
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
                .filter(|role| query.is_empty() || role.name.to_lowercase().contains(&query))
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
                            modal.add_overwrite(&add_id, OverwriteTargetKind::Role, cx)
                        }))
                        .child(
                            Icon::new(IconName::Shield)
                                .weight(Weight::Fill)
                                .size(px(SHIELD_SIZE))
                                .when_some(color, |icon, color| icon.color(color)),
                        )
                        .child(div().typography(TypographyLevel::BodySm).child(name))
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
                        modal.add_overwrite(&add_id, OverwriteTargetKind::Member, cx)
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
                .child(
                    div()
                        .typography(TypographyLevel::H5)
                        .child(t("space:channels.permissions.addOverwrite")),
                )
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
                        modal.add_picker_search = None;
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
