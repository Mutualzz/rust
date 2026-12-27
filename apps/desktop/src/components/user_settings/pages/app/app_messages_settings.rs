use mutualzz_i18n::{t, t_args};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Entity, FontWeight, ObjectFit, Pixels, SharedString, Subscription,
    Window, anchored, deferred, div, img, point, prelude::*, px,
};
use mutualzz_client::{
    CHAT_FONT_SCALE_MAX, CHAT_FONT_SCALE_MIN, CHAT_FONT_SCALE_STEP, MESSAGE_DISPLAY_OPTIONS,
    MessagePreferences, QUICK_REACTION_SLOTS, RestClient, TIMESTAMP_FORMAT_OPTIONS,
};
use mutualzz_protocol::{MessagePreferencesPatch, PrivacyPreferencesPatch};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography, paper,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing, with_alpha,
};

use crate::components::button;
use crate::components::expression::emoji_picker::{
    EmojiPicker, EmojiPickerEvent, PICKER_HEIGHT, PICKER_WIDTH, PickerTab,
};
use crate::components::user_settings::pages::app::app_privacy_settings::{
    PrivacyAction, PrivacyHandler,
};
use crate::components::user_settings::settings_field::{
    SliderFieldProps, ToggleRowProps, settings_action_row, settings_section,
    settings_select_field_owned, settings_slider_field, settings_toggle_row,
    settings_toggle_row_with,
};
use crate::stores::app_store::AppStore;
use crate::stores::expression_store::{self, ExpressionLookup};
use crate::utils::emojis::emoji_sprite::sprite_emoji;
use crate::utils::emojis::{find_emoji, sheet_position};

const FONT_SCALE_COMMIT_DEBOUNCE: Duration = Duration::from_millis(500);
const SLOT_SIZE: f32 = 44.0;
const SLOT_RADIUS: f32 = 8.0;
const SLOT_BORDER_ALPHA: u8 = 30;
const SLOT_EMOJI_SIZE: f32 = 24.0;
const CUSTOM_EMOJI_RADIUS: f32 = 4.0;
const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_RADIUS: f32 = 4.0;
const POPOVER_PRIORITY: usize = 3;
const REOPEN_GUARD: Duration = Duration::from_millis(200);
const CUSTOM_PREFIX: &str = "custom:";

pub enum MessagesAction {
    Patch(MessagePreferencesPatch),
    ClearRecentEmojis,
}

pub type MessagesHandler = Rc<dyn Fn(MessagesAction, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MessagesSection {
    Display,
    Media,
    Composer,
}

pub struct MessagesProps {
    pub section: MessagesSection,
    pub values: MessagePreferences,
    pub convert_emoticons: bool,
    pub rest: RestClient,
    pub on_action: MessagesHandler,
    pub on_privacy_action: PrivacyHandler,
}

fn patch_handler(
    on_action: &MessagesHandler,
    build: impl Fn(bool) -> MessagePreferencesPatch + 'static,
) -> impl Fn(bool, &mut Window, &mut App) + 'static {
    let on_action = on_action.clone();
    move |checked, _window, cx| on_action(MessagesAction::Patch(build(checked)), cx)
}

fn option_value(options: &[(&'static str, &'static str)], current: &str) -> &'static str {
    options
        .iter()
        .find(|(value, _)| *value == current)
        .map_or(options[0].0, |(value, _)| value)
}

fn translated_options(options: &[(&'static str, &'static str)]) -> Vec<(String, SharedString)> {
    options
        .iter()
        .map(|(value, label_key)| ((*value).to_owned(), t(label_key).into()))
        .collect()
}

fn format_font_scale(value: f32) -> String {
    format!("{}%", (value * 100.0).round())
}

fn message_toggle(
    on_action: &MessagesHandler,
    id: &'static str,
    key: &str,
    checked: bool,
    build: fn(bool) -> MessagePreferencesPatch,
    cx: &App,
) -> AnyElement {
    settings_toggle_row(
        id,
        &t(key),
        Some(&t(&format!("{key}Description"))),
        checked,
        patch_handler(on_action, build),
        cx,
    )
    .into_any_element()
}

pub fn app_messages_settings(
    props: MessagesProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rows = match props.section {
        MessagesSection::Display => display_rows(&props, window, cx),
        MessagesSection::Media => media_rows(&props, cx),
        MessagesSection::Composer => composer_rows(&props, window, cx),
    };
    settings_section("", rows, cx).into_any_element()
}

