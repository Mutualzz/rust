use mutualzz_i18n::{t, t_count};
use std::time::Duration;

use chrono::{DateTime, Local, Utc};
use gpui::{AnyElement, App, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::ProfileVersion;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::recent_activity::relative_time_from_now;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha,
};

use crate::components::icon_button;
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::utils::profile_editor::{
    api_error_message, draft_from_profile,
};
use crate::components::profile::editor::utils::space_profile_draft::space_draft_from_snapshot;
use crate::stores::query_client;

pub const PROFILE_VERSIONS_QUERY_KEY: &str = "profile-versions";
const LOADER_SIZE: f32 = 32.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_BACKGROUND_ALPHA: u8 = 8;
const ICON_SIZE: f32 = 16.0;
const ICON_OPACITY: f32 = 0.6;
const LOCALE_FORMAT: &str = "%-m/%-d/%Y, %-I:%M:%S %p";
const STALE_TIME: Duration = Duration::ZERO;

const MAIN_VERSIONS_SCOPE: &str = "main";

pub fn versions_key(account_id: &str, space_id: Option<&str>) -> QueryKey {
    QueryKey::new([
        PROFILE_VERSIONS_QUERY_KEY,
        account_id,
        space_id.unwrap_or(MAIN_VERSIONS_SCOPE),
    ])
}

pub fn invalidate_versions(account_id: &str, space_id: Option<&str>, cx: &mut App) {
    query_client::invalidate(
        &[
            PROFILE_VERSIONS_QUERY_KEY,
            account_id,
            space_id.unwrap_or(MAIN_VERSIONS_SCOPE),
        ],
        cx,
    );
}

fn account_id(state: &ProfileEditorState, cx: &App) -> Option<String> {
    state
        .client_state
        .as_ref()
        .and_then(|client_state| client_state.read(cx).current_user.as_ref())
        .map(|user| user.id.clone())
}

pub fn ensure_profile_versions(state: &Entity<ProfileEditorState>, cx: &mut App) {
    let Some(account_id) = account_id(state.read(cx), cx) else {
        return;
    };
    let rest = state.read(cx).rest().clone();
    let space_id = state.read(cx).selected_space_id.clone();
    query_client::ensure(
        &versions_key(&account_id, space_id.as_deref()),
        QueryOptions::stale_after(STALE_TIME),
        move || {
            let rest = rest.clone();
            let space_id = space_id.clone();
            async move {
                match space_id {
                    Some(space_id) => rest.space_profile_versions(&space_id).await,
                    None => rest.profile_versions().await,
                }
            }
        },
        cx,
    );
}

impl ProfileEditorState {
    fn restore_version(&mut self, version: &ProfileVersion, cx: &mut gpui::Context<Self>) {
        let Some(account_id) = account_id(self, cx) else {
            return;
        };
        let draft = if self.selected_space_id.is_some() {
            let Some(snapshot) = version.space_snapshot() else {
                return;
            };
            let main_profile =
                crate::stores::profile_store::own_profile_or_default(&account_id, cx);
            space_draft_from_snapshot(&main_profile, &snapshot)
        } else {
            let Some(profile) = version.profile_for(&account_id) else {
                return;
            };
            draft_from_profile(&profile)
        };
        self.update_draft(cx, |current| *current = draft);
        self.selected_block_ids.clear();
        crate::components::toast::show_success(t("settings:profile.history.restored"), cx);
    }

