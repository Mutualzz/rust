use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Entity, Focusable, FontWeight, ObjectFit, PathPromptOptions,
    SharedString, Subscription, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::expressions::{
    default_expression_name, expression_limit, sanitize_emoji_name,
};
use mutualzz_client::permissions::{
    PERMISSION_CREATE_EXPRESSIONS, PERMISSION_MANAGE_EXPRESSIONS, has_permission,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::soundboard::SOUNDBOARD_SOUNDS_QUERY_KEY;
use mutualzz_client::{ClientState, RestClient, generate_snowflake};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{
    EXPRESSION_TYPE_EMOJI, EXPRESSION_TYPE_SOUND, EXPRESSION_TYPE_STICKER, Expression,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Input, InputProps, InputState,
    InputStateEvent, ModalCloseHandler, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing, with_alpha};

use crate::components::expression::editor_form::{FieldErrors, PendingFile, name_input};
use crate::components::expression::expression_editor::{
    ExpressionEditorProps, PendingExpression, expression_editor,
};
use crate::components::expression::sound_editor::{
    SoundEditorProps, SoundEditorTarget, sound_editor,
};
use crate::components::expression::sticker_editor::{
    StickerEditorProps, StickerEditorTarget, sticker_editor,
};
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::settings::settings_card::{flush_settings_card, settings_card};
use crate::components::{button, icon_button, tooltip};
use crate::routes::authenticated::with_sound_bytes;
use crate::stores::query_client;
use crate::stores::sound_store::{
    SoundboardPlayback, play_preview, previewing_sound, stop_preview,
};

const ROW_PREVIEW_BOX: f32 = 48.0;
const ROW_HOVER_ALPHA: u8 = 6;
const ROW_DIVIDER_ALPHA: u8 = 10;
const SOUND_EMOJI_SIZE: f32 = 18.0;

const EMOJI_TYPES: [(&str, &str); 6] = [
    ("gif", "image/gif"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("jxl", "image/jxl"),
];
const STICKER_TYPES: [(&str, &str); 5] = [
    ("png", "image/png"),
    ("apng", "image/apng"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("jxl", "image/jxl"),
];
const SOUND_TYPES: [(&str, &str); 2] = [("mp3", "audio/mpeg"), ("ogg", "audio/ogg")];

#[derive(Clone)]
pub enum ExpressionEditorTarget {
    Crop(PendingExpression),
    Sticker(StickerEditorTarget),
    Sound(SoundEditorTarget),
}

#[derive(Default)]
pub struct ExpressionsPageState {
    pub editor: Option<ExpressionEditorTarget>,
}

pub fn expression_editor_modal(
    target: ExpressionEditorTarget,
    rest: RestClient,
    client_state: Entity<ClientState>,
    on_close: ModalCloseHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match target {
        ExpressionEditorTarget::Crop(pending) => expression_editor(
            ExpressionEditorProps {
                pending,
                rest,
                on_close,
            },
            window,
            cx,
        ),
        ExpressionEditorTarget::Sticker(target) => sticker_editor(
            StickerEditorProps {
                target,
                rest,
                client_state,
                on_close,
            },
            window,
            cx,
        ),
        ExpressionEditorTarget::Sound(target) => sound_editor(
            SoundEditorProps {
                target,
                rest,
                client_state,
                on_close,
            },
            window,
            cx,
        ),
    }
}

struct TypeText {
    accepted: &'static [(&'static str, &'static str)],
    upload_key: &'static str,
    formats_key: &'static str,
    static_title_key: &'static str,
    animated_title_key: &'static str,
    empty_key: &'static str,
    preview_size: f32,
}

fn type_text(expression_type: u8) -> TypeText {
    match expression_type {
        EXPRESSION_TYPE_STICKER => TypeText {
            accepted: &STICKER_TYPES,
            upload_key: "settings:expressions.uploadSticker",
            formats_key: "settings:expressions.stickerFormats",
            static_title_key: "settings:expressions.stickers",
            animated_title_key: "settings:expressions.animatedStickers",
            empty_key: "settings:expressions.noStickers",
            preview_size: 48.0,
        },
        EXPRESSION_TYPE_SOUND => TypeText {
            accepted: &SOUND_TYPES,
            upload_key: "settings:expressions.uploadSound",
            formats_key: "settings:expressions.soundFormats",
            static_title_key: "settings:expressions.sounds",
            animated_title_key: "settings:expressions.sounds",
            empty_key: "settings:expressions.noSounds",
            preview_size: 0.0,
        },
        _ => TypeText {
            accepted: &EMOJI_TYPES,
            upload_key: "settings:expressions.uploadEmoji",
            formats_key: "settings:expressions.emojiFormats",
            static_title_key: "settings:expressions.emojis",
            animated_title_key: "settings:expressions.animatedEmojis",
            empty_key: "settings:expressions.noEmojis",
            preview_size: 32.0,
        },
    }
}

fn sounds_key(space_id: Option<&str>) -> QueryKey {
    QueryKey::new([SOUNDBOARD_SOUNDS_QUERY_KEY, space_id.unwrap_or("@me")])
}

fn merge_fetched_sounds(sounds: Vec<Expression>, cx: &mut App) -> Vec<Expression> {
    crate::routes::authenticated::merge_soundboard_sounds(sounds.clone(), cx);
    sounds
}

struct RenameField {
    expression_id: String,
    original_name: String,
    input: Entity<InputState>,
    error: Option<String>,
    pending: bool,
    _subscriptions: Vec<Subscription>,
}

struct PageUi {
    rest: RestClient,
    search: Entity<InputState>,
    rename: Option<RenameField>,
    previewed: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl PageUi {
    fn new(rest: RestClient, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:expressions.searchPlaceholder"))
        });
        let subscriptions = vec![
            cx.subscribe_in(
                &search,
                window,
                |_ui, _input, _event: &InputStateEvent, _window, cx| cx.notify(),
            ),
            cx.observe_global::<SoundboardPlayback>(|_ui, cx| cx.notify()),
        ];
        cx.on_release(|ui, cx| {
            if let Some(sound_id) = ui.previewed.take()
                && previewing_sound(cx) == Some(sound_id.as_str())
            {
                stop_preview(cx);
            }
        })
        .detach();
        Self {
            rest,
            search,
            rename: None,
            previewed: None,
            _subscriptions: subscriptions,
        }
    }

    fn start_rename(
        &mut self,
        expression: &Expression,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (input, name_subscription) =
            name_input(&expression.name, EXPRESSION_TYPE_EMOJI, window, cx);
        let focus_handle = input.read(cx).focus_handle(cx);
        let subscriptions = vec![
            name_subscription,
            cx.subscribe(&input, |ui, _input, _event: &InputStateEvent, cx| {
                if let Some(rename) = ui.rename.as_mut() {
                    rename.error = None;
                }
                cx.notify();
            }),
            cx.on_blur(&focus_handle, window, |ui, _window, cx| {
                ui.submit_rename(cx)
            }),
        ];
        window.focus(&focus_handle, cx);
        self.rename = Some(RenameField {
            expression_id: expression.id.clone(),
            original_name: expression.name.clone(),
            input,
            error: None,
            pending: false,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn finish_rename(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        cx.notify();
    }

    fn submit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.as_mut() else {
            return;
        };
        if rename.pending {
            return;
        }
        let final_name = sanitize_emoji_name(rename.input.read(cx).text());
        if final_name.is_empty() {
            rename.error = Some(t("settings:expressions.nameEmpty"));
            cx.notify();
            return;
        }
        if final_name == rename.original_name {
            self.finish_rename(cx);
            return;
        }
        rename.pending = true;
        let expression_id = rename.expression_id.clone();
        let rest = self.rest.clone();
        let request_id = expression_id.clone();
        let request = Tokio::spawn(cx, async move {
            rest.update_expression(&request_id, &serde_json::json!({ "name": final_name }))
                .await
        });
        cx.notify();
        cx.spawn(async move |ui, cx| {
            let outcome = request.await;
            let _ = ui.update(cx, |ui, cx| {
                if ui
                    .rename
                    .as_ref()
                    .is_none_or(|rename| rename.expression_id != expression_id)
                {
                    return;
                }
                let error = match outcome {
                    Ok(Ok(())) => {
                        ui.finish_rename(cx);
                        return;
                    }
                    Ok(Err(error)) => {
                        let errors = FieldErrors::from_rest(&error);
                        errors
                            .fields
                            .into_values()
                            .next()
                            .or(errors.general)
                            .unwrap_or_default()
                    }
                    Err(error) => format!("{error:#}"),
                };
                if let Some(rename) = ui.rename.as_mut() {
                    rename.pending = false;
                    rename.error = Some(error);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn pick_file(
    editor: Entity<ExpressionsPageState>,
    expression_type: u8,
    space_id: Option<String>,
    cx: &mut App,
) {
    let accepted = type_text(expression_type).accepted;
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_lowercase();
        let Some(content_type) = accepted
            .iter()
            .find(|(accepted_extension, _content_type)| *accepted_extension == extension)
            .map(|(_accepted_extension, content_type)| *content_type)
        else {
            return;
        };
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let Ok(bytes) = cx
            .background_spawn(async move { std::fs::read(&path) })
            .await
        else {
            return;
        };
        let bytes = Arc::new(bytes);
        let target = match expression_type {
            EXPRESSION_TYPE_SOUND => ExpressionEditorTarget::Sound(SoundEditorTarget::New {
                file: PendingFile {
                    id: generate_snowflake(),
                    bytes,
                    filename,
                    content_type: content_type.to_owned(),
                },
                space_id,
            }),
            EXPRESSION_TYPE_STICKER => ExpressionEditorTarget::Sticker(StickerEditorTarget::New {
                file: PendingFile {
                    id: generate_snowflake(),
                    bytes,
                    filename,
                    content_type: content_type.to_owned(),
                },
                space_id,
            }),
            _ => ExpressionEditorTarget::Crop(PendingExpression {
                id: generate_snowflake(),
                bytes,
                name: default_expression_name(&filename).to_owned(),
                filename,
                content_type: content_type.to_owned(),
                expression_type,
                space_id,
            }),
        };
        cx.update(|cx| {
            editor.update(cx, |state, cx| {
                state.editor = Some(target);
                cx.notify();
            });
        });
    })
    .detach();
}

fn toggle_sound_preview(ui: &Entity<PageUi>, sound: &Expression, rest: &RestClient, cx: &mut App) {
    if previewing_sound(cx) == Some(sound.id.as_str()) {
        stop_preview(cx);
        return;
    }
    ui.update(cx, |ui, _cx| ui.previewed = Some(sound.id.clone()));
    let page = ui.downgrade();
    let sound_id = sound.id.clone();
    let volume = sound.sound_volume();
    with_sound_bytes(
        rest.sound_url(&sound.id, &sound.asset_hash),
        cx,
        move |bytes, cx| {
            let still_previewing = page
                .upgrade()
                .is_some_and(|ui| ui.read(cx).previewed.as_deref() == Some(sound_id.as_str()));
            if still_previewing {
                play_preview(sound_id, bytes, volume, cx);
            }
        },
    );
}

struct RowContext<'a> {
    ui: &'a Entity<PageUi>,
    editor: &'a Entity<ExpressionsPageState>,
    rest: &'a RestClient,
    state: &'a ClientState,
    show_author: bool,
    can_edit: &'a dyn Fn(&Expression) -> bool,
    can_delete: &'a dyn Fn(&Expression) -> bool,
}

fn muted_line(text: String, truncate: bool, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_color(cx.theme().typography.colors.muted)
        .when(truncate, |line| line.truncate())
        .child(text)
        .into_any_element()
}

fn rename_field(row: &RowContext, rename: &RenameField, cx: &App) -> AnyElement {
    let submit_ui = row.ui.clone();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .min_w_0()
        .on_key_down(move |event: &gpui::KeyDownEvent, _window, cx| {
            match event.keystroke.key.as_str() {
                "enter" => submit_ui.update(cx, |ui, cx| ui.submit_rename(cx)),
                "escape" => {
                    cx.stop_propagation();
                    submit_ui.update(cx, |ui, cx| ui.finish_rename(cx));
                }
                _ => {}
            }
        })
        .child(
            Input::new(
                SharedString::from(format!("expression-rename-{}", rename.expression_id)),
                &rename.input,
                InputProps {
                    size: SizeValue::Size(Size::Sm),
                    error: rename.error.is_some(),
                    disabled: rename.pending,
                    ..InputProps::default()
                },
            )
            .start_decorator(":")
            .end_decorator(":"),
        )
        .children(rename.error.clone().map(|error| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(cx.theme().colors.danger)
                .child(error)
        }))
        .into_any_element()
}

fn expression_row(row: &RowContext, expression: &Expression, first: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let primary_text = theme.typography.colors.primary;
    let is_emoji = expression.expression_type == EXPRESSION_TYPE_EMOJI;
    let is_sound = expression.expression_type == EXPRESSION_TYPE_SOUND;
    let playing = is_sound && previewing_sound(cx) == Some(expression.id.as_str());
    let preview_size = type_text(expression.expression_type).preview_size;
    let label = if is_emoji {
        format!(":{}:", expression.name)
    } else {
        expression.name.clone()
    };
    let rename = row
        .ui
        .read(cx)
        .rename
        .as_ref()
        .filter(|rename| is_emoji && rename.expression_id == expression.id);
    let renaming = rename.is_some();
    let id = expression.id.clone();

    let preview: AnyElement = if is_sound {
        let preview_label = if playing {
            t("settings:expressions.stopPreview")
        } else {
            t("settings:expressions.playPreview")
        };
        let sound = expression.clone();
        let rest = row.rest.clone();
        let preview_ui = row.ui.clone();
        Tooltip::new(
            SharedString::from(format!("expression-preview-tip-{id}")),
            tooltip::props(preview_label.clone()),
        )
        .child(
            IconButton::new(
                SharedString::from(format!("expression-preview-{id}")),
                Icon::new(if playing {
                    IconName::Stop
                } else {
                    IconName::Play
                })
                .weight(Weight::Fill),
                IconButtonProps {
                    color: if playing {
                        Color::Primary.into()
                    } else {
                        icon_button::default_props(cx).color
                    },
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(preview_label)
            .on_click(move |_event, _window, cx| {
                toggle_sound_preview(&preview_ui, &sound, &rest, cx)
            }),
        )
        .into_any_element()
    } else {
        img(row.rest.expression_url(expression))
            .max_w(px(preview_size))
            .max_h(px(preview_size))
            .object_fit(ObjectFit::Contain)
            .into_any_element()
    };

    let title: AnyElement = match rename {
        Some(rename) => rename_field(row, rename, cx),
        None => div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .min_w_0()
            .when(is_sound, |title| {
                title.children(forum_tag_emoji(
                    expression.details.emoji_id.as_deref(),
                    expression.details.emoji_name.as_deref(),
                    SOUND_EMOJI_SIZE,
                    row.state,
                    row.rest,
                ))
            })
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(label),
            )
            .into_any_element(),
    };

    let sound_length = is_sound
        .then_some(expression.details.duration_ms)
        .flatten()
        .map(|duration_ms| {
            muted_line(
                t_args(
                    "settings:expressions.soundLength",
                    &[("seconds", &format!("{:.1}", duration_ms as f64 / 1000.0))],
                ),
                false,
                cx,
            )
        });
    let description = (!is_emoji)
        .then(|| expression.details.description.clone())
        .flatten()
        .filter(|description| !description.is_empty())
        .map(|description| muted_line(description, true, cx));
    let author = row
        .show_author
        .then_some(expression.author_id.as_ref())
        .flatten()
        .and_then(|author_id| row.state.users.get(author_id))
        .map(|author| {
            muted_line(
                t_args(
                    "settings:expressions.uploadedBy",
                    &[("name", &author.display_name().to_owned())],
                ),
                false,
                cx,
            )
        });

    let edit = ((row.can_edit)(expression) && !(is_emoji && renaming)).then(|| {
        let edit_ui = row.ui.clone();
        let edit_editor = row.editor.clone();
        let edit_expression = expression.clone();
        Tooltip::new(
            SharedString::from(format!("expression-edit-tip-{id}")),
            tooltip::props(t("settings:expressions.edit")),
        )
        .child(
            IconButton::new(
                SharedString::from(format!("expression-edit-{id}")),
                Icon::new(IconName::PencilSimple).weight(Weight::Fill),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("settings:expressions.edit"))
            .on_click(move |_event, window, cx| {
                let target = match edit_expression.expression_type {
                    EXPRESSION_TYPE_EMOJI => {
                        edit_ui.update(cx, |ui, cx| ui.start_rename(&edit_expression, window, cx));
                        return;
                    }
                    EXPRESSION_TYPE_SOUND => ExpressionEditorTarget::Sound(
                        SoundEditorTarget::Existing(edit_expression.clone()),
                    ),
                    _ => ExpressionEditorTarget::Sticker(StickerEditorTarget::Existing(
                        edit_expression.clone(),
                    )),
                };
                edit_editor.update(cx, |state, cx| {
                    state.editor = Some(target);
                    cx.notify();
                });
            }),
        )
    });
    let delete = (row.can_delete)(expression).then(|| {
        let delete_rest = row.rest.clone();
        let delete_id = id.clone();
        Tooltip::new(
            SharedString::from(format!("expression-delete-tip-{id}")),
            tooltip::props(t("settings:expressions.delete")),
        )
        .child(
            IconButton::new(
                SharedString::from(format!("expression-delete-{id}")),
                Icon::new(IconName::Trash).weight(Weight::Fill),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Danger.into(),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("settings:expressions.delete"))
            .on_click(move |_event, _window, cx| {
                let rest = delete_rest.clone();
                let expression_id = delete_id.clone();
                Tokio::spawn_result(
                    cx,
                    async move { rest.delete_expression(&expression_id).await },
                )
                .detach();
            }),
        )
    });

    div()
        .id(SharedString::from(format!("expression-row-{id}")))
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(3.0))
        .px(theme_spacing(4.0))
        .py(theme_spacing(2.0))
        .when(!first, |item| {
            item.border_t_1()
                .border_color(with_alpha(primary_text, ROW_DIVIDER_ALPHA))
        })
        .hover(move |style| style.bg(with_alpha(primary_text, ROW_HOVER_ALPHA)))
        .child(
            div()
                .flex()
                .flex_none()
                .size(px(ROW_PREVIEW_BOX))
                .items_center()
                .justify_center()
                .child(preview),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(title)
                .children(sound_length)
                .children(description)
                .children(author),
        )
        .children(edit)
        .children(delete)
        .into_any_element()
}

fn expression_section(
    row: &RowContext,
    title: String,
    expressions: &[&Expression],
    cx: &App,
) -> Option<AnyElement> {
    if expressions.is_empty() {
        return None;
    }
    let muted = cx.theme().typography.colors.muted;
    Some(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::BOLD)
                    .text_color(muted)
                    .child(format!("{title} — {}", expressions.len())),
            )
            .child(
                flush_settings_card(cx).children(
                    expressions
                        .iter()
                        .enumerate()
                        .map(|(index, expression)| expression_row(row, expression, index == 0, cx)),
                ),
            )
            .into_any_element(),
    )
}

pub struct ExpressionsSettingsPageProps<'a> {
    pub expression_type: u8,
    pub space_id: Option<String>,
    pub editor: &'a Entity<ExpressionsPageState>,
    pub client_state: &'a Entity<ClientState>,
    pub rest: &'a RestClient,
}

pub fn expressions_settings_page(
    props: ExpressionsSettingsPageProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ExpressionsSettingsPageProps {
        expression_type,
        space_id,
        editor,
        client_state,
        rest,
    } = props;
    let is_sound_page = expression_type == EXPRESSION_TYPE_SOUND;
    let key = SharedString::from(format!(
        "expressions-settings-page-{expression_type}-{}",
        space_id.as_deref().unwrap_or("@me")
    ));
    let init_rest = rest.clone();
    let init_space_id = space_id.clone();
    let ui = window.use_keyed_state(key, cx, move |window, cx| {
        if is_sound_page {
            let fetch_rest = init_rest.clone();
            let fetch_space_id = init_space_id.clone();
            query_client::ensure_finished_with_app(
                &sounds_key(init_space_id.as_deref()),
                QueryOptions::default(),
                move |_cx| {
                    let rest = fetch_rest.clone();
                    let space_id = fetch_space_id.clone();
                    async move { rest.soundboard_sounds(space_id.as_deref()).await }
                },
                merge_fetched_sounds,
                cx,
            );
        }
        PageUi::new(init_rest, window, cx)
    });
    let loading_sounds =
        is_sound_page && query_client::state(&sounds_key(space_id.as_deref()), cx).is_loading();
    let text = type_text(expression_type);
    let limit = expression_limit(expression_type);
    let search = ui.read(cx).search.clone();
    let query = search.read(cx).text().trim().to_lowercase();

    let state = client_state.read(cx);
    let account_id = state.current_user.as_ref().map(|user| user.id.clone());
    let all: Vec<&Expression> = match space_id.as_deref() {
        Some(space_id) => state
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.expressions.as_ref())
            .map(|expressions| {
                expressions
                    .iter()
                    .filter(|expression| {
                        expression.expression_type == expression_type
                            && expression.space_id.as_deref() == Some(space_id)
                    })
                    .collect()
            })
            .unwrap_or_default(),
        None => state
            .expressions
            .iter()
            .filter(|expression| {
                expression.expression_type == expression_type
                    && account_id.is_some()
                    && expression.author_id == account_id
                    && expression.space_id.is_none()
            })
            .collect(),
    };
    let visible: Vec<&Expression> = if query.is_empty() {
        all.clone()
    } else {
        all.iter()
            .copied()
            .filter(|expression| expression.name.to_lowercase().contains(&query))
            .collect()
    };
    let static_expressions: Vec<&Expression> = visible
        .iter()
        .copied()
        .filter(|expression| is_sound_page || !expression.animated)
        .collect();
    let animated_expressions: Vec<&Expression> = visible
        .iter()
        .copied()
        .filter(|expression| !is_sound_page && expression.animated)
        .collect();

    let permissions = space_id
        .as_deref()
        .map(|space_id| state.own_space_permissions(space_id));
    let can_upload = permissions.is_none_or(|permissions| {
        has_permission(permissions, PERMISSION_MANAGE_EXPRESSIONS)
            || has_permission(permissions, PERMISSION_CREATE_EXPRESSIONS)
    });
    let can_manage = permissions
        .is_none_or(|permissions| has_permission(permissions, PERMISSION_MANAGE_EXPRESSIONS));
    let is_author =
        |expression: &Expression| account_id.is_some() && expression.author_id == account_id;
    let can_delete = |expression: &Expression| can_manage || is_author(expression);
    let can_edit = |expression: &Expression| can_manage || (is_author(expression) && can_upload);
    let is_full = all.len() >= limit;
    let muted = cx.theme().typography.colors.muted;

    let row = RowContext {
        ui: &ui,
        editor,
        rest,
        state,
        show_author: space_id.is_some(),
        can_edit: &can_edit,
        can_delete: &can_delete,
    };
    let body: Vec<AnyElement> = if all.is_empty() || visible.is_empty() {
        let message = if is_sound_page && loading_sounds {
            t("settings:expressions.loadingSounds")
        } else if all.is_empty() {
            t(text.empty_key)
        } else {
            t("settings:expressions.noMatch")
        };
        vec![
            settings_card(cx)
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .text_center()
                        .py(theme_spacing(6.0))
                        .child(message),
                )
                .into_any_element(),
        ]
    } else {
        [
            expression_section(&row, t(text.static_title_key), &static_expressions, cx),
            expression_section(&row, t(text.animated_title_key), &animated_expressions, cx),
        ]
        .into_iter()
        .flatten()
        .collect()
    };
    let usage = format!(
        "{} {}",
        t(text.formats_key),
        t_args(
            "settings:expressions.usage",
            &[
                ("used", &all.len().to_string()),
                ("limit", &limit.to_string()),
            ],
        )
    );

    let upload_button = can_upload.then(|| {
        let upload_editor = editor.clone();
        let upload_space_id = space_id.clone();
        div().flex_none().child(
            Button::new(
                SharedString::from(format!("expression-upload-{expression_type}")),
                t(text.upload_key),
                ButtonProps {
                    color: Color::Primary.into(),
                    disabled: is_full,
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                pick_file(
                    upload_editor.clone(),
                    expression_type,
                    upload_space_id.clone(),
                    cx,
                )
            }),
        )
    });

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(3.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(3.0))
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(
                            SharedString::from(format!("expression-search-{expression_type}")),
                            &search,
                            InputProps {
                                full_width: true,
                                ..InputProps::default()
                            },
                        )
                        .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                    ),
                )
                .children(upload_button),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(usage),
        )
        .children(body)
        .into_any_element()
}

pub fn render_page_editor(
    editor: &Entity<ExpressionsPageState>,
    client_state: &Entity<ClientState>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let target = editor.read(cx).editor.clone()?;
    let close_editor = editor.clone();
    Some(expression_editor_modal(
        target,
        rest.clone(),
        client_state.clone(),
        Rc::new(move |_window, cx| {
            close_editor.update(cx, |state, cx| {
                state.editor = None;
                cx.notify();
            });
        }),
        window,
        cx,
    ))
}
