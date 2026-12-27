use mutualzz_i18n::t;
use mutualzz_ui::FocusOnMouseDown;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable, FontWeight, ObjectFit, SharedString,
    Subscription, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::datetime_local::{iso_string, parse_datetime_local};
use mutualzz_client::markdown::emoticon_conversion;
use mutualzz_client::posts::{
    MAX_POST_FILES, MAX_POST_STICKERS, format_bytes, is_accepted_post_file, post_file_mime,
};
use mutualzz_client::query::QueryOptions;
use mutualzz_client::upload_quota::{
    UPLOAD_QUOTA_QUERY, UPLOAD_QUOTA_STALE_TIME, UploadQuota, UploadQuotaLine, upload_quota_key,
};
use mutualzz_protocol::Expression;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DateTimeInputEvent, DateTimeInputState,
    IconButton, IconButtonProps, InputState, InputStateEvent, PaperProps, PastedFilesEvent,
    StyledTypography, Tooltip, TooltipPlacement,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole,
    theme_spacing, with_alpha,
};

use crate::components::expression::expression_picker_trigger::{
    ExpressionPickerTrigger, ExpressionPickerTriggerEvent,
};
use crate::components::icon_button;
use crate::components::markdown::hover_toolbar::HoverToolbar;
use crate::components::markdown::markdown_input::element::MarkdownInputElements;
use crate::components::paper::{self, paper};
use crate::components::profile::editor::profile_editor_page::MessagesPatcher;
use crate::components::tooltip;
use crate::components::user::user_avatar::user_avatar;
use crate::stores::{account_settings_store, post_store, query_client};

const SMALL_ICON_SIZE: f32 = 16.0;
const COMPOSER_ELEVATION: i8 = 1;
const COMPOSER_ELEVATION_EMBOSSED: i8 = 5;
const COMPOSER_RADIUS: f32 = 12.0;
const DIVIDER_ALPHA: u8 = 16;
const AVATAR_SIZE: f32 = 36.0;
const INPUT_PADDING_EM: f32 = 0.25;
const STICKER_SIZE: u32 = 80;
const REMOVE_STICKER_OFFSET: f32 = -4.0;
const FILE_PREVIEW_SIZE: f32 = 64.0;
const FILE_RADIUS: f32 = 8.0;
const FILE_CARD_MIN_WIDTH: f32 = 120.0;
const FILE_CARD_MAX_WIDTH: f32 = 160.0;
const FILE_ICON_SIZE: f32 = 16.0;
const FILE_ROW_BOTTOM_PADDING: f32 = 1.0;
const REMOVE_FILE_BUTTON_SIZE: f32 = 16.0;
const REMOVE_FILE_RIGHT: f32 = -2.0;
const SCHEDULE_INPUT_PADDING_Y: f32 = 6.0;
const SCHEDULE_INPUT_PADDING_X: f32 = 10.0;
const SCHEDULE_INPUT_RADIUS: f32 = 6.0;

fn minute_now() -> chrono::NaiveDateTime {
    use chrono::Timelike;
    let now = chrono::Local::now().naive_local();
    now.with_second(0)
        .and_then(|now| now.with_nanosecond(0))
        .unwrap_or(now)
}

fn local_to_utc(value: chrono::NaiveDateTime) -> Option<chrono::DateTime<chrono::Utc>> {
    parse_datetime_local(&value.format("%Y-%m-%dT%H:%M").to_string())
}

pub enum PostComposerEvent {
    Posted,
}

struct ComposerFile {
    path: PathBuf,
    name: String,
    size: u64,
    is_image: bool,
}

pub struct PostComposer {
    rest: RestClient,
    client_state: Entity<mutualzz_client::ClientState>,
    patch_messages: MessagesPatcher,
    input: Entity<InputState>,
    schedule_input: Entity<DateTimeInputState>,
    hover_toolbar: Entity<HoverToolbar>,
    emoji_autocomplete: Entity<crate::components::emoji_autocomplete::EmojiAutocomplete>,
    expression_trigger: Entity<ExpressionPickerTrigger>,
    composer_snapshot: String,
    files: Vec<ComposerFile>,
    stickers: Vec<Expression>,
    show_scheduler: bool,
    mark_nsfw: bool,
    pending: bool,
    _subscriptions: [Subscription; 4],
}