    fn delete_version(&mut self, version_id: String, cx: &mut gpui::Context<Self>) {
        let Some(account_id) = account_id(self, cx) else {
            return;
        };
        self.deleting_version = true;
        cx.notify();
        let rest = self.rest().clone();
        let delete_id = version_id.clone();
        let space_id = self.selected_space_id.clone();
        let key = versions_key(&account_id, space_id.as_deref());
        let request = Tokio::spawn_result(cx, async move {
            match space_id {
                Some(space_id) => {
                    rest.delete_space_profile_version(&space_id, &delete_id)
                        .await
                }
                None => rest.delete_profile_version(&delete_id).await,
            }
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.deleting_version = false;
                match result {
                    Ok(()) => {
                        query_client::update_data::<Vec<ProfileVersion>>(
                            &key,
                            |versions| versions.retain(|version| version.id != version_id),
                            cx,
                        );
                        state.pending_delete_version = None;
                    }
                    Err(error) => crate::components::toast::show_error(
                        api_error_message(&error, &t("settings:profile.history.deleteFailed")),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn saved_at_millis(saved_at: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(saved_at)
        .ok()
        .map(|date| date.with_timezone(&Utc).timestamp_millis())
}

fn version_row(
    state: &Entity<ProfileEditorState>,
    version: &ProfileVersion,
    pending_delete: bool,
    deleting: bool,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let now = Utc::now().timestamp_millis();
    let saved_at = saved_at_millis(&version.saved_at);
    let relative = saved_at
        .map(|millis| relative_time_from_now(millis, now))
        .unwrap_or_default();
    let absolute = DateTime::parse_from_rfc3339(&version.saved_at)
        .map(|date| date.with_timezone(&Local).format(LOCALE_FORMAT).to_string())
        .unwrap_or_default();
    let count = version.block_count();
    let block_count = if version.uses_main_layout() {
        t("settings:profile.history.usesMainLayout")
    } else if count == 1 {
        "1 block".to_owned()
    } else {
        t_count("settings:profile.history.blockCount", (count) as i64, &[])
    };
    let id = version.id.clone();
    let actions: Vec<AnyElement> = if pending_delete {
        let confirm_state = state.clone();
        let cancel_state = state.clone();
        let confirm_id = id.clone();
        vec![
            Button::new(
                SharedString::from(format!("version-confirm-delete-{id}")),
                t("settings:profile.history.confirmDelete"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Danger.into(),
                    disabled: deleting,
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                let version_id = confirm_id.clone();
                confirm_state.update(cx, |state, cx| state.delete_version(version_id, cx));
            })
            .into_any_element(),
            mutualzz_ui::Tooltip::new(
                SharedString::from(format!("version-cancel-tooltip-{id}")),
                crate::components::tooltip::props(t("common:cancel")),
            )
            .child(
                IconButton::new(
                    SharedString::from(format!("version-cancel-{id}")),
                    Icon::new(IconName::X),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Plain,
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("common:cancel"))
                .on_click(move |_event, _window, cx| {
                    cancel_state.update(cx, |state, cx| {
                        state.pending_delete_version = None;
                        cx.notify();
                    });
                }),
            )
            .into_any_element(),
        ]
    } else {
        let restore_state = state.clone();
        let delete_state = state.clone();
        let restore_version = version.clone();
        let delete_id = id.clone();
        vec![
            Button::new(
                SharedString::from(format!("version-restore-{id}")),
                t("settings:profile.history.restore"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                restore_state.update(cx, |state, cx| state.restore_version(&restore_version, cx));
            })
            .into_any_element(),
            mutualzz_ui::Tooltip::new(
                SharedString::from(format!("version-delete-tooltip-{id}")),
                crate::components::tooltip::props(t("settings:profile.history.delete")),
            )
            .child(
                IconButton::new(
                    SharedString::from(format!("version-delete-{id}")),
                    Icon::new(IconName::Trash),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Plain,
                        color: Color::Danger.into(),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("settings:profile.history.delete"))
                .on_click(move |_event, _window, cx| {
                    let pending = delete_id.clone();
                    delete_state.update(cx, |state, cx| {
                        state.pending_delete_version = Some(pending);
                        cx.notify();
                    });
                }),
            )
            .into_any_element(),
        ]
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .px(theme_spacing(1.0))
        .py(theme_spacing(0.75))
        .rounded(px(ROW_RADIUS))
        .bg(with_alpha(theme.colors.neutral, ROW_BACKGROUND_ALPHA))
        .child(
            div()
                .flex()
                .opacity(ICON_OPACITY)
                .child(Icon::new(IconName::ClockCounterClockwise).size(px(ICON_SIZE))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(relative),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(theme.typography.colors.muted)
                        .child(format!("{absolute} · {block_count}")),
                ),
        )
        .children(actions)
        .into_any_element()
}

fn muted_text(text: &str, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .text_color(cx.theme().typography.colors.muted)
        .line_height(gpui::relative(1.4))
        .child(text.to_owned())
        .into_any_element()
}

pub fn profile_version_history_panel(
    state: &Entity<ProfileEditorState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(account_id) = account_id(state.read(cx), cx) else {
        return muted_text(&t("settings:profile.history.empty"), cx);
    };
    let space_id = state.read(cx).selected_space_id.clone();
    let key = versions_key(&account_id, space_id.as_deref());
    let query_state = query_client::state(&key, cx);
    let versions = query_client::data::<Vec<ProfileVersion>>(&key, cx).cloned();
    let Some(versions) = versions else {
        if query_state.error.is_some() && !query_state.is_fetching {
            return muted_text(&t("settings:profile.history.failed"), cx);
        }
        return div()
            .flex()
            .items_center()
            .justify_center()
            .py(theme_spacing(3.0))
            .child(crate::components::brand_loader::brand_loader(
                "profile-versions-loader",
                LOADER_SIZE,
                window,
                cx,
            ))
            .into_any_element();
    };
    if versions.is_empty() {
        return muted_text(&t("settings:profile.history.empty"), cx);
    }
    let snapshot = state.read(cx);
    let pending = snapshot.pending_delete_version.clone();
    let deleting = snapshot.deleting_version;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.75))
        .children(versions.iter().map(|version| {
            version_row(
                state,
                version,
                pending.as_deref() == Some(version.id.as_str()),
                deleting,
                cx,
            )
        }))
        .into_any_element()
}