fn display_rows(props: &MessagesProps, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let values = &props.values;
    let on_action = &props.on_action;

    let display_select = {
        let on_action = on_action.clone();
        settings_select_field_owned(
            "message-display",
            &t("settings:textAndChat.messageDisplay"),
            Some(&t("settings:textAndChat.messageDisplayDescription")),
            option_value(&MESSAGE_DISPLAY_OPTIONS, &values.message_display).to_owned(),
            translated_options(&MESSAGE_DISPLAY_OPTIONS),
            move |value, _window, cx| {
                on_action(
                    MessagesAction::Patch(MessagePreferencesPatch {
                        message_display: Some(value.to_string()),
                        ..MessagePreferencesPatch::default()
                    }),
                    cx,
                )
            },
            cx,
        )
        .into_any_element()
    };
    let font_scale_slider = {
        let on_action = on_action.clone();
        settings_slider_field(
            "chat-font-scale",
            SliderFieldProps {
                title: t("settings:textAndChat.chatFontScale").into(),
                description: Some(t("settings:textAndChat.chatFontScaleDescription").into()),
                value: values.chat_font_scale,
                min: CHAT_FONT_SCALE_MIN,
                max: CHAT_FONT_SCALE_MAX,
                step: CHAT_FONT_SCALE_STEP,
                format_value: format_font_scale,
                commit_debounce: FONT_SCALE_COMMIT_DEBOUNCE,
                on_change: Rc::new(move |value, cx| {
                    on_action(
                        MessagesAction::Patch(MessagePreferencesPatch {
                            chat_font_scale: Some(value),
                            ..MessagePreferencesPatch::default()
                        }),
                        cx,
                    )
                }),
            },
            window,
            cx,
        )
        .into_any_element()
    };
    let timestamp_select = {
        let on_action = on_action.clone();
        settings_select_field_owned(
            "timestamp-format",
            &t("settings:textAndChat.timestampFormat"),
            Some(&t("settings:textAndChat.timestampFormatDescription")),
            option_value(&TIMESTAMP_FORMAT_OPTIONS, &values.timestamp_format).to_owned(),
            translated_options(&TIMESTAMP_FORMAT_OPTIONS),
            move |value, _window, cx| {
                on_action(
                    MessagesAction::Patch(MessagePreferencesPatch {
                        timestamp_format: Some(value.to_string()),
                        ..MessagePreferencesPatch::default()
                    }),
                    cx,
                )
            },
            cx,
        )
        .into_any_element()
    };

    vec![
        display_select,
        font_scale_slider,
        timestamp_select,
        message_toggle(
            on_action,
            "show-role-colors",
            "settings:textAndChat.showRoleColorsInMessages",
            values.show_role_colors_in_messages,
            |checked| MessagePreferencesPatch {
                show_role_colors_in_messages: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        message_toggle(
            on_action,
            "show-role-icons",
            "settings:textAndChat.showRoleIcons",
            values.show_role_icons,
            |checked| MessagePreferencesPatch {
                show_role_icons: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        message_toggle(
            on_action,
            "show-typing-indicators",
            "settings:textAndChat.showTypingIndicators",
            values.show_typing_indicators,
            |checked| MessagePreferencesPatch {
                show_typing_indicators: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        settings_toggle_row_with(
            "show-custom-typing-emojis",
            ToggleRowProps {
                title: t("settings:textAndChat.showCustomTypingEmojis").into(),
                description: Some(
                    t("settings:textAndChat.showCustomTypingEmojisDescription").into(),
                ),
                checked: values.show_custom_typing_emojis,
                disabled: !values.show_typing_indicators,
                before_switch: None,
                description_danger: None,
            },
            patch_handler(on_action, |checked| MessagePreferencesPatch {
                show_custom_typing_emojis: Some(checked),
                ..MessagePreferencesPatch::default()
            }),
            cx,
        )
        .into_any_element(),
        settings_toggle_row(
            "confirm-deletes",
            &t("settings:textAndChat.confirmDeletes"),
            Some(&t("settings:textAndChat.confirmDeletesDescription")),
            cx.global::<AppStore>().confirm_deletes,
            |checked, _window, cx| {
                cx.update_global::<AppStore, _>(|store, _cx| store.set_confirm_deletes(checked));
                cx.refresh_windows();
            },
            cx,
        )
        .into_any_element(),
    ]
}

fn media_rows(props: &MessagesProps, cx: &App) -> Vec<AnyElement> {
    let values = &props.values;
    let on_action = &props.on_action;
    vec![
        message_toggle(
            on_action,
            "show-link-embeds",
            "settings:textAndChat.showLinkEmbeds",
            values.show_link_embeds,
            |checked| MessagePreferencesPatch {
                show_link_embeds: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        message_toggle(
            on_action,
            "gif-autoplay",
            "settings:textAndChat.gifAutoplay",
            values.gif_autoplay,
            |checked| MessagePreferencesPatch {
                gif_autoplay: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        message_toggle(
            on_action,
            "reveal-all-spoilers",
            "settings:textAndChat.revealAllSpoilers",
            values.reveal_all_spoilers,
            |checked| MessagePreferencesPatch {
                reveal_all_spoilers: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
    ]
}

fn composer_rows(props: &MessagesProps, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let values = &props.values;
    let on_action = &props.on_action;
    let quick_reactions = {
        let on_action = on_action.clone();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .font_weight(FontWeight::BOLD)
                    .child(t("settings:composer.quickReactions")),
            )
            .child(quick_reaction_slots(
                &values.quick_reaction_emojis,
                &props.rest,
                Rc::new(move |next, cx| {
                    on_action(
                        MessagesAction::Patch(MessagePreferencesPatch {
                            quick_reaction_emojis: Some(next),
                            ..MessagePreferencesPatch::default()
                        }),
                        cx,
                    )
                }),
                window,
                cx,
            ))
            .into_any_element()
    };
    let clear_recents = {
        let on_action = on_action.clone();
        settings_action_row(
            "clear-recent-emojis",
            &t("settings:composer.clearRecentEmojis"),
            Some(&t("settings:composer.clearRecentEmojisDescription")),
            &t("settings:composer.clearRecentEmojisAction"),
            move |_window, cx| on_action(MessagesAction::ClearRecentEmojis, cx),
            cx,
        )
        .into_any_element()
    };

    let emoticons_action = props.on_privacy_action.clone();
    vec![
        quick_reactions,
        clear_recents,
        message_toggle(
            on_action,
            "show-emoji-picker",
            "settings:composer.showEmojiPicker",
            values.show_emoji_picker,
            |checked| MessagePreferencesPatch {
                show_emoji_picker: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        message_toggle(
            on_action,
            "show-gif-picker",
            "settings:composer.showGifPicker",
            values.show_gif_picker,
            |checked| MessagePreferencesPatch {
                show_gif_picker: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        message_toggle(
            on_action,
            "show-sticker-picker",
            "settings:composer.showStickerPicker",
            values.show_sticker_picker,
            |checked| MessagePreferencesPatch {
                show_sticker_picker: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        message_toggle(
            on_action,
            "show-markdown-toolbar",
            "settings:composer.showMarkdownToolbar",
            values.show_markdown_toolbar,
            |checked| MessagePreferencesPatch {
                show_markdown_toolbar: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        message_toggle(
            on_action,
            "reply-with-mention",
            "settings:composer.replyWithMention",
            values.reply_with_mention,
            |checked| MessagePreferencesPatch {
                reply_with_mention: Some(checked),
                ..MessagePreferencesPatch::default()
            },
            cx,
        ),
        settings_toggle_row(
            "convert-emoticons",
            &t("settings:appearance.convertEmoticons"),
            Some(&t("settings:appearance.convertEmoticonsDescription")),
            props.convert_emoticons,
            move |checked, _window, cx| {
                emoticons_action(
                    PrivacyAction::Patch(PrivacyPreferencesPatch {
                        convert_emoticons: Some(checked),
                        ..PrivacyPreferencesPatch::default()
                    }),
                    cx,
                );
            },
            cx,
        )
        .into_any_element(),
        settings_toggle_row(
            "spellcheck",
            &t("settings:appearance.spellcheck"),
            Some(&t("settings:appearance.spellcheckDescription")),
            cx.global::<AppStore>().spellcheck_enabled,
            |_checked, _window, cx| {
                cx.update_global::<AppStore, _>(|store, _cx| store.toggle_spellcheck_enabled());
                let enabled = cx.global::<AppStore>().spellcheck_enabled;
                mutualzz_ui::set_spellcheck_enabled(cx, enabled);
                cx.refresh_windows();
            },
            cx,
        )
        .into_any_element(),
    ]
}
type SlotsChange = Rc<dyn Fn(Vec<String>, &mut App)>;

struct OpenSlotPicker {
    index: usize,
    picker: Entity<EmojiPicker>,
    _subscription: Subscription,
}

#[derive(Default)]
struct SlotPickerState {
    open: Option<OpenSlotPicker>,
    closed: Option<(usize, Instant)>,
    slot_bounds: [Rc<Cell<Option<Bounds<Pixels>>>>; QUICK_REACTION_SLOTS],
}

impl SlotPickerState {
    fn close(&mut self) {
        if let Some(open) = self.open.take() {
            self.closed = Some((open.index, Instant::now()));
        }
    }

    fn recently_closed(&self, index: usize) -> bool {
        self.closed
            .is_some_and(|(closed_index, at)| closed_index == index && at.elapsed() < REOPEN_GUARD)
    }
}

fn next_slots(current: &[String], index: usize, key: String) -> Vec<String> {
    (0..QUICK_REACTION_SLOTS)
        .filter_map(|slot_index| {
            if slot_index == index {
                return Some(key.clone());
            }
            current
                .get(slot_index)
                .filter(|existing| !existing.is_empty())
                .cloned()
        })
        .collect()
}

fn slot_content(key: Option<&String>, rest: &RestClient, cx: &mut App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let plus = || {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child("+")
            .into_any_element()
    };
    let Some(key) = key else {
        return plus();
    };
    if let Some(expression_id) = key.strip_prefix(CUSTOM_PREFIX) {
        return match expression_store::lookup(expression_id, rest, cx) {
            ExpressionLookup::Found(expression) => img(rest.expression_url(&expression))
                .size(px(SLOT_EMOJI_SIZE))
                .rounded(px(CUSTOM_EMOJI_RADIUS))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            ExpressionLookup::Pending | ExpressionLookup::Missing => plus(),
        };
    }
    let (unified, tone) = key.split_once(':').unwrap_or((key.as_str(), ""));
    let tone = (!tone.is_empty()).then_some(tone);
    match find_emoji(unified) {
        Some(emoji) => {
            let (sheet_x, sheet_y) = sheet_position(emoji, tone);
            sprite_emoji(sheet_x, sheet_y, SLOT_EMOJI_SIZE)
        }
        None => plus(),
    }
}

fn popover_position(trigger: Bounds<Pixels>, viewport: gpui::Size<Pixels>) -> gpui::Point<Pixels> {
    let viewport_width = f32::from(viewport.width);
    let viewport_height = f32::from(viewport.height);
    let top = f32::from(trigger.bottom()) + POPOVER_OFFSET;
    let left = f32::from(trigger.left()) + (f32::from(trigger.size.width) - PICKER_WIDTH) / 2.0;
    point(
        px(left.clamp(0.0, (viewport_width - PICKER_WIDTH).max(0.0))),
        px(top.clamp(0.0, (viewport_height - PICKER_HEIGHT).max(0.0))),
    )
}

fn quick_reaction_slots(
    current: &[String],
    rest: &RestClient,
    on_change: SlotsChange,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let state = window.use_keyed_state("quick-reaction-slots", cx, |_window, _cx| {
        SlotPickerState::default()
    });
    let theme = cx.theme();
    let surface = theme.colors.surface;
    let border_color = with_alpha(theme.colors.neutral, SLOT_BORDER_ALPHA);
    let muted = theme.typography.colors.muted;
    let open_picker = state
        .read(cx)
        .open
        .as_ref()
        .map(|open| (open.index, open.picker.clone()));
    let slot_bounds = state.read(cx).slot_bounds.clone();

    let slots: Vec<AnyElement> = (0..QUICK_REACTION_SLOTS)
        .map(|index| {
            let content = slot_content(current.get(index), rest, cx);
            let bounds_cell = slot_bounds[index].clone();
            let click_state = state.clone();
            let click_change = on_change.clone();
            let click_current = current.to_vec();
            div()
                .on_children_prepainted(move |children_bounds, _window, _cx| {
                    bounds_cell.set(children_bounds.first().copied());
                })
                .child(
                    mutualzz_ui::surface(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(SLOT_SIZE))
                            .rounded(px(SLOT_RADIUS))
                            .border_1()
                            .border_color(border_color)
                            .cursor_pointer(),
                        surface.resolve().into(),
                    )
                    .id(SharedString::from(format!("quick-reaction-slot-{index}")))
                    .aria_label(t_args(
                        "settings:composer.quickReactionSlot",
                        &[("index", &(index + 1).to_string())],
                    ))
                    .on_click(move |_event, window, cx| {
                        let (is_open, recently_closed) = {
                            let state = click_state.read(cx);
                            (
                                state.open.as_ref().is_some_and(|open| open.index == index),
                                state.recently_closed(index),
                            )
                        };
                        if is_open || recently_closed {
                            click_state.update(cx, |state, cx| {
                                state.close();
                                cx.notify();
                            });
                            return;
                        }
                        let custom = crate::routes::authenticated::custom_emoji_context(cx);
                        let picker = cx.new(|cx| {
                            let picker =
                                EmojiPicker::new(PickerTab::Emoji, window, cx).emoji_only();
                            match custom {
                                Some((rest, client_state, channel)) => {
                                    picker.with_custom_emojis(rest, client_state, channel, cx)
                                }
                                None => picker,
                            }
                        });
                        let event_state = click_state.clone();
                        let event_change = click_change.clone();
                        let event_current = click_current.clone();
                        let subscription =
                            cx.subscribe(&picker, move |_picker, event: &EmojiPickerEvent, cx| {
                                if let EmojiPickerEvent::Selected { emoji, tone } = event {
                                    let key = format!("{}:{}", emoji.unified, tone.unwrap_or(""));
                                    event_change(next_slots(&event_current, index, key), cx);
                                }
                                if let EmojiPickerEvent::SelectedCustom(expression) = event {
                                    let key = format!("{CUSTOM_PREFIX}{}", expression.id);
                                    event_change(next_slots(&event_current, index, key), cx);
                                }
                                event_state.update(cx, |state, cx| {
                                    state.close();
                                    cx.notify();
                                });
                            });
                        click_state.update(cx, |state, cx| {
                            state.open = Some(OpenSlotPicker {
                                index,
                                picker,
                                _subscription: subscription,
                            });
                            cx.notify();
                        });
                    })
                    .child(content),
                )
                .into_any_element()
        })
        .collect();

    let popover = open_picker.and_then(|(index, picker)| {
        let trigger = slot_bounds[index].get()?;
        let position = popover_position(trigger, window.viewport_size());
        let dismiss_state = state.clone();
        Some(
            deferred(
                anchored().position(position).child(
                    paper(
                        PaperProps {
                            variant: PaperVariant::Elevation,
                            elevation: 0,
                            color: ColorValue::Theme(Color::Primary),
                            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Popover)),
                            ..PaperProps::default()
                        },
                        cx,
                    )
                    .rounded(px(POPOVER_RADIUS))
                    .occlude()
                    .on_mouse_down_out(move |_event, _window, cx| {
                        dismiss_state.update(cx, |state, cx| {
                            state.close();
                            cx.notify();
                        });
                    })
                    .child(picker),
                ),
            )
            .with_priority(POPOVER_PRIORITY),
        )
    });

    let clear_change = on_change.clone();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .children(slots)
                .child(
                    Button::new(
                        "clear-quick-reactions",
                        t("settings:composer.clearQuickReactions"),
                        ButtonProps {
                            variant: Variant::Plain,
                            size: SizeValue::Size(Size::Sm),
                            disabled: current.is_empty(),
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, _window, cx| clear_change(Vec::new(), cx)),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t("settings:composer.quickReactionsDescription")),
        )
        .children(popover)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_a_slot_keeps_the_others_and_drops_gaps() {
        let current = vec!["1F44D:".to_owned()];
        assert_eq!(
            next_slots(&current, 2, "2764-FE0F:".to_owned()),
            vec!["1F44D:".to_owned(), "2764-FE0F:".to_owned()]
        );
    }

    #[test]
    fn font_scale_label_is_a_rounded_percent() {
        assert_eq!(format_font_scale(1.05), "105%");
        assert_eq!(format_font_scale(0.75), "75%");
    }
}