impl EventEmitter<PostComposerEvent> for PostComposer {}

impl PostComposer {
    pub fn new(
        rest: RestClient,
        client_state: Entity<mutualzz_client::ClientState>,
        patch_messages: MessagesPatcher,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let atoms: Rc<dyn mutualzz_ui::InputAtoms> = Rc::new(MarkdownInputElements::new(
            rest.clone(),
            Rc::new(|_user_id: &str, _cx: &App| None),
            Rc::new(|_role_id: &str, _cx: &App| None),
        ));
        let input = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(t("chat:feed.composer.placeholder"))
                .with_atoms(atoms)
                .with_multiline(1, None)
                .with_pasted_files()
        });
        let schedule_input = cx.new(|cx| {
            DateTimeInputState::new("post-composer-schedule-input", cx).with_min(Some(minute_now()))
        });
        let emoji_autocomplete = {
            let input = input.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                crate::components::emoji_autocomplete::EmojiAutocomplete::new(
                    input,
                    client_state,
                    rest,
                    None,
                    false,
                    cx,
                )
            })
        };
        let hover_toolbar = {
            let input = input.clone();
            cx.new(|cx| HoverToolbar::new(input, cx))
        };
        let expression_trigger = {
            let input = input.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                ExpressionPickerTrigger::new(
                    "post-composer-expressions",
                    input,
                    rest,
                    client_state,
                    cx,
                )
            })
        };
        let input_subscription = cx.subscribe_in(
            &input,
            window,
            |composer, input, event: &InputStateEvent, window, cx| match event {
                InputStateEvent::Edited => {
                    composer.convert_emoticons(input, window, cx);
                    cx.notify();
                }
            },
        );
        let paste_subscription =
            cx.subscribe(&input, |composer, _input, event: &PastedFilesEvent, cx| {
                composer.add_pasted_files(event.0.clone(), cx)
            });
        let schedule_subscription = cx.subscribe(
            &schedule_input,
            |_composer, _input, _event: &DateTimeInputEvent, cx| cx.notify(),
        );
        let trigger_subscription = cx.subscribe_in(
            &expression_trigger,
            window,
            |composer, _trigger, event: &ExpressionPickerTriggerEvent, window, cx| match event {
                ExpressionPickerTriggerEvent::Gif(url) => composer.insert_gif(url, window, cx),
                ExpressionPickerTriggerEvent::Sticker(sticker) => {
                    composer.select_sticker(sticker.clone(), cx)
                }
                ExpressionPickerTriggerEvent::ToggleFavoriteGif(entry) => {
                    let current = account_settings_store::messages(cx).favorite_gifs.clone();
                    let next = mutualzz_client::toggle_favorite_gif(&current, entry);
                    (composer.patch_messages)(
                        mutualzz_protocol::MessagePreferencesPatch {
                            favorite_gifs: Some(next),
                            ..mutualzz_protocol::MessagePreferencesPatch::default()
                        },
                        cx,
                    );
                }
            },
        );
        Self {
            rest,
            client_state,
            patch_messages,
            input,
            schedule_input,
            hover_toolbar,
            emoji_autocomplete,
            expression_trigger,
            composer_snapshot: String::new(),
            files: Vec::new(),
            stickers: Vec::new(),
            show_scheduler: false,
            mark_nsfw: false,
            pending: false,
            _subscriptions: [
                input_subscription,
                paste_subscription,
                schedule_subscription,
                trigger_subscription,
            ],
        }
    }

    fn convert_emoticons(
        &mut self,
        input: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let conversion = {
            let state = input.read(cx);
            let caret = state.selected_range();
            let conversion = (caret.is_empty()
                && account_settings_store::privacy(cx).convert_emoticons)
                .then(|| emoticon_conversion(&self.composer_snapshot, state.text(), caret.end))
                .flatten();
            self.composer_snapshot = state.text().to_owned();
            conversion
        };
        let Some(conversion) = conversion else {
            return;
        };
        input.update(cx, |input, cx| {
            input.replace_range(conversion.range, &conversion.replacement, window, cx);
        });
        self.composer_snapshot = input.read(cx).text().to_owned();
    }

    pub fn add_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let incoming: Vec<ComposerFile> = paths
            .into_iter()
            .filter_map(|path| {
                let size = std::fs::metadata(&path).ok()?.len();
                let mime = post_file_mime(&path);
                if !is_accepted_post_file(mime.as_deref(), size) {
                    return None;
                }
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default()
                    .to_owned();
                Some(ComposerFile {
                    is_image: mime.is_some_and(|mime| mime.starts_with("image/")),
                    path,
                    name,
                    size,
                })
            })
            .collect();
        if incoming.is_empty() {
            return;
        }
        self.files.extend(incoming);
        self.files.truncate(MAX_POST_FILES);
        self.ensure_upload_quota(cx);
        cx.notify();
    }

    fn ensure_upload_quota(&self, cx: &mut Context<Self>) {
        if self.files.is_empty() {
            return;
        }
        let rest = self.rest.clone();
        query_client::ensure(
            &upload_quota_key(None),
            QueryOptions {
                stale_time: UPLOAD_QUOTA_STALE_TIME,
                ..QueryOptions::default()
            },
            move || {
                let rest = rest.clone();
                async move { rest.upload_quota(None).await }
            },
            cx,
        );
    }

    fn upload_quota_line(&self, cx: &App) -> Option<UploadQuotaLine> {
        if self.files.is_empty() {
            return None;
        }
        let selected_bytes = self.files.iter().map(|file| file.size).sum();
        query_client::data::<UploadQuota>(&upload_quota_key(None), cx)?
            .composer_line(selected_bytes)
    }

    fn add_pasted_files(&mut self, files: Vec<mutualzz_ui::PastedFile>, cx: &mut Context<Self>) {
        let resolving =
            cx.background_spawn(
                async move { crate::utils::pasted_files::resolve_pasted_files(files) },
            );
        cx.spawn(async move |composer, cx| {
            let paths = resolving.await;
            let _ = composer.update(cx, |composer, cx| composer.add_files(paths, cx));
        })
        .detach();
    }

    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |composer, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let _ = composer.update(cx, |composer, cx| composer.add_files(paths, cx));
        })
        .detach();
    }

    fn select_sticker(&mut self, sticker: Expression, cx: &mut Context<Self>) {
        if self
            .stickers
            .iter()
            .any(|existing| existing.id == sticker.id)
            || self.stickers.len() >= MAX_POST_STICKERS
        {
            return;
        }
        self.stickers.push(sticker);
        cx.notify();
    }

    fn insert_gif(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input_focus = self.input.focus_handle(cx);
        window.focus(&input_focus, cx);
        self.input.update(cx, |input, cx| {
            let length = input.text().len();
            let needs_space =
                !input.text().is_empty() && !input.text().ends_with(char::is_whitespace);
            let inserted = format!("{}{url}", if needs_space { " " } else { "" });
            input.replace_range(length..length, &inserted, window, cx);
        });
    }

    fn scheduled_value(&self, cx: &App) -> Option<chrono::NaiveDateTime> {
        self.schedule_input.read(cx).value()
    }

    fn can_submit(&self, cx: &App) -> bool {
        let has_content = !self.input.read(cx).text().trim().is_empty()
            || !self.files.is_empty()
            || !self.stickers.is_empty();
        let schedule_valid = self.scheduled_value(cx).is_none_or(|scheduled| {
            local_to_utc(scheduled).is_some_and(|scheduled_for| scheduled_for > chrono::Utc::now())
        });
        let over_upload_quota = self.upload_quota_line(cx).is_some_and(|line| line.over);
        has_content && !self.pending && schedule_valid && !over_upload_quota
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_submit(cx) {
            return;
        }
        let content = self.input.read(cx).text().trim().to_owned();
        let paths: Vec<PathBuf> = self.files.iter().map(|file| file.path.clone()).collect();
        let had_files = !paths.is_empty();
        let scheduled_for = self
            .scheduled_value(cx)
            .and_then(local_to_utc)
            .map(iso_string);
        let expression_ids: Vec<String> = self
            .stickers
            .iter()
            .map(|sticker| sticker.id.clone())
            .collect();
        let nsfw = self.mark_nsfw && self.client_state.read(cx).nsfw_enabled;
        self.pending = true;
        cx.notify();
        let task = post_store::create_post(
            content,
            paths,
            scheduled_for,
            expression_ids,
            nsfw,
            &self.rest,
            cx,
        );
        let window_handle = window.window_handle();
        cx.spawn(async move |composer, cx| {
            let created = task.await;
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = composer.update(cx, |composer, cx| {
                    composer.pending = false;
                    if created {
                        if had_files {
                            query_client::invalidate(&[UPLOAD_QUOTA_QUERY], cx);
                        }
                        composer.files.clear();
                        composer.stickers.clear();
                        composer.show_scheduler = false;
                        composer.mark_nsfw = false;
                        composer
                            .schedule_input
                            .update(cx, |input, cx| input.set_value(None, cx));
                        composer
                            .input
                            .update(cx, |input, cx| input.clear(window, cx));
                        cx.emit(PostComposerEvent::Posted);
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn remove_button(
        &self,
        id: String,
        label: &str,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            tooltip::props(label),
        )
        .child(
            IconButton::new(
                SharedString::from(id),
                Icon::new(IconName::X),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    ..icon_button::default_props(cx)
                },
            )
            .on_click(cx.listener(move |composer, _event, _window, cx| on_click(composer, cx))),
        )
        .into_any_element()
    }

    fn sticker_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.stickers.is_empty() {
            return None;
        }
        let surface = cx.theme().colors.surface.solid();
        let stickers: Vec<AnyElement> = self
            .stickers
            .iter()
            .map(|sticker| {
                let sticker_id = sticker.id.clone();
                let remove = self.remove_button(
                    format!("post-composer-remove-sticker-{}", sticker.id),
                    &t("chat:composer.removeSticker"),
                    move |composer, cx| {
                        composer.stickers.retain(|sticker| sticker.id != sticker_id);
                        cx.notify();
                    },
                    cx,
                );
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        img(self.rest.sticker_url(sticker, STICKER_SIZE))
                            .size(px(STICKER_SIZE as f32))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(REMOVE_STICKER_OFFSET))
                            .right(px(REMOVE_STICKER_OFFSET))
                            .child(remove),
                    )
                    .into_any_element()
            })
            .collect();
        Some(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(1.0))
                .border_b_1()
                .border_color(surface)
                .pb(theme_spacing(1.5))
                .children(stickers)
                .into_any_element(),
        )
    }

    fn file_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.files.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        let items: Vec<AnyElement> = self
            .files
            .iter()
            .enumerate()
            .map(|(index, file)| {
                let preview = if file.is_image {
                    paper(paper::default_props(), cx)
                        .rounded(px(FILE_RADIUS))
                        .size(px(FILE_PREVIEW_SIZE))
                        .overflow_hidden()
                        .child(
                            crate::utils::local_image::resource_img(file.path.clone())
                                .rounded(px(FILE_RADIUS))
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                        .into_any_element()
                } else {
                    paper(
                        PaperProps {
                            elevation: paper::embossed(
                                COMPOSER_ELEVATION_EMBOSSED,
                                COMPOSER_ELEVATION,
                            ),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(0.5))
                    .p(theme_spacing(0.75))
                    .rounded(px(FILE_RADIUS))
                    .min_w(px(FILE_CARD_MIN_WIDTH))
                    .max_w(px(FILE_CARD_MAX_WIDTH))
                    .h_full()
                    .child(
                        div().flex_none().child(
                            Icon::new(IconName::File)
                                .size(px(FILE_ICON_SIZE))
                                .text_color(theme.colors.info),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(file.name.clone()),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(theme.typography.colors.muted)
                                    .child(format_bytes(file.size)),
                            ),
                    )
                    .into_any_element()
                };
                let remove = Tooltip::new(
                    SharedString::from(format!("post-composer-remove-file-tooltip-{index}")),
                    tooltip::props(t("chat:composer.removeAttachment")),
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("post-composer-remove-file-{index}")),
                        Icon::new(IconName::X),
                        IconButtonProps {
                            variant: Variant::Solid,
                            color: ButtonColor::from(Color::Danger),
                            size: SizeValue::Size(Size::Sm),
                            padding: px((REMOVE_FILE_BUTTON_SIZE - SMALL_ICON_SIZE) / 2.0),
                            ..IconButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(
                        move |composer, _event, _window, cx| {
                            if index < composer.files.len() {
                                composer.files.remove(index);
                                cx.notify();
                            }
                        },
                    )),
                );
                div()
                    .relative()
                    .flex_none()
                    .child(preview)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .right(px(REMOVE_FILE_RIGHT))
                            .child(remove),
                    )
                    .into_any_element()
            })
            .collect();
        Some(
            div()
                .id("post-composer-files")
                .flex()
                .flex_row()
                .gap(theme_spacing(2.5))
                .overflow_x_scroll()
                .pb(theme_spacing(FILE_ROW_BOTTOM_PADDING))
                .children(items)
                .into_any_element(),
        )
    }

    fn scheduler_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.show_scheduler {
            return None;
        }
        let surface = cx.theme().colors.surface.solid();
        let has_value = self.scheduled_value(cx).is_some();
        let clear = has_value.then(|| {
            Tooltip::new(
                "post-composer-clear-schedule-tooltip",
                tooltip::props(t("chat:feed.composer.clearScheduledTime")),
            )
            .child(
                IconButton::new(
                    "post-composer-clear-schedule",
                    Icon::new(IconName::X),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(cx.listener(|composer, _event, _window, cx| {
                    composer
                        .schedule_input
                        .update(cx, |input, cx| input.set_value(None, cx));
                    cx.notify();
                })),
            )
        });
        Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .py(px(SCHEDULE_INPUT_PADDING_Y))
                        .px(px(SCHEDULE_INPUT_PADDING_X))
                        .rounded(px(SCHEDULE_INPUT_RADIUS))
                        .border_1()
                        .border_color(surface)
                        .focus_on_mouse_down(self.schedule_input.read(cx).focus_handle(cx))
                        .child(self.schedule_input.clone()),
                )
                .children(clear)
                .into_any_element(),
        )
    }

    fn action_button(
        &self,
        id: &'static str,
        label: &str,
        icon: Icon,
        disabled: bool,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            mutualzz_ui::TooltipProps {
                placement: TooltipPlacement::Bottom,
                ..tooltip::props(label)
            },
        )
        .child(
            IconButton::new(
                id,
                icon,
                IconButtonProps {
                    disabled,
                    ..icon_button::default_props(cx)
                },
            )
            .on_click(
                cx.listener(move |composer, _event, window, cx| on_click(composer, window, cx)),
            ),
        )
        .into_any_element()
    }

    fn nsfw_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.client_state.read(cx).nsfw_enabled {
            return None;
        }
        let label = if self.mark_nsfw {
            t("chat:feed.composer.markedNsfw")
        } else {
            t("chat:feed.composer.markNsfw")
        };
        let default_props = icon_button::default_props(cx);
        Some(
            Tooltip::new(
                "post-composer-nsfw-tooltip",
                mutualzz_ui::TooltipProps {
                    placement: TooltipPlacement::Bottom,
                    ..tooltip::props(&label)
                },
            )
            .child(
                IconButton::new(
                    "post-composer-nsfw",
                    Icon::new(IconName::WarningCircle).weight(if self.mark_nsfw {
                        Weight::Fill
                    } else {
                        Weight::Regular
                    }),
                    IconButtonProps {
                        color: if self.mark_nsfw {
                            ButtonColor::from(Color::Danger)
                        } else {
                            default_props.color
                        },
                        ..default_props
                    },
                )
                .on_click(cx.listener(|composer, _event, _window, cx| {
                    composer.mark_nsfw = !composer.mark_nsfw;
                    cx.notify();
                })),
            )
            .into_any_element(),
        )
    }
}

