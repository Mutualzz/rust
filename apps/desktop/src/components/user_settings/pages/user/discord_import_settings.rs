use mutualzz_i18n::{t, t_args, t_count};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, FontWeight, Global, Hsla, ObjectFit,
    SharedString, Subscription, Task, Window, div, img, prelude::*, px, rgb, rgba,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::discord_import::{
    CHANNEL_TYPE_FORUM, CHANNEL_TYPE_VOICE, IMPORT_STAGES, ImportPreview, ImportProgress,
    ImportProgressPayload, ImportResult, ImportSelection, PreviewChannel, PreviewImage,
    SPACE_NAME_MAX_LENGTH, SelectionKind, StageProgress, active_stage, category_partial,
    default_space_name, overall_percent, selected_channel_count, stage_done, total_channel_count,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, CircularProgress,
    CircularProgressProps, DividerProps, Input, InputProps, InputState, InputStateEvent,
    LinearProgress, LinearProgressLength, LinearProgressProps, PaperProps, PaperVariant, Select,
    SelectOption, SelectProps, StyledTypography, Tooltip, divider,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, theme_spacing,
};

use crate::components::button;
use crate::components::friends::add_friend_tab::INVITE_URL_PREFIX;
use crate::components::paper::{self, paper};
use crate::components::settings::settings_card::settings_card;
use crate::components::tooltip;
use crate::stores::gateway_requests::ProgressListener;
use crate::stores::oauth_verifier_store;

const SUCCESS_COLOR: u32 = 0x3ba55d;

const STEP_ICON_SIZE: f32 = 28.0;
const STEP_DISABLED_OPACITY: f32 = 0.5;
const STAT_RADIUS: f32 = 8.0;
const STAT_MIN_WIDTH: f32 = 100.0;
const STAT_ICON_SIZE: f32 = 18.0;
const PANEL_RADIUS: f32 = 10.0;
const PANEL_MIN_WIDTH: f32 = 260.0;
const CHANNEL_LIST_MAX_HEIGHT: f32 = 320.0;
const CHANNEL_ICON_SIZE: f32 = 16.0;
const BADGE_ICON_SIZE: f32 = 11.0;
const BADGE_RADIUS: f32 = 4.0;
const BADGE_OPACITY: f32 = 0.75;
const UNCHECKED_OPACITY: f32 = 0.5;
const ROLE_LIST_MAX_HEIGHT: f32 = 140.0;
const ROLE_DOT_SIZE: f32 = 10.0;
const ROLE_FALLBACK_COLOR: u32 = 0x99aab5;
const ROLE_BORDER: u32 = 0x7f7f7f59;
const ROLE_UNCHECKED_OPACITY: f32 = 0.4;
const IMAGE_GRID_MAX_HEIGHT: f32 = 160.0;
const IMAGE_PADDING: f32 = 1.0;
const IMAGE_RADIUS: f32 = 8.0;
const IMAGE_HOVER: u32 = 0x7f7f7f26;
const IMAGE_UNCHECKED_OPACITY: f32 = 0.25;
const EMOJI_SIZE: f32 = 28.0;
const STICKER_SIZE: f32 = 56.0;
const GUILD_ICON_SIZE: f32 = 44.0;
const GUILD_ICON_RADIUS: f32 = 14.0;
const LOCKED_OPACITY: f32 = 0.6;
const PROGRESS_ICON_SIZE: f32 = 18.0;
const PROGRESS_IDLE_OPACITY: f32 = 0.4;
const DIVIDER_OPACITY: f32 = 0.35;
const ALERT_ICON_SIZE: f32 = 20.0;
const SUCCESS_ICON_SIZE: f32 = 22.0;
const COPIED_RESET: Duration = Duration::from_secs(2);
const NEW_SPACE_TARGET: &str = "new";

#[derive(Clone)]
struct ImportTarget {
    id: String,
    name: String,
    expression_count: usize,
}

#[derive(Default)]
pub struct PendingDiscordImport(Option<String>);

impl Global for PendingDiscordImport {}

pub fn set_pending_guild(guild_id: String, cx: &mut App) {
    cx.set_global(PendingDiscordImport(Some(guild_id)));
}

pub fn has_pending_guild(cx: &App) -> bool {
    cx.try_global::<PendingDiscordImport>()
        .is_some_and(|pending| pending.0.is_some())
}

fn take_pending_guild(cx: &mut App) -> Option<String> {
    cx.try_global::<PendingDiscordImport>()?.0.as_ref()?;
    cx.global_mut::<PendingDiscordImport>().0.take()
}

pub type RunDiscordImport = Rc<
    dyn Fn(
        serde_json::Value,
        ProgressListener,
        &mut App,
    ) -> Task<Result<serde_json::Value, String>>,
