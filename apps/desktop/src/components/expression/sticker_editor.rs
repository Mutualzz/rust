use gpui::{
    AnyElement, App, Context, Entity, FontWeight, ImageSource, ObjectFit, SharedString,
    Subscription, Window, div, img, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::expressions::{file_stem_name, sanitize_sticker_name};
use mutualzz_client::forums::ForumReactionValue;
use mutualzz_client::sound_editing::{
    STICKER_DESCRIPTION_MAX_LENGTH, STICKER_MAX_BYTES, STICKER_MAX_DIMENSION, emoji_tag,
    related_emoji_from_tags,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::{EXPRESSION_TYPE_STICKER, Expression};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, Modal, ModalCloseHandler, PaperProps,
    StyledTypography,
};
use mutualzz_ui_core::{
    Breakpoint, Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, Variant,
    breakpoint_for_width, theme_spacing,
};

use super::editor_form::{FieldErrors, PendingFile, checker_background, danger_text, name_input};
use crate::components::button;
use crate::components::forum::forum_emoji_picker::{ForumEmojiPickerProps, forum_emoji_picker};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::paper::{self, paper};
use crate::utils::local_image::PreviewImage;

const MODAL_RADIUS: f32 = 8.0;
const MODAL_MIN_WIDTH: f32 = 720.0;
const SMALL_WIDTH_FRACTION: f32 = 0.9;
const PREVIEW_RADIUS: f32 = 8.0;

#[derive(Clone)]
pub enum StickerEditorTarget {
    New {
        file: PendingFile,
        space_id: Option<String>,
    },
    Existing(Expression),
}

impl StickerEditorTarget {
    fn key(&self) -> String {
        match self {
            Self::New { file, .. } => file.id.clone(),
            Self::Existing(sticker) => sticker.id.clone(),
        }
    }
}

pub struct StickerEditorProps {
    pub target: StickerEditorTarget,
    pub rest: RestClient,
    pub client_state: Entity<ClientState>,
    pub on_close: ModalCloseHandler,
}

struct StickerEditorState {
    name: Entity<InputState>,
    description: Entity<InputState>,
    related_emoji: Option<ForumReactionValue>,
    errors: FieldErrors,
    pending: bool,
    image: Option<PreviewImage>,
    _subscriptions: Vec<Subscription>,
}

impl StickerEditorState {
    fn new(target: &StickerEditorTarget, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (initial_name, description, tags) = match target {
            StickerEditorTarget::New { file, .. } => (
                file_stem_name(&file.filename).to_owned(),
                String::new(),
                None,
            ),
            StickerEditorTarget::Existing(sticker) => (
                sticker.name.clone(),
                sticker.details.description.clone().unwrap_or_default(),
                sticker.details.tags.clone(),
            ),
        };
        if let StickerEditorTarget::New { file, .. } = target {
            let bytes = file.bytes.clone();
            let decoding = cx.background_spawn(async move { PreviewImage::from_bytes(&bytes) });
            cx.spawn(async move |state, cx| {
                let image = decoding.await;
                let _ = state.update(cx, |state, cx| {
                    state.image = image;
                    cx.notify();
                });
            })
            .detach();
        }
        let (name, name_subscription) =
            name_input(&initial_name, EXPRESSION_TYPE_STICKER, window, cx);
        let description = cx.new(|cx| {
            let mut input = InputState::new(cx)
                .with_max_length(STICKER_DESCRIPTION_MAX_LENGTH)
                .with_placeholder(t("settings:expressions.stickerDescriptionPlaceholder"));
            input.set_content(description, window, cx);
            input
        });
        name.update(cx, |input, cx| {
            input.set_placeholder(
                Some(t("settings:expressions.stickerNamePlaceholder").into()),
                cx,
            )
        });
        Self {
            name,
            description,
            related_emoji: related_emoji_from_tags(tags.as_deref()),
            errors: FieldErrors::default(),
            pending: false,
            image: None,
            _subscriptions: vec![name_subscription],
        }
    }
}

fn save(
    state: &Entity<StickerEditorState>,
    target: &StickerEditorTarget,
    rest: &RestClient,
    on_close: &ModalCloseHandler,
    window: &mut Window,
    cx: &mut App,
) {
    let snapshot = state.read(cx);
    if snapshot.pending {
        return;
    }
    let final_name = sanitize_sticker_name(snapshot.name.read(cx).text());
    let final_description = snapshot.description.read(cx).text().trim().to_owned();
    let tag = emoji_tag(snapshot.related_emoji.as_ref());
    if final_name.is_empty() {
        state.update(cx, |state, cx| {
            state.errors = FieldErrors::single("name", t("settings:expressions.nameEmpty"));
            cx.notify();
        });
        return;
    }
    state.update(cx, |state, cx| {
        state.pending = true;
        cx.notify();
    });
    let rest = rest.clone();
    let target = target.clone();
    let request = Tokio::spawn(cx, async move {
        match target {
            StickerEditorTarget::Existing(sticker) => {
                rest.update_expression(
                    &sticker.id,
                    &serde_json::json!({
                        "name": final_name,
                        "description": (!final_description.is_empty()).then_some(final_description),
                        "tags": tag,
                    }),
                )
                .await
            }
            StickerEditorTarget::New { file, space_id } => {
                let mut fields = vec![
                    ("name", final_name),
                    ("type", EXPRESSION_TYPE_STICKER.to_string()),
                ];
                if let Some(space_id) = space_id {
                    fields.push(("spaceId", space_id));
                }
                if !final_description.is_empty() {
                    fields.push(("description", final_description));
                }
                if let Some(tag) = tag {
                    fields.push(("tags", tag));
                }
                rest.upload_expression(file.upload(), fields).await
            }
        }
    });
    let state = state.downgrade();
    let on_close = on_close.clone();
    window
        .spawn(cx, async move |cx| {
            let outcome = request.await;
            let _ = cx.update(|window, cx| match outcome {
                Ok(Ok(())) => on_close(window, cx),
                Ok(Err(error)) => {
                    let _ = state.update(cx, |state, cx| {
                        state.pending = false;
                        state.errors = FieldErrors::from_rest(&error);
                        cx.notify();
                    });
                }
                Err(error) => {
                    let _ = state.update(cx, |state, cx| {
                        state.pending = false;
                        state.errors.general = Some(format!("{error:#}"));
                        cx.notify();
                    });
                }
            });
        })
        .detach();
}

pub fn sticker_editor(props: StickerEditorProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let StickerEditorProps {
        target,
        rest,
        client_state,
        on_close,
    } = props;
    let key = SharedString::from(format!("sticker-editor-{}", target.key()));
    let init_target = target.clone();
    let state = window.use_keyed_state(key, cx, move |window, cx| {
        StickerEditorState::new(&init_target, window, cx)
    });
    let snapshot = state.read(cx);
    let existing = matches!(target, StickerEditorTarget::Existing(_));
    let too_large = match &target {
        StickerEditorTarget::New { file, .. } => file.bytes.len() > STICKER_MAX_BYTES,
        StickerEditorTarget::Existing(_) => false,
    };
    let image_source: Option<ImageSource> = match &target {
        StickerEditorTarget::Existing(sticker) => Some(rest.expression_url(sticker).into()),
        StickerEditorTarget::New { .. } => snapshot.image.as_ref().map(PreviewImage::source),
    };
    let pending = snapshot.pending;
    let errors = snapshot.errors.clone();
    let name = snapshot.name.clone();
    let description = snapshot.description.clone();
    let related_emoji = snapshot.related_emoji.clone();
    let muted = cx.theme().typography.colors.muted;
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let min_width = if breakpoint < Breakpoint::Md {
        window.viewport_size().width * SMALL_WIDTH_FRACTION
    } else {
        px(MODAL_MIN_WIDTH)
    };

    let preview = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(px(STICKER_MAX_DIMENSION))
                .rounded(px(PREVIEW_RADIUS))
                .overflow_hidden()
                .child(checker_background(cx))
                .children(image_source.map(|source| {
                    img(source)
                        .max_w_full()
                        .max_h_full()
                        .object_fit(ObjectFit::Contain)
                })),
        )
        .child(
            div()
                .w(px(STICKER_MAX_DIMENSION))
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .text_center()
                .child(t("settings:expressions.stickerPreviewHint")),
        );

    let emoji_state = state.downgrade();
    let emoji_picker = forum_emoji_picker(
        ForumEmojiPickerProps {
            id: "sticker-related-emoji".into(),
            value: related_emoji,
            label: t("settings:expressions.relatedEmoji"),
            custom_emoji_filter: std::rc::Rc::new(|_expression, _state| true),
            client_state,
            rest: rest.clone(),
            on_change: std::rc::Rc::new(move |value, _window, cx| {
                let _ = emoji_state.update(cx, |state, cx| {
                    state.related_emoji = Some(value);
                    cx.notify();
                });
            }),
        },
        window,
        cx,
    );

    let cancel_close = on_close.clone();
    let save_state = state.clone();
    let save_target = target.clone();
    let save_rest = rest.clone();
    let save_close = on_close.clone();
    let form = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(theme_spacing(3.0))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .child(if existing {
                    t("settings:expressions.editStickerTitle")
                } else {
                    t("settings:expressions.uploadStickerTitle")
                }),
        )
        .child(input_with_label(
            InputWithLabelProps {
                id: "sticker-name".into(),
                label: t("settings:expressions.stickerName").into(),
                description: None,
                required: false,
                api_error: errors.field("name").map(Into::into),
                disabled: false,
                end_decorator: None,
            },
            &name,
            window,
            cx,
        ))
        .child(input_with_label(
            InputWithLabelProps {
                id: "sticker-description".into(),
                label: t("settings:expressions.stickerDescription").into(),
                description: Some(t("settings:expressions.stickerDescriptionHint").into()),
                required: false,
                api_error: errors.field("description").map(Into::into),
                disabled: false,
                end_decorator: None,
            },
            &description,
            window,
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::MEDIUM)
                        .child(t("settings:expressions.relatedEmoji")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(emoji_picker)
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .child(t("settings:expressions.relatedEmojiHint")),
                        ),
                )
                .children(errors.field("tags").map(|error| danger_text(error, cx))),
        )
        .when(!existing, |form| {
            form.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:expressions.stickerFormats")),
            )
        })
        .children(if too_large {
            Some(danger_text(t("settings:expressions.stickerTooLarge"), cx))
        } else {
            errors.general.clone().map(|error| danger_text(error, cx))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(theme_spacing(2.0))
                .mt_auto()
                .child(
                    Button::new(
                        "sticker-editor-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            variant: Variant::Plain,
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel_close(window, cx)),
                )
                .child(
                    Button::new(
                        "sticker-editor-save",
                        if pending {
                            t("settings:expressions.saving")
                        } else if existing {
                            t("settings:expressions.save")
                        } else {
                            t("settings:expressions.upload")
                        },
                        ButtonProps {
                            color: Color::Primary.into(),
                            disabled: pending || too_large,
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        save(
                            &save_state,
                            &save_target,
                            &save_rest,
                            &save_close,
                            window,
                            cx,
                        )
                    }),
                ),
        );

    let content = paper(
        PaperProps {
            elevation: paper::embossed(5, 1),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .rounded(px(MODAL_RADIUS))
    .px(theme_spacing(5.0))
    .py(theme_spacing(4.0))
    .gap(theme_spacing(5.0))
    .min_w(min_width)
    .child(preview)
    .child(form);
    Modal::new("sticker-editor", on_close, content).into_any_element()
}
