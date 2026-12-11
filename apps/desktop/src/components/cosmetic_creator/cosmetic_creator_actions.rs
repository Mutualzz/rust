use std::future::Future;

use gpui::{App, Context, Task};
use gpui_tokio::Tokio;
use mutualzz_client::cosmetics::creator::{CosmeticCreatorPage as CreatorPage, CosmeticDraft};
use mutualzz_client::{CosmeticBody, CosmeticEquipValue, RestClient, rest_error};
use mutualzz_i18n::t;
use mutualzz_protocol::{ApiCosmetic, CosmeticKind, CosmeticSpec};

use super::{CosmeticCreatorPage, invalidate_cosmetics};
use crate::components::toast;
use crate::stores::{cosmetic_creator_store, cosmetic_store};

fn draft_text(draft: &CosmeticDraft) -> (String, Option<String>) {
    let name = draft.name.trim().to_owned();
    let description = Some(draft.description.trim().to_owned()).filter(|text| !text.is_empty());
    (name, description)
}

pub fn remember_cosmetic(cosmetic: ApiCosmetic, cx: &mut App) {
    cosmetic_store::upsert(cosmetic, cx);
    invalidate_cosmetics(cx);
}

fn field_errors(error: &anyhow::Error) -> Vec<(String, String)> {
    rest_error(error)
        .map(|error| {
            error
                .errors
                .iter()
                .map(|field| (field.path.clone(), field.message.clone()))
                .collect()
        })
        .unwrap_or_default()
}

impl CosmeticCreatorPage {
    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let state = cosmetic_creator_store::read(cx);
        let draft = state.values.clone();
        let space_id = state.space_id.clone();
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            let (name, description) = draft_text(&draft);
            let body = CosmeticBody {
                kind: draft.id.is_none().then_some(draft.kind),
                name: &name,
                description: description.as_deref(),
                spec: &draft.spec,
            };
            let saved = match &draft.id {
                Some(cosmetic_id) => rest.update_cosmetic(cosmetic_id, &body).await?,
                None => rest.create_cosmetic(&body).await?,
            };
            let equip_failed = if draft.id.is_none() {
                rest.equip_cosmetic(
                    saved.kind,
                    &CosmeticEquipValue::Cosmetic(saved.id.clone()),
                    space_id.as_deref(),
                )
                .await
                .is_err()
            } else {
                false
            };
            Ok((saved, equip_failed))
        });
        cx.spawn(async move |page, cx| {
            let result = request.await;
            let _ = page.update(cx, |page, cx| {
                page.saving = false;
                match result {
                    Ok((saved, equip_failed)) => {
                        cosmetic_creator_store::update(cx, |state| state.mark_saved(&saved));
                        remember_cosmetic(saved, cx);
                        if equip_failed {
                            toast::show_error(t("settings:cosmeticCreator.actionFailed"), cx);
                        }
                    }
                    Err(error) => {
                        let errors = field_errors(&error);
                        if errors.is_empty() {
                            toast::show_error(t("settings:cosmeticCreator.actionFailed"), cx);
                        }
                        cosmetic_creator_store::update(cx, |state| state.set_errors(errors));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn run_cosmetic_action<Output, Request>(
    request: Request,
    on_success: impl FnOnce(Output, &mut App) + 'static,
    cx: &mut App,
) where
    Output: Send + 'static,
    Request: Future<Output = anyhow::Result<Output>> + Send + 'static,
{
    let task = Tokio::spawn_result(cx, request);
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| match result {
            Ok(output) => on_success(output, cx),
            Err(_) => toast::show_error(t("settings:cosmeticCreator.actionFailed"), cx),
        });
    })
    .detach();
}

pub fn equip(
    rest: &RestClient,
    kind: CosmeticKind,
    value: CosmeticEquipValue,
    space_id: Option<String>,
    cx: &mut App,
) {
    let rest = rest.clone();
    run_cosmetic_action(
        async move { rest.equip_cosmetic(kind, &value, space_id.as_deref()).await },
        |_output, _cx| {},
        cx,
    );
}

pub fn set_published(rest: &RestClient, cosmetic_id: String, publish: bool, cx: &mut App) {
    let rest = rest.clone();
    run_cosmetic_action(
        async move {
            if publish {
                rest.publish_cosmetic(&cosmetic_id).await
            } else {
                rest.unpublish_cosmetic(&cosmetic_id).await
            }
        },
        remember_cosmetic,
        cx,
    );
}

pub fn set_saved(rest: &RestClient, cosmetic_id: String, save: bool, cx: &mut App) {
    let rest = rest.clone();
    run_cosmetic_action(
        async move {
            if save {
                rest.save_cosmetic(&cosmetic_id).await
            } else {
                rest.unsave_cosmetic(&cosmetic_id).await
            }
        },
        |_output, cx| invalidate_cosmetics(cx),
        cx,
    );
}

pub fn equip_from_library(
    rest: &RestClient,
    cosmetic: &ApiCosmetic,
    already_saved: bool,
    space_id: Option<String>,
    cx: &mut App,
) {
    let rest = rest.clone();
    let cosmetic_id = cosmetic.id.clone();
    let kind = cosmetic_creator_store::read(cx).values.kind;
    run_cosmetic_action(
        async move {
            if !already_saved {
                rest.save_cosmetic(&cosmetic_id).await?;
            }
            rest.equip_cosmetic(
                kind,
                &CosmeticEquipValue::Cosmetic(cosmetic_id),
                space_id.as_deref(),
            )
            .await
        },
        |_output, cx| invalidate_cosmetics(cx),
        cx,
    );
}

pub fn delete_task(rest: &RestClient, cosmetic_id: String, cx: &mut App) -> Task<bool> {
    let rest = rest.clone();
    let request_id = cosmetic_id.clone();
    let task = Tokio::spawn_result(cx, async move { rest.delete_cosmetic(&request_id).await });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| match result {
            Ok(()) => {
                cosmetic_store::remove(&cosmetic_id, cx);
                invalidate_cosmetics(cx);
                let state = cosmetic_creator_store::read(cx);
                if state.values.id.as_deref() == Some(cosmetic_id.as_str()) {
                    let kind = state.values.kind;
                    cosmetic_creator_store::update(cx, |state| state.start_new(kind, None));
                }
                true
            }
            Err(_) => {
                toast::show_error(t("settings:cosmeticCreator.actionFailed"), cx);
                false
            }
        })
    })
}