>;
pub type OpenImportedSpace = Rc<dyn Fn(String, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct DiscordImportData {
    pub state: Entity<ClientState>,
    pub rest: RestClient,
    pub run_import: RunDiscordImport,
    pub open_space: Option<OpenImportedSpace>,
}

pub struct DiscordImportState {
    rest: RestClient,
    guild_id: String,
    space_name: Entity<InputState>,
    import_target: Option<String>,
    preview: Option<ImportPreview>,
    selection: Option<ImportSelection>,
    preview_error: Option<String>,
    import_error: Option<String>,
    import_result: Option<ImportResult>,
    progress: ImportProgress,
    invite_copied: bool,
    authorizing: bool,
    previewing: bool,
    importing: bool,
    _subscription: Subscription,
}

impl DiscordImportState {
    fn new(rest: RestClient, cx: &mut Context<Self>) -> Self {
        let space_name = cx.new(|cx| {
            InputState::new(cx)
                .with_max_length(SPACE_NAME_MAX_LENGTH)
                .with_placeholder(t("settings:discordImport.spaceNamePlaceholder"))
        });
        let subscription = cx.subscribe(
            &space_name,
            |state, _input, _event: &InputStateEvent, cx| {
                state.import_error = None;
                cx.notify();
            },
        );
        Self {
            rest,
            guild_id: String::new(),
            space_name,
            import_target: None,
            preview: None,
            selection: None,
            preview_error: None,
            import_error: None,
            import_result: None,
            progress: ImportProgress::new(),
            invite_copied: false,
            authorizing: false,
            previewing: false,
            importing: false,
            _subscription: subscription,
        }
    }

    fn selection_locked(&self) -> bool {
        self.importing || self.import_result.is_some()
    }

    fn authorize(&mut self, cx: &mut Context<Self>) {
        self.authorizing = true;
        self.preview_error = None;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.discord_import_url().await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.authorizing = false;
                match result {
                    Ok(start) => oauth_verifier_store::open_sign_in(&start, cx),
                    Err(error) => state.preview_error = Some(error.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn load_preview(&mut self, guild_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.previewing = true;
        cx.notify();
        let rest = self.rest.clone();
        let preview_guild_id = guild_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.discord_import_preview(&preview_guild_id).await
        });
        cx.spawn_in(window, async move |state, cx| {
            let result = request.await;
            let _ = state.update_in(cx, |state, window, cx| {
                if state.guild_id != guild_id {
                    return;
                }
                state.previewing = false;
                match result {
                    Ok(preview) => {
                        state.selection = Some(ImportSelection::everything(&preview));
                        state.preview_error = None;
                        state.import_error = None;
                        state.import_result = None;
                        if state.space_name.read(cx).text().trim().is_empty() {
                            let name = default_space_name(&preview.guild.name);
                            state
                                .space_name
                                .update(cx, |input, cx| input.set_content(name, window, cx));
                        }
                        state.preview = Some(preview);
                    }
                    Err(error) => {
                        state.preview = None;
                        state.selection = None;
                        state.preview_error = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn take_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(guild_id) = take_pending_guild(cx) else {
            return;
        };
        self.reset(window, cx);
        self.guild_id = guild_id.clone();
        self.load_preview(guild_id, window, cx);
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guild_id.clear();
        self.space_name
            .update(cx, |input, cx| input.set_content("", window, cx));
        self.import_target = None;
        self.preview = None;
        self.selection = None;
        self.preview_error = None;
        self.import_error = None;
        self.import_result = None;
        self.progress = ImportProgress::new();
        cx.notify();
    }

    fn select_target(&mut self, value: SharedString, cx: &mut Context<Self>) {
        self.import_target = (value.as_ref() != NEW_SPACE_TARGET).then(|| value.to_string());
        self.import_error = None;
        cx.notify();
    }

    fn run_import(
        &mut self,
        run_import: RunDiscordImport,
        target_space_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(selection) = self.selection.as_ref() else {
            self.import_error = Some(t("settings:discordImport.failed"));
            cx.notify();
            return;
        };
        let ids = |set: &std::collections::HashSet<String>| set.iter().cloned().collect::<Vec<_>>();
        let mut fields = serde_json::json!({
            "guildId": self.guild_id.trim(),
            "channelIds": ids(&selection.channels),
            "roleIds": ids(&selection.roles),
            "emojiIds": ids(&selection.emojis),
            "stickerIds": ids(&selection.stickers),
        });
        match target_space_id {
            Some(target_space_id) => fields["targetSpaceId"] = target_space_id.into(),
            None => fields["spaceName"] = self.space_name.read(cx).text().trim().into(),
        }
        self.progress = ImportProgress::new();
        self.importing = true;
        cx.notify();
        let progress_state = cx.weak_entity();
        let on_progress: ProgressListener = Rc::new(move |data, cx| {
            let Ok(update) = serde_json::from_value::<ImportProgressPayload>(data.clone()) else {
                return;
            };
            let _ = progress_state.update(cx, |state, cx| {
                state.progress.insert(
                    update.stage,
                    StageProgress {
                        completed: update.completed,
                        total: update.total,
                    },
                );
                cx.notify();
            });
        });
        let request = run_import(fields, on_progress, cx);
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.importing = false;
                match result.and_then(|ack| {
                    serde_json::from_value::<ImportResult>(ack)
                        .map_err(|_| t("settings:discordImport.failed"))
                }) {
                    Ok(import_result) => {
                        state.import_result = Some(import_result);
                        state.import_error = None;
                    }
                    Err(message) => {
                        state.import_error = Some(if message.is_empty() {
                            t("settings:discordImport.failed")
                        } else {
                            message
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn copy_invite(&mut self, cx: &mut Context<Self>) {
        let Some(invite_code) = self
            .import_result
            .as_ref()
            .and_then(|result| result.invite_code.as_ref())
        else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(format!(
            "{INVITE_URL_PREFIX}/{invite_code}"
        )));
        self.invite_copied = true;
        cx.notify();
        cx.spawn(async move |state, cx| {
            cx.background_executor().timer(COPIED_RESET).await;
            let _ = state.update(cx, |state, cx| {
                state.invite_copied = false;
                cx.notify();
            });
        })
        .detach();
    }
}

fn text(level: TypographyLevel, content: impl Into<SharedString>) -> gpui::Div {
    div().typography(level).child(content.into())
}

fn muted_text(level: TypographyLevel, content: impl Into<SharedString>, cx: &App) -> gpui::Div {
    text(level, content).text_color(cx.theme().typography.colors.muted)
}

struct StepCardProps {
    step: usize,
    title: String,
    description: String,
    done: bool,
    disabled: bool,
    action: Option<AnyElement>,
    children: Option<AnyElement>,
}

fn step_card(props: StepCardProps, cx: &App) -> AnyElement {
    let marker = if props.done {
        Icon::new(IconName::CheckCircle)
            .weight(Weight::Fill)
            .size(px(STEP_ICON_SIZE))
            .text_color(rgb(SUCCESS_COLOR))
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(STEP_ICON_SIZE))
            .rounded_full()
            .border_2()
            .border_color(cx.theme().typography.colors.primary)
            .child(
                text(TypographyLevel::BodySm, props.step.to_string()).font_weight(FontWeight::BOLD),
            )
            .into_any_element()
    };
    settings_card(cx)
        .id(SharedString::from(format!(
            "discord-import-step-{}",
            props.step
        )))
        .transition_properties(
            &[gpui::TransitionProperty::Opacity],
            std::time::Duration::from_millis(150),
            gpui::css_ease,
        )
        .opacity(if props.disabled {
            STEP_DISABLED_OPACITY
        } else {
            1.0
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .min_w_0()
                        .child(marker)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.5))
                                .min_w_0()
                                .child(
                                    text(TypographyLevel::BodyMd, props.title)
                                        .font_weight(FontWeight::BOLD),
                                )
                                .child(muted_text(TypographyLevel::BodySm, props.description, cx)),
                        ),
                )
                .children(props.action),
        )
        .children(props.children)
        .into_any_element()
}

fn soft_paper(cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
}

fn preview_stat(
    icon: IconName,
    selected: usize,
    total: usize,
    label: &str,
    cx: &App,
) -> AnyElement {
    soft_paper(cx)
        .flex_col()
        .flex_1()
        .items_center()
        .gap(theme_spacing(0.5))
        .min_w(px(STAT_MIN_WIDTH))
        .rounded(px(STAT_RADIUS))
        .px(theme_spacing(2.0))
        .py(theme_spacing(1.5))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(Icon::new(icon).size(px(STAT_ICON_SIZE)))
                .child(
                    text(TypographyLevel::TitleMd, selected.to_string())
                        .font_weight(FontWeight::BOLD),
                )
                .when(selected != total, |row| {
                    row.child(muted_text(
                        TypographyLevel::BodyXs,
                        format!("/ {total}"),
                        cx,
                    ))
                }),
        )
        .child(muted_text(TypographyLevel::BodyXs, label, cx))
        .into_any_element()
}

fn selection_panel(
    state: &Entity<DiscordImportState>,
    kind: SelectionKind,
    title: &str,
    all_ids: Vec<String>,
    selected: usize,
    content: AnyElement,
    cx: &App,
) -> AnyElement {
    let total = all_ids.len();
    let toggle_state = state.clone();
    soft_paper(cx)
        .flex_col()
        .gap(theme_spacing(1.0))
        .rounded(px(PANEL_RADIUS))
        .px(theme_spacing(2.0))
        .py(theme_spacing(1.5))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(
                    text(TypographyLevel::BodySm, title)
                        .font_weight(FontWeight::BOLD)
                        .flex_1(),
                )
                .child(muted_text(
                    TypographyLevel::BodyXs,
                    format!("{selected}/{total}"),
                    cx,
                ))
                .child(
                    Button::new(
                        SharedString::from(format!("discord-import-toggle-{title}")),
                        if selected == total {
                            t("settings:discordImport.selectNone")
                        } else {
                            t("settings:discordImport.selectAll")
                        },
                        ButtonProps {
                            variant: Variant::Plain,
                            size: SizeValue::Size(Size::Sm),
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        let all_ids = all_ids.clone();
                        toggle_state.update(cx, |state, cx| {
                            let locked = state.selection_locked();
                            if let Some(selection) = state.selection.as_mut().filter(|_| !locked) {
                                let set = selection.set_mut(kind);
                                if selected == total {
                                    set.clear();
                                } else {
                                    *set = all_ids.into_iter().collect();
                                }
                            }
                            cx.notify();
                        });
                    }),
                ),
        )
        .child(content)
        .into_any_element()
}

fn channel_badge(icon: IconName, label: &str) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.25))
        .px(theme_spacing(0.75))
        .rounded(px(BADGE_RADIUS))
        .opacity(BADGE_OPACITY)
        .child(Icon::new(icon).size(px(BADGE_ICON_SIZE)))
        .child(text(TypographyLevel::BodyXs, label))
        .into_any_element()
}

fn channel_tree(
    state: &Entity<DiscordImportState>,
    preview: &ImportPreview,
    selection: &ImportSelection,
    cx: &App,
) -> AnyElement {
    let rows: Vec<AnyElement> = preview
        .channels
        .iter()
        .map(|channel| {
            let category = channel.is_category();
            let checked = selection.channels.contains(&channel.id);
            let partial = category_partial(preview, selection, channel);
            let toggle_state = state.clone();
            let toggle_channel: PreviewChannel = channel.clone();
            let name: SharedString = if category {
                channel.name.to_uppercase().into()
            } else {
                channel.name.clone().into()
            };
            let row = div()
                .id(SharedString::from(format!(
                    "discord-import-channel-{}",
                    channel.id
                )))
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .when(channel.parent_id.is_some(), |row| {
                    row.pl(theme_spacing(3.0))
                })
                .when(category, |row| row.pt(theme_spacing(1.0)))
                .opacity(if checked { 1.0 } else { UNCHECKED_OPACITY })
                .child(
                    Checkbox::new(
                        SharedString::from(format!("discord-import-check-{}", channel.id)),
                        CheckboxProps {
                            size: SizeValue::Size(Size::Sm),
                            checked,
                            indeterminate: partial,
                            ..CheckboxProps::default()
                        },
                    )
                    .on_change(move |_checked, _window, cx| {
                        let channel = toggle_channel.clone();
                        toggle_state.update(cx, |state, cx| {
                            let locked = state.selection_locked();
                            if let (Some(preview), Some(selection), false) =
                                (state.preview.as_ref(), state.selection.as_mut(), locked)
                            {
                                selection.toggle_channel(preview, &channel);
                            }
                            cx.notify();
                        });
                    }),
                )
                .when(!category, |row| {
                    row.child(
                        Icon::new(match channel.channel_type {
                            Some(CHANNEL_TYPE_VOICE) => IconName::SpeakerHigh,
                            Some(CHANNEL_TYPE_FORUM) => IconName::ChatsTeardrop,
                            _ => IconName::Hash,
                        })
                        .size(px(CHANNEL_ICON_SIZE)),
                    )
                })
                .child(if category {
                    muted_text(TypographyLevel::BodyXs, name, cx)
                        .font_weight(FontWeight::BOLD)
                        .letter_spacing(gpui::px(0.4))
                } else {
                    text(TypographyLevel::BodySm, name)
                })
                .when(channel.is_private, |row| {
                    row.child(channel_badge(
                        IconName::LockSimple,
                        &t("settings:discordImport.private"),
                    ))
                })
                .when(channel.nsfw, |row| {
                    row.child(channel_badge(
                        IconName::WarningCircle,
                        &t("settings:discordImport.nsfw"),
                    ))
                });
            match channel.topic.clone().filter(|topic| !topic.is_empty()) {
                Some(topic) => Tooltip::new(
                    SharedString::from(format!("discord-import-topic-{}", channel.id)),
                    tooltip::props(topic),
                )
                .child(row)
                .into_any_element(),
                None => row.into_any_element(),
            }
        })
        .collect();
    div()
        .id("discord-import-channels")
        .flex()
        .flex_col()
        .gap(theme_spacing(0.25))
        .max_h(px(CHANNEL_LIST_MAX_HEIGHT))
        .overflow_y_scroll()
        .pr(theme_spacing(1.0))
        .children(rows)
        .into_any_element()
}

fn image_grid(
    state: &Entity<DiscordImportState>,
    kind: SelectionKind,
    images: &[PreviewImage],
    selected: &std::collections::HashSet<String>,
    image_size: f32,
) -> AnyElement {
    let buttons: Vec<AnyElement> = images
        .iter()
        .map(|image| {
            let checked = selected.contains(&image.id);
            let toggle_state = state.clone();
            let toggle_id = image.id.clone();
            Tooltip::new(
                SharedString::from(format!("discord-import-image-tip-{}", image.id)),
                tooltip::props(format!(":{}:", image.name)),
            )
            .child(
                div()
                    .id(SharedString::from(format!(
                        "discord-import-image-{}",
                        image.id
                    )))
                    .flex()
                    .p(theme_spacing(IMAGE_PADDING))
                    .rounded(px(IMAGE_RADIUS))
                    .cursor_pointer()
                    .transition_properties(
                        &[gpui::TransitionProperty::Opacity],
                        std::time::Duration::from_millis(120),
                        gpui::css_ease,
                    )
                    .opacity(if checked {
                        1.0
                    } else {
                        IMAGE_UNCHECKED_OPACITY
                    })
                    .hover(|style| style.bg(rgba(IMAGE_HOVER)))
                    .on_click(move |_event, _window, cx| {
                        toggle_state.update(cx, |state, cx| {
                            let locked = state.selection_locked();
                            if let Some(selection) = state.selection.as_mut().filter(|_| !locked) {
                                selection.toggle(kind, &toggle_id);
                            }
                            cx.notify();
                        });
                    })
                    .child(
                        div().flex().size(px(image_size)).child(
                            img(image.url.clone())
                                .size_full()
                                .object_fit(ObjectFit::Contain)
                                .grayscale(!checked),
                        ),
                    ),
            )
            .into_any_element()
        })
        .collect();
    div()
        .id(SharedString::from(format!("discord-import-grid-{kind:?}")))
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(0.5))
        .max_h(px(IMAGE_GRID_MAX_HEIGHT))
        .overflow_y_scroll()
        .children(buttons)
        .into_any_element()
}

fn role_chips(
    state: &Entity<DiscordImportState>,
    preview: &ImportPreview,
    selection: &ImportSelection,
) -> AnyElement {
    let chips: Vec<AnyElement> = preview
        .roles
        .iter()
        .map(|role| {
            let checked = selection.roles.contains(&role.id);
            let toggle_state = state.clone();
            let toggle_id = role.id.clone();
            let dot: Hsla = role
                .color
                .as_deref()
                .and_then(mutualzz_ui_core::parse_css_color)
                .unwrap_or_else(|| rgb(ROLE_FALLBACK_COLOR).into());
            div()
                .id(SharedString::from(format!(
                    "discord-import-role-{}",
                    role.id
                )))
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .py(px(2.0))
                .px(theme_spacing(2.5))
                .rounded_full()
                .border_1()
                .border_color(rgba(ROLE_BORDER))
                .cursor_pointer()
                .transition_properties(
                    &[gpui::TransitionProperty::Opacity],
                    std::time::Duration::from_millis(120),
                    gpui::css_ease,
                )
                .opacity(if checked { 1.0 } else { ROLE_UNCHECKED_OPACITY })
                .on_click(move |_event, _window, cx| {
                    toggle_state.update(cx, |state, cx| {
                        let locked = state.selection_locked();
                        if let Some(selection) = state.selection.as_mut().filter(|_| !locked) {
                            selection.toggle(SelectionKind::Roles, &toggle_id);
                        }
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .flex_none()
                        .size(px(ROLE_DOT_SIZE))
                        .rounded_full()
                        .bg(dot),
                )
                .child(
                    text(TypographyLevel::BodyXs, role.name.clone())
                        .when(!checked, |label| label.line_through()),
                )
                .into_any_element()
        })
        .collect();
    div()
        .id("discord-import-roles")
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(0.75))
        .max_h(px(ROLE_LIST_MAX_HEIGHT))
        .overflow_y_scroll()
        .children(chips)
        .into_any_element()
}

fn progress_panel(progress: &ImportProgress, existing_space: bool, cx: &App) -> AnyElement {
    let percent = overall_percent(progress);
    let active = active_stage(progress);
    let muted = cx.theme().typography.colors.muted;
    let rows: Vec<AnyElement> = IMPORT_STAGES
        .iter()
        .map(|(stage, _weight)| {
            let stage_progress = progress.get(stage);
            let done = stage_done(stage_progress);
            let is_active = Some(*stage) == active;
            let marker = if done {
                Icon::new(IconName::CheckCircle)
                    .weight(Weight::Fill)
                    .size(px(PROGRESS_ICON_SIZE))
                    .text_color(rgb(SUCCESS_COLOR))
                    .into_any_element()
            } else if is_active {
                CircularProgress::new(
                    SharedString::from(format!("discord-import-spinner-{stage:?}")),
                    CircularProgressProps {
                        size: SizeValue::Pixels(PROGRESS_ICON_SIZE),
                        ..CircularProgressProps::default()
                    },
                )
                .into_any_element()
            } else {
                div()
                    .flex()
                    .opacity(PROGRESS_IDLE_OPACITY)
                    .child(Icon::new(IconName::Circle).size(px(PROGRESS_ICON_SIZE)))
                    .into_any_element()
            };
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(marker)
                .child(
                    text(
                        TypographyLevel::BodySm,
                        t(stage.label_key_for(existing_space)),
                    )
                    .flex_1()
                    .when(!done && !is_active, |label| label.text_color(muted)),
                )
                .when_some(
                    stage_progress.filter(|stage_progress| stage_progress.total > 1),
                    |row, stage_progress| {
                        row.child(muted_text(
                            TypographyLevel::BodyXs,
                            format!("{}/{}", stage_progress.completed, stage_progress.total),
                            cx,
                        ))
                    },
                )
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(
                            text(
                                TypographyLevel::BodySm,
                                active.map_or_else(
                                    || t("settings:discordImport.stages.done"),
                                    |stage| t(stage.label_key_for(existing_space)),
                                ),
                            )
                            .font_weight(FontWeight::BOLD),
                        )
                        .child(muted_text(
                            TypographyLevel::BodySm,
                            format!("{percent}%"),
                            cx,
                        )),
                )
                .child(LinearProgress::determinate(LinearProgressProps {
                    value: percent as f32,
                    length: LinearProgressLength::Fraction(1.0),
                    ..LinearProgressProps::default()
                })),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .children(rows),
        )
        .into_any_element()
}

fn alert(color: Color, cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            color: ColorValue::Theme(color),
            ..paper::default_props()
        },
        cx,
    )
    .rounded(px(PANEL_RADIUS))
    .px(theme_spacing(2.5))
    .py(theme_spacing(2.0))
}

fn preview_section(
    state: &Entity<DiscordImportState>,
    preview: &ImportPreview,
    selection: &ImportSelection,
    locked: bool,
    existing_expression_count: Option<usize>,
    cx: &App,
) -> AnyElement {
    let guild_icon = match preview.guild.icon_url.clone() {
        Some(url) => div()
            .flex()
            .flex_none()
            .size(px(GUILD_ICON_SIZE))
            .child(img(url).size_full().rounded(px(GUILD_ICON_RADIUS)))
            .into_any_element(),
        None => soft_paper(cx)
            .flex_none()
            .size(px(GUILD_ICON_SIZE))
            .rounded(px(GUILD_ICON_RADIUS))
            .items_center()
            .justify_center()
            .child(
                text(
                    TypographyLevel::BodyMd,
                    preview
                        .guild
                        .name
                        .chars()
                        .next()
                        .map(|first| first.to_uppercase().to_string())
                        .unwrap_or_default(),
                )
                .font_weight(FontWeight::BOLD),
            )
            .into_any_element(),
    };
    let expression_count = selection.expression_count();
    let max_expressions = preview.expression_limit(existing_expression_count);
    let over_limit = expression_count > max_expressions;
    let danger = cx.theme().colors.danger;
    let ids = |images: &[PreviewImage]| {
        images
            .iter()
            .map(|image| image.id.clone())
            .collect::<Vec<_>>()
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .opacity(if locked { LOCKED_OPACITY } else { 1.0 })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(guild_icon)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.25))
                        .min_w_0()
                        .child(
                            text(TypographyLevel::TitleMd, preview.guild.name.clone())
                                .font_weight(FontWeight::BOLD),
                        )
                        .children(preview.guild.description.clone().map(|description| {
                            muted_text(TypographyLevel::BodyXs, description, cx)
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(1.5))
                .child(preview_stat(
                    IconName::Hash,
                    selected_channel_count(preview, selection),
                    total_channel_count(preview),
                    &t("settings:discordImport.channels"),
                    cx,
                ))
                .child(preview_stat(
                    IconName::UsersThree,
                    selection.roles.len(),
                    preview.roles.len(),
                    &t("settings:discordImport.roles"),
                    cx,
                ))
                .child(preview_stat(
                    IconName::Smiley,
                    selection.emojis.len(),
                    preview.emojis.len(),
                    &t("settings:discordImport.emojis"),
                    cx,
                ))
                .child(preview_stat(
                    IconName::Sticker,
                    selection.stickers.len(),
                    preview.stickers.len(),
                    &t("settings:discordImport.stickers"),
                    cx,
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(0.75))
                        .child(Icon::new(IconName::ShieldCheck).size(px(14.0)))
                        .child(muted_text(
                            TypographyLevel::BodyXs,
                            t("settings:discordImport.permissionsNote"),
                            cx,
                        )),
                )
                .when(preview.skipped_channel_count > 0, |notes| {
                    notes.child(muted_text(
                        TypographyLevel::BodyXs,
                        t_args(
                            "settings:discordImport.skippedChannels",
                            &[("count", &preview.skipped_channel_count)],
                        ),
                        cx,
                    ))
                })
                .when(preview.skipped_sticker_count > 0, |notes| {
                    notes.child(muted_text(
                        TypographyLevel::BodyXs,
                        t_args(
                            "settings:discordImport.skippedStickers",
                            &[("count", &preview.skipped_sticker_count)],
                        ),
                        cx,
                    ))
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(PANEL_MIN_WIDTH))
                        .child(selection_panel(
                            state,
                            SelectionKind::Channels,
                            &t("settings:discordImport.channels"),
                            preview
                                .channels
                                .iter()
                                .map(|channel| channel.id.clone())
                                .collect(),
                            selection.channels.len(),
                            channel_tree(state, preview, selection, cx),
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(theme_spacing(2.0))
                        .min_w(px(PANEL_MIN_WIDTH))
                        .child(selection_panel(
                            state,
                            SelectionKind::Roles,
                            &t("settings:discordImport.roles"),
                            preview.roles.iter().map(|role| role.id.clone()).collect(),
                            selection.roles.len(),
                            role_chips(state, preview, selection),
                            cx,
                        ))
                        .when(!preview.emojis.is_empty(), |column| {
                            column.child(selection_panel(
                                state,
                                SelectionKind::Emojis,
                                &t("settings:discordImport.emojis"),
                                ids(&preview.emojis),
                                selection.emojis.len(),
                                image_grid(
                                    state,
                                    SelectionKind::Emojis,
                                    &preview.emojis,
                                    &selection.emojis,
                                    EMOJI_SIZE,
                                ),
                                cx,
                            ))
                        })
                        .when(!preview.stickers.is_empty(), |column| {
                            column.child(selection_panel(
                                state,
                                SelectionKind::Stickers,
                                &t("settings:discordImport.stickers"),
                                ids(&preview.stickers),
                                selection.stickers.len(),
                                image_grid(
                                    state,
                                    SelectionKind::Stickers,
                                    &preview.stickers,
                                    &selection.stickers,
                                    STICKER_SIZE,
                                ),
                                cx,
                            ))
                        }),
                ),
        )
        .child(if over_limit {
            text(
                TypographyLevel::BodyXs,
                t_args(
                    if existing_expression_count.is_some() {
                        "settings:discordImport.expressionLimitExisting"
                    } else {
                        "settings:discordImport.expressionLimit"
                    },
                    &[
                        ("max", &max_expressions),
                        ("over", &(expression_count - max_expressions)),
                    ],
                ),
            )
            .text_color(danger)
        } else {
            muted_text(
                TypographyLevel::BodyXs,
                t_args(
                    "settings:discordImport.expressionCount",
                    &[("selected", &expression_count), ("max", &max_expressions)],
                ),
                cx,
            )
        })
        .into_any_element()
}

pub fn discord_import_settings(
    data: DiscordImportData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rest = data.rest.clone();
    let state = window.use_keyed_state("discord-import-state", cx, move |_window, cx| {
        DiscordImportState::new(rest, cx)
    });
    state.update(cx, |state, cx| state.take_pending(window, cx));
    let snapshot = state.read(cx);
    let preview = snapshot.preview.clone();
    let selection = snapshot.selection.clone();
    let preview_error = snapshot.preview_error.clone();
    let import_error = snapshot.import_error.clone();
    let import_result = snapshot.import_result.clone();
    let progress = snapshot.progress.clone();
    let invite_copied = snapshot.invite_copied;
    let authorizing = snapshot.authorizing;
    let previewing = snapshot.previewing;
    let importing = snapshot.importing;
    let space_name_input = snapshot.space_name.clone();
    let space_name = space_name_input.read(cx).text().trim().to_owned();
    let import_target = snapshot.import_target.clone();

    let client_state = data.state.read(cx);
    let user_id = client_state
        .current_user
        .as_ref()
        .map(|user| user.id.clone());
    let owned_spaces: Vec<ImportTarget> = client_state
        .positioned_spaces()
        .into_iter()
        .filter(|space| user_id.is_some() && space.owner_id == user_id)
        .map(|space| ImportTarget {
            id: space.id.clone(),
            name: space.name.clone(),
            expression_count: space.expressions.as_ref().map_or(0, Vec::len),
        })
        .collect();
    let target_space = import_target.as_ref().and_then(|target_id| {
        owned_spaces
            .iter()
            .find(|space| &space.id == target_id)
            .cloned()
    });
    let existing_expression_count = target_space.as_ref().map(|space| space.expression_count);
    let previous_import_date = preview
        .as_ref()
        .zip(target_space.as_ref())
        .and_then(|(preview, space)| preview.previous_import(&space.id))
        .and_then(|previous_import| {
            mutualzz_client::timestamp_text::numeric_date_text(&previous_import.last_imported_at)
        });

    let selected_channels = preview
        .as_ref()
        .zip(selection.as_ref())
        .map_or(0, |(preview, selection)| {
            selected_channel_count(preview, selection)
        });
    let expression_count = selection
        .as_ref()
        .map_or(0, ImportSelection::expression_count);
    let max_expressions = preview.as_ref().map_or(0, |preview| {
        preview.expression_limit(existing_expression_count)
    });
    let over_limit = expression_count > max_expressions;
    let has_anything = selection
        .as_ref()
        .is_some_and(ImportSelection::has_anything);
    let can_import = preview.is_some()
        && (target_space.is_some() || !space_name.is_empty())
        && has_anything
        && !over_limit
        && !importing;
    let show_progress = importing || import_result.is_some() || import_error.is_some();
    let locked = importing || import_result.is_some();

    let authorize_state = state.clone();
    let choose_button = Button::new(
        "discord-import-authorize",
        if preview.is_some() {
            t("settings:discordImport.chooseDifferentServer")
        } else {
            t("settings:discordImport.importFromDiscord")
        },
        ButtonProps {
            variant: if preview.is_some() {
                Variant::Outlined
            } else {
                Variant::Solid
            },
            size: SizeValue::Size(Size::Sm),
            disabled: importing || previewing || authorizing,
            ..button::default_props()
        },
    )
    .start_decorator(Icon::new(IconName::DiscordLogo).weight(Weight::Fill))
    .end_decorator(Icon::new(IconName::ArrowSquareOut))
    .on_click(move |_event, _window, cx| {
        authorize_state.update(cx, |state, cx| state.authorize(cx));
    })
    .into_any_element();

    let step_one_children = (preview_error.is_some() || preview.is_some()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .children(preview_error.clone().map(|error| {
                alert(Color::Danger, cx)
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(
                        Icon::new(IconName::WarningCircle)
                            .weight(Weight::Fill)
                            .size(px(ALERT_ICON_SIZE)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .child(text(TypographyLevel::BodySm, error))
                            .child(muted_text(
                                TypographyLevel::BodyXs,
                                t("settings:discordImport.previewErrorHint"),
                                cx,
                            )),
                    )
            }))
            .children(
                preview
                    .as_ref()
                    .zip(selection.as_ref())
                    .map(|(preview, selection)| {
                        preview_section(
                            &state,
                            preview,
                            selection,
                            locked,
                            existing_expression_count,
                            cx,
                        )
                    }),
            )
            .into_any_element()
    });

    let import_state = state.clone();
    let run_import = data.run_import.clone();
    let import_target_space_id = target_space.as_ref().map(|space| space.id.clone());
    let target_select = (!owned_spaces.is_empty()).then(|| {
        let select_state = state.clone();
        let options = std::iter::once(SelectOption {
            value: NEW_SPACE_TARGET.into(),
            label: t("settings:discordImport.targetNewSpace").into(),
            variant: None,
            content: None,
        })
        .chain(owned_spaces.iter().map(|space| SelectOption {
            value: space.id.clone().into(),
            label: space.name.clone().into(),
            variant: None,
            content: None,
        }))
        .collect();
        let selected: SharedString = target_space
            .as_ref()
            .map_or_else(|| NEW_SPACE_TARGET.into(), |space| space.id.clone().into());
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .child(
                text(
                    TypographyLevel::BodySm,
                    t("settings:discordImport.importTarget"),
                )
                .font_weight(FontWeight::BOLD),
            )
            .child(
                Select::new(
                    "discord-import-target",
                    SelectProps {
                        disabled: importing,
                        ..SelectProps::default()
                    },
                    options,
                    Some(selected),
                )
                .on_change(move |value, _window, cx| {
                    select_state.update(cx, |state, cx| state.select_target(value, cx));
                }),
            )
            .into_any_element()
    });
    let previous_import_warning =
        previous_import_date
            .zip(preview.as_ref())
            .map(|(date, preview)| {
                alert(Color::Warning, cx)
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(
                        Icon::new(IconName::WarningCircle)
                            .weight(Weight::Fill)
                            .size(px(ALERT_ICON_SIZE)),
                    )
                    .child(text(
                        TypographyLevel::BodySm,
                        t_args(
                            "settings:discordImport.alreadyImported",
                            &[("server", &preview.guild.name), ("date", &date)],
                        ),
                    ))
                    .into_any_element()
            });
    let has_target_space = target_space.is_some();
    let step_two_children = preview.as_ref().map(|_preview| {
        let open_space = data.open_space.clone();
        let imported_space_ready = import_result.as_ref().is_some_and(|result| {
            data.state
                .read(cx)
                .spaces
                .iter()
                .any(|space| space.id == result.space.id)
        });
        let copy_state = state.clone();
        let reset_state = state.clone();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .when(import_result.is_none(), |column| {
                column
                    .children(target_select)
                    .children(previous_import_warning)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_end()
                            .justify_end()
                            .gap(theme_spacing(1.5))
                            .when(!has_target_space, |row| {
                                row.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .gap(theme_spacing(0.75))
                                        .child(
                                            text(
                                                TypographyLevel::BodySm,
                                                t("settings:discordImport.spaceName"),
                                            )
                                            .font_weight(FontWeight::BOLD),
                                        )
                                        .child(Input::new(
                                            "discord-import-space-name",
                                            &space_name_input,
                                            InputProps {
                                                full_width: true,
                                                disabled: importing,
                                                ..InputProps::default()
                                            },
                                        )),
                                )
                            })
                            .child(
                                Button::new(
                                    "discord-import-run",
                                    if import_error.is_some() {
                                        t("settings:discordImport.retry")
                                    } else {
                                        t("settings:discordImport.import")
                                    },
                                    ButtonProps {
                                        variant: Variant::Solid,
                                        disabled: !can_import,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        let run_import = run_import.clone();
                                        let target_space_id = import_target_space_id.clone();
                                        import_state.update(cx, |state, cx| {
                                            state.run_import(run_import, target_space_id, cx)
                                        });
                                    },
                                ),
                            ),
                    )
                    .child(muted_text(
                        TypographyLevel::BodyXs,
                        if has_anything {
                            t_args(
                                "settings:discordImport.importSummary",
                                &[
                                    ("channels", &selected_channels),
                                    (
                                        "roles",
                                        &selection
                                            .as_ref()
                                            .map_or(0, |selection| selection.roles.len()),
                                    ),
                                    ("expressions", &expression_count),
                                ],
                            )
                        } else {
                            t("settings:discordImport.nothingSelected").to_owned()
                        },
                        cx,
                    ))
            })
            .when(show_progress, |column| {
                column
                    .child(divider(DividerProps::default(), cx).opacity(DIVIDER_OPACITY))
                    .child(progress_panel(&progress, has_target_space, cx))
            })
            .children(import_error.clone().map(|error| {
                alert(Color::Danger, cx)
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(
                        Icon::new(IconName::WarningCircle)
                            .weight(Weight::Fill)
                            .size(px(ALERT_ICON_SIZE)),
                    )
                    .child(text(TypographyLevel::BodySm, error))
            }))
            .children(import_result.clone().map(|result| {
                let space_id = result.space.id.clone();
                alert(Color::Success, cx)
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.5))
                            .child(
                                Icon::new(IconName::CheckCircle)
                                    .weight(Weight::Fill)
                                    .size(px(SUCCESS_ICON_SIZE)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(0.25))
                                    .child(
                                        text(
                                            TypographyLevel::BodyMd,
                                            t_args(
                                                "settings:discordImport.successTitle",
                                                &[("name", &result.space.name)],
                                            ),
                                        )
                                        .font_weight(FontWeight::BOLD),
                                    )
                                    .child(text(
                                        TypographyLevel::BodySm,
                                        match result.invite_code.as_ref() {
                                            Some(invite_code) => t_args(
                                                "settings:discordImport.inviteReady",
                                                &[("code", invite_code)],
                                            ),
                                            None => t("settings:discordImport.importedIntoSpace"),
                                        },
                                    ))
                                    .when(result.skipped_expression_count > 0, |column| {
                                        column.child(text(
                                            TypographyLevel::BodyXs,
                                            t_count(
                                                "settings:discordImport.expressionsSkipped",
                                                result.skipped_expression_count as i64,
                                                &[],
                                            ),
                                        ))
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme_spacing(1.0))
                            .children(open_space.map(|open_space| {
                                Button::new(
                                    "discord-import-open-space",
                                    t("settings:discordImport.openSpace"),
                                    ButtonProps {
                                        variant: Variant::Solid,
                                        size: SizeValue::Size(Size::Sm),
                                        disabled: !imported_space_ready,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(
                                    move |_event, window, cx| {
                                        open_space(space_id.clone(), window, cx)
                                    },
                                )
                            }))
                            .when(result.invite_code.is_some(), |row| {
                                row.child(
                                    Button::new(
                                        "discord-import-copy-invite",
                                        if invite_copied {
                                            t("settings:discordImport.copied")
                                        } else {
                                            t("settings:discordImport.copyInvite")
                                        },
                                        ButtonProps {
                                            variant: Variant::Outlined,
                                            size: SizeValue::Size(Size::Sm),
                                            ..button::default_props()
                                        },
                                    )
                                    .start_decorator(Icon::new(if invite_copied {
                                        IconName::CheckCircle
                                    } else {
                                        IconName::Copy
                                    }))
                                    .on_click(
                                        move |_event, _window, cx| {
                                            copy_state
                                                .update(cx, |state, cx| state.copy_invite(cx));
                                        },
                                    ),
                                )
                            })
                            .child(
                                Button::new(
                                    "discord-import-another",
                                    t("settings:discordImport.importAnother"),
                                    ButtonProps {
                                        variant: Variant::Plain,
                                        size: SizeValue::Size(Size::Sm),
                                        ..button::default_props()
                                    },
                                )
                                .on_click(
                                    move |_event, window, cx| {
                                        reset_state.update(cx, |state, cx| state.reset(window, cx));
                                    },
                                ),
                            ),
                    )
            }))
            .into_any_element()
    });

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.5))
        .child(muted_text(
            TypographyLevel::BodySm,
            t("settings:discordImport.intro"),
            cx,
        ))
        .child(step_card(
            StepCardProps {
                step: 1,
                title: t("settings:discordImport.chooseServer"),
                description: t("settings:discordImport.authorizeHint"),
                done: preview.is_some(),
                disabled: false,
                action: Some(choose_button),
                children: step_one_children,
            },
            cx,
        ))
        .child(step_card(
            StepCardProps {
                step: 2,
                title: t("settings:discordImport.importStep"),
                description: match target_space.as_ref() {
                    Some(space) => t_args(
                        "settings:discordImport.importIntoSpaceHint",
                        &[("name", &space.name)],
                    ),
                    None => t("settings:discordImport.importStepHint"),
                },
                done: import_result.is_some(),
                disabled: preview.is_none(),
                action: None,
                children: step_two_children,
            },
            cx,
        ))
        .into_any_element()
}