impl Render for PostComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let account = self.client_state.read(cx).current_user.clone();
        let avatar = user_avatar(account.as_ref(), &self.rest, AVATAR_SIZE, false, cx);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let stickers = self.sticker_row(cx);
        let files = self.file_row(cx);
        let upload_quota = self.upload_quota_line(cx).map(|line| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(if line.over {
                    cx.theme().colors.danger
                } else {
                    cx.theme().typography.colors.muted
                })
                .child(line.text)
        });
        let scheduler = self.scheduler_row(cx);
        let can_submit = self.can_submit(cx);
        let has_schedule = self.scheduled_value(cx).is_some();
        self.schedule_input
            .update(cx, |input, cx| input.set_min(Some(minute_now()), cx));
        let add_media = self.action_button(
            "post-composer-add-media",
            &t("chat:feed.composer.addMedia"),
            Icon::new(IconName::Image),
            self.files.len() >= MAX_POST_FILES,
            |composer, _window, cx| composer.pick_files(cx),
            cx,
        );
        let schedule = self.action_button(
            "post-composer-schedule",
            &t("chat:feed.composer.schedulePost"),
            Icon::new(IconName::CalendarPlus).weight(if self.show_scheduler {
                Weight::Fill
            } else {
                Weight::Regular
            }),
            false,
            |composer, _window, cx| {
                composer.show_scheduler = !composer.show_scheduler;
                cx.notify();
            },
            cx,
        );
        let view_scheduled = self.action_button(
            "post-composer-view-scheduled",
            &t("chat:feed.composer.viewScheduled"),
            Icon::new(IconName::Calendar),
            false,
            |_composer, window, cx| {
                crate::routes::authenticated::open_inbox(
                    crate::components::notification_center::inbox_parts::InboxTab::Scheduled,
                    window,
                    cx,
                )
            },
            cx,
        );
        let nsfw_button = self.nsfw_button(cx);
        let divider = with_alpha(cx.theme().colors.neutral, DIVIDER_ALPHA);
        paper(
            PaperProps {
                elevation: paper::embossed(COMPOSER_ELEVATION_EMBOSSED, COMPOSER_ELEVATION),
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .p(theme_spacing(3.0))
        .gap(theme_spacing(2.5))
        .w_full()
        .rounded(px(COMPOSER_RADIUS))
        .children(stickers)
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(theme_spacing(2.0))
                .child(avatar)
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p(font_size * INPUT_PADDING_EM)
                                .focus_on_mouse_down(self.input.read(cx).focus_handle(cx))
                                .child(self.input.clone()),
                        )
                        .child(self.expression_trigger.clone()),
                ),
        )
        .children(files)
        .children(upload_quota)
        .children(scheduler)
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap(theme_spacing(2.5))
                .pt(theme_spacing(2.0))
                .border_t_1()
                .border_color(divider)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(add_media)
                        .child(schedule)
                        .child(view_scheduled)
                        .children(nsfw_button),
                )
                .child(
                    Button::new(
                        "post-composer-submit",
                        if has_schedule {
                            t("chat:feed.composer.schedule")
                        } else {
                            t("chat:feed.composer.post")
                        },
                        ButtonProps {
                            color: ButtonColor::from(Color::Success),
                            disabled: !can_submit,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|composer, _event, window, cx| {
                        composer.submit(window, cx);
                    })),
                ),
        )
        .child(self.hover_toolbar.clone())
        .child(self.emoji_autocomplete.clone())
    }
}