#[derive(Debug, Clone)]
pub enum PendingDiscard {
    Kind(CosmeticKind),
    StartNew(CosmeticKind, Option<(String, CosmeticSpec)>),
    Load(Box<ApiCosmetic>),
    Remix(String),
}

impl CosmeticCreatorPage {
    pub fn guard(&mut self, action: PendingDiscard, cx: &mut Context<Self>) {
        if cosmetic_creator_store::read(cx).is_dirty() {
            self.pending_discard = Some(action);
            cx.notify();
            return;
        }
        self.run_discard(action, cx);
    }

    pub fn run_discard(&mut self, action: PendingDiscard, cx: &mut Context<Self>) {
        match action {
            PendingDiscard::Kind(kind) => {
                cosmetic_creator_store::update(cx, |state| state.set_kind(kind));
            }
            PendingDiscard::StartNew(kind, template) => {
                cosmetic_creator_store::update(cx, |state| state.start_new(kind, template));
            }
            PendingDiscard::Load(cosmetic) => {
                cosmetic_creator_store::update(cx, |state| state.load(&cosmetic));
            }
            PendingDiscard::Remix(cosmetic_id) => {
                let rest = self.rest.clone();
                run_cosmetic_action(
                    async move { rest.remix_cosmetic(&cosmetic_id).await },
                    |copy, cx| {
                        cosmetic_creator_store::update(cx, |state| {
                            state.load(&copy);
                            state.toggle_page(CreatorPage::Details);
                        });
                        remember_cosmetic(copy, cx);
                    },
                    cx,
                );
            }
        }
        cx.notify();
    }
}
