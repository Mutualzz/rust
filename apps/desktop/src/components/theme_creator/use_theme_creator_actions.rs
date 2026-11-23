use gpui::{App, Context};
use gpui_tokio::Tokio;
use mutualzz_client::rest_error;
use mutualzz_client::theme_creator::{ThemeCreatorLoadedType, background_file, theme_payload};

use super::{ThemeCreatorEvent, ThemeCreatorPage};
use crate::stores::draft_store::DraftStore;
use crate::stores::theme_creator_store;

impl ThemeCreatorPage {
    pub fn draft_exists(cx: &App) -> bool {
        cx.global::<DraftStore>()
            .theme_draft_exists(&theme_creator_store::read(cx).values)
    }

    fn apply_rest_errors(error: &anyhow::Error, cx: &mut App) {
        let errors = rest_error(error)
            .map(|error| {
                error
                    .errors
                    .iter()
                    .map(|field| (field.path.clone(), field.message.clone()))
                    .collect()
            })
            .unwrap_or_default();
        theme_creator_store::update(cx, |state| state.errors = errors);
    }

    pub fn save_draft(cx: &mut App) {
        let values = theme_creator_store::read(cx).values.clone();
        let drafts = cx.global_mut::<DraftStore>();
        if drafts.theme_draft_exists(&values) {
            drafts.update_theme_draft(&values);
        } else {
            drafts.save_theme_draft(&values);
        }
        theme_creator_store::update(cx, |state| state.mark_saved());
        cx.refresh_windows();
    }

    pub fn save_theme(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let owned = self.owned_by_user(cx);
        let state = theme_creator_store::read(cx);
        let space_id = state.space_id.clone();
        let theme_id = state.values.id.clone();
        let payload = theme_payload(&state.save_values());
        let pending_path = state
            .pending_background
            .as_ref()
            .map(|pending| pending.path.clone());
        let clear_background = state.clear_background_image;
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let request_space_id = space_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            let space_id = request_space_id.as_deref();
            let saved = if owned {
                rest.update_theme(space_id, &theme_id, &payload).await?
            } else {
                rest.create_theme(space_id, &payload).await?
            };
            let saved = if let Some(path) = pending_path {
                rest.put_theme_background(space_id, &saved.id, background_file(&path)?)
                    .await?
            } else if clear_background {
                rest.delete_theme_background(space_id, &saved.id).await?
            } else {
                saved
            };
            let space = match space_id.filter(|_| !owned) {
                Some(space_id) => Some(rest.set_space_theme(space_id, Some(&saved.id)).await?),
                None => None,
            };
            Ok((saved, space))
        });
        cx.spawn(async move |page, cx| {
            let result = request.await;
            let _ = page.update(cx, |page, cx| {
                page.saving = false;
                match result {
                    Ok((saved, space)) => {
                        page.client_state.update(cx, |client_state, cx| {
                            client_state.add_custom_theme(saved.clone());
                            if let Some(space) = space {
                                client_state.update_space(space);
                            }
                            cx.notify();
                        });
                        if !owned && space_id.is_none() {
                            cx.emit(ThemeCreatorEvent::SelectUserTheme(saved.id.clone()));
                        }
                        theme_creator_store::update(cx, |state| {
                            state.errors.clear();
                            if !owned {
                                state.loaded_type = ThemeCreatorLoadedType::Custom;
                            }
                            state.load_values(&saved);
                        });
                    }
                    Err(error) => Self::apply_rest_errors(&error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn delete_theme(&mut self, theme_id: String, cx: &mut Context<Self>) {
        let space_id = theme_creator_store::read(cx).space_id.clone();
        let rest = self.rest.clone();
        let request_space_id = space_id.clone();
        let request_theme_id = theme_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.delete_theme(request_space_id.as_deref(), &request_theme_id)
                .await
        });
        cx.spawn(async move |page, cx| {
            if request.await.is_err() {
                return;
            }
            let _ = page.update(cx, |page, cx| {
                let deleting_current = page.client_state.read(cx).current_theme_id.as_deref()
                    == Some(theme_id.as_str());
                page.client_state.update(cx, |client_state, cx| {
                    client_state.remove_custom_theme(&theme_id);
                    cx.notify();
                });
                if space_id.is_none() && deleting_current {
                    let fallback = if theme_creator_store::prefers_dark(cx) {
                        "baseDark"
                    } else {
                        "baseLight"
                    };
                    cx.emit(ThemeCreatorEvent::SelectUserTheme(fallback.to_owned()));
                }
                let deleting_opened = theme_creator_store::read(cx).values.id == theme_id;
                if deleting_opened {
                    theme_creator_store::update(cx, |state| state.reset_to_base_theme());
                }
                cx.notify();
            });
        })
        .detach();
    }
}
