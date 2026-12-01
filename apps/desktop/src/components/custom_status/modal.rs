use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, FontWeight, KeyDownEvent, Pixels,
    Render, SharedString, Subscription, WeakEntity, Window, anchored, deferred, div, point,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::custom_status::{
    MAX_CUSTOM_STATUS_LENGTH, STATUS_DURATION_OPTIONS, StatusEmoji, custom_status_clear_label,
    has_custom_status_content,
};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, Checkbox, CheckboxProps, IconButton,
    IconButtonProps, Input, InputProps, InputState, Modal, PaperProps, Select, SelectOption,
    SelectProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha,
};

use crate::components::custom_status::{CardProps, custom_status_card, status_emoji_element};
use crate::components::expression::emoji_picker::{EmojiPicker, EmojiPickerEvent, PickerTab};
use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::routes::authenticated::ChatView;
use crate::stores::custom_status_store;
use crate::utils::emojis::{unified_for, unified_to_emoji};

const MODAL_WIDTH: f32 = 440.0;
const MODAL_RADIUS: f32 = 14.0;
const MODAL_ELEVATION: i8 = 2;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const INPUT_RADIUS: f32 = 8.0;
const INPUT_BORDER_ALPHA: u8 = 28;
const EMOJI_BUTTON_SIZE: f32 = 36.0;
const EMOJI_SIZE: f32 = 20.0;
const CLOSE_OPACITY: f32 = 0.7;
const SAVE_MIN_WIDTH: f32 = 96.0;
const PICKER_OFFSET: f32 = 10.0;
const PICKER_PRIORITY: usize = 6;
const DEFAULT_DURATION_INDEX: usize = 4;

pub struct CustomStatusModalClosed;

pub struct CustomStatusModal {
    chat: WeakEntity<ChatView>,
    account: User,
    status: String,
    banner_url: Option<String>,
    input: Entity<InputState>,
    emoji: Option<StatusEmoji>,
    duration_ms: Option<i64>,
    picker: Option<Entity<EmojiPicker>>,
    emoji_button_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<CustomStatusModalClosed> for CustomStatusModal {}

impl CustomStatusModal {
    pub fn new(
        chat: WeakEntity<ChatView>,
        account: User,
        status: String,
        banner_url: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let state = custom_status_store::state(cx);
        let text = state.effective_text(now_ms);
        let emoji = state.effective_emoji(now_ms);
        let input =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("common:customStatus.placeholder")));
        input.update(cx, |input, cx| input.set_content(text, window, cx));
        window.focus(&gpui::Focusable::focus_handle(input.read(cx), cx), cx);
        let observe = cx.observe(&input, |_modal, _input, cx| cx.notify());
        Self {
            chat,
            account,
            status,
            banner_url,
            input,
            emoji,
            duration_ms: STATUS_DURATION_OPTIONS[DEFAULT_DURATION_INDEX],
            picker: None,
            emoji_button_bounds: Rc::new(Cell::new(None)),
            _subscriptions: vec![observe],
        }
    }

    fn trimmed_text(&self, cx: &App) -> String {
        self.input.read(cx).text().trim().to_owned()
    }

    fn can_save(&self, cx: &App) -> bool {
        let text = self.trimmed_text(cx);
        has_custom_status_content(&text, self.emoji.as_ref())
            && text.chars().count() <= MAX_CUSTOM_STATUS_LENGTH
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(CustomStatusModalClosed);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if !self.can_save(cx) {
            return;
        }
        let text = self.trimmed_text(cx);
        let emoji = self.emoji.clone();
        let duration_ms = self.duration_ms;
        let _ = self.chat.update(cx, |chat, cx| {
            chat.set_custom_status(&text, emoji, duration_ms, cx)
        });
        self.close(cx);
    }

    fn toggle_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.take().is_some() {
            cx.notify();
            return;
        }
        let custom = crate::routes::authenticated::custom_emoji_context(cx);
        let picker = cx.new(|cx| {
            let picker = EmojiPicker::new(PickerTab::Emoji, window, cx);
            match custom {
                Some((rest, client_state, channel)) => {
                    picker.with_custom_emojis(rest, client_state, channel, cx)
                }
                None => picker,
            }
        });
        let subscription = cx.subscribe(&picker, |modal, _picker, event: &EmojiPickerEvent, cx| {
            if let EmojiPickerEvent::Selected { emoji, tone } = event {
                modal.emoji = Some(StatusEmoji {
                    id: None,
                    name: unified_to_emoji(unified_for(emoji, *tone)),
                    animated: None,
                });
            }
            if let EmojiPickerEvent::SelectedCustom(expression) = event {
                modal.emoji = Some(StatusEmoji {
                    id: Some(expression.id.clone()),
                    name: expression.name.clone(),
                    animated: Some(expression.animated),
                });
            }
            modal.picker = None;
            cx.notify();
        });
        self._subscriptions.push(subscription);
        self.picker = Some(picker);
        cx.notify();
    }

    fn emoji_picker_overlay(&self) -> Option<AnyElement> {
        let picker = self.picker.clone()?;
        let anchor = self.emoji_button_bounds.get()?;
        Some(
            deferred(
                anchored()
                    .position(point(anchor.left() - px(PICKER_OFFSET), anchor.center().y))
                    .anchor(gpui::Anchor::RightCenter)
                    .snap_to_window()
                    .child(div().occlude().child(mutualzz_ui::occluder()).child(picker)),
            )
            .with_priority(PICKER_PRIORITY)
            .into_any_element(),
        )
    }
}

impl Render for CustomStatusModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let rest: Option<RestClient> = self.chat.upgrade().map(|chat| chat.read(cx).rest_client());
        let text = self.input.read(cx).text().to_owned();
        let can_save = self.can_save(cx);
        let sync_lyrics = custom_status_store::state(cx).sync_lyrics;
        let preview = rest.as_ref().map(|rest| {
            custom_status_card(
                CardProps {
                    id: SharedString::from("custom-status-preview"),
                    account: &self.account,
                    status: &self.status,
                    banner_url: self.banner_url.clone(),
                    text: text.clone(),
                    emoji: self.emoji.clone(),
                    show_name: true,
                    show_badges: false,
                    interactive: false,
                    on_edit: None,
                    on_clear: None,
                },
                rest,
                window,
                cx,
            )
        });
        let emoji_icon: AnyElement = match (&self.emoji, &rest) {
            (Some(emoji), Some(rest)) => status_emoji_element(emoji, EMOJI_SIZE, rest, cx),
            _ => Icon::new(IconName::Smiley)
                .weight(Weight::Fill)
                .size(px(EMOJI_SIZE))
                .into_any_element(),
        };
        let has_emoji = self.emoji.is_some();
        let emoji_hover = with_alpha(theme.colors.neutral, 26);
        let bounds_cell = self.emoji_button_bounds.clone();
        let emoji_button =
            div()
                .on_children_prepainted(move |children_bounds, _window, _cx| {
                    bounds_cell.set(children_bounds.first().copied());
                })
                .child(
                    mutualzz_ui::Tooltip::new(
                        "custom-status-emoji-tooltip",
                        crate::components::tooltip::props(if has_emoji {
                            t("common:customStatus.changeEmoji")
                        } else {
                            t("common:customStatus.addEmoji")
                        }),
                    )
                    .child(
                        div()
                            .id("custom-status-emoji")
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(EMOJI_BUTTON_SIZE))
                            .rounded(px(INPUT_RADIUS))
                            .cursor_pointer()
                            .text_color(if has_emoji {
                                theme.colors.primary
                            } else {
                                theme.typography.colors.primary
                            })
                            .hover(move |button| button.bg(emoji_hover))
                            .child(emoji_icon)
                            .on_click(cx.listener(|modal, _event, window, cx| {
                                modal.toggle_picker(window, cx)
                            })),
                    ),
                );
        let focused = self.input.read(cx).is_focused(window);
        let border = if focused {
            theme.colors.primary
        } else {
            with_alpha(theme.typography.colors.muted, INPUT_BORDER_ALPHA)
        };
        let now_ms = chrono::Utc::now().timestamp_millis();
        let duration_options: Vec<SelectOption> = STATUS_DURATION_OPTIONS
            .iter()
            .map(|duration| SelectOption {
                value: duration
                    .map_or_else(|| "forever".to_owned(), |ms| ms.to_string())
                    .into(),
                label: custom_status_clear_label(*duration, now_ms).into(),
                variant: None,
                content: None,
            })
            .collect();
        let selected_duration: SharedString = self
            .duration_ms
            .map_or_else(|| "forever".to_owned(), |ms| ms.to_string())
            .into();
        let entity = cx.entity();
        let close_handler: mutualzz_ui::ModalCloseHandler = {
            let entity = entity.clone();
            Rc::new(move |_window, cx| entity.update(cx, |modal, cx| modal.close(cx)))
        };
        let lyrics_chat = self.chat.clone();
        let card = paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                color: ColorValue::Theme(Color::Neutral),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .w(px(MODAL_WIDTH))
        .max_w(px(f32::from(window.viewport_size().width) - 32.0))
        .rounded(px(MODAL_RADIUS))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(theme_spacing(2.5))
                .pt(theme_spacing(2.5))
                .pb(theme_spacing(1.25))
                .child(
                    div()
                        .typography(TypographyLevel::H5)
                        .font_weight(FontWeight::BOLD)
                        .child(t("common:customStatus.title")),
                )
                .child(
                    div().opacity(CLOSE_OPACITY).child(
                        IconButton::new(
                            "custom-status-close",
                            Icon::new(IconName::X),
                            IconButtonProps {
                                variant: Variant::Plain,
                                size: SizeValue::Size(Size::Sm),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("common:close"))
                        .on_click(cx.listener(|modal, _event, _window, cx| modal.close(cx))),
                    ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .px(theme_spacing(2.5))
                .gap(theme_spacing(2.5))
                .pb(theme_spacing(2.5))
                .children(preview)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.75))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(FontWeight::BOLD)
                                .child(t("common:customStatus.label")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(0.75))
                                .px(theme_spacing(0.75))
                                .py(theme_spacing(0.25))
                                .id("custom-status-input")
                                .transition_properties(
                                    &[gpui::TransitionProperty::BorderColor],
                                    std::time::Duration::from_millis(150),
                                    gpui::css_ease,
                                )
                                .rounded(px(INPUT_RADIUS))
                                .border_1()
                                .border_color(border)
                                .child(emoji_button)
                                .child(
                                    div()
                                        .flex_1()
                                        .on_key_down(cx.listener(
                                            |modal, event: &KeyDownEvent, _window, cx| {
                                                if event.keystroke.key == "enter" {
                                                    modal.save(cx);
                                                }
                                            },
                                        ))
                                        .child(Input::new(
                                            "custom-status-text",
                                            &self.input,
                                            InputProps {
                                                variant: Variant::Plain,
                                                full_width: true,
                                                ..InputProps::default()
                                            },
                                        )),
                                ),
                        ),
                )
                .child(
                    Checkbox::new(
                        "custom-status-sync-lyrics",
                        CheckboxProps {
                            checked: sync_lyrics,
                            ..CheckboxProps::default()
                        },
                    )
                    .label(t("common:customStatus.syncLyrics"))
                    .on_change(move |checked, _window, cx| {
                        let _ =
                            lyrics_chat.update(cx, |chat, cx| chat.set_sync_lyrics(checked, cx));
                    }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(1.5))
                .px(theme_spacing(2.5))
                .pb(theme_spacing(2.5))
                .child(
                    div().flex_1().min_w_0().child(
                        Select::new(
                            "custom-status-duration",
                            SelectProps {
                                variant: Variant::Plain,
                                color: ColorValue::Theme(Color::Neutral),
                                size: SizeValue::Size(Size::Sm),
                                ..SelectProps::default()
                            },
                            duration_options,
                            Some(selected_duration),
                        )
                        .on_change({
                            let entity = entity.clone();
                            move |value, _window, cx| {
                                entity.update(cx, |modal, cx| {
                                    modal.duration_ms = value.parse().ok();
                                    cx.notify();
                                });
                            }
                        }),
                    ),
                )
                .child(
                    div().min_w(px(SAVE_MIN_WIDTH)).flex_none().child(
                        Button::new(
                            "custom-status-save",
                            t("common:save"),
                            ButtonProps {
                                color: ButtonColor::from(Color::Primary),
                                disabled: !can_save,
                                full_width: true,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(|modal, _event, _window, cx| modal.save(cx))),
                    ),
                ),
        );
        div()
            .child(Modal::new("custom-status-modal", close_handler, card).show_close_button(false))
            .children(self.emoji_picker_overlay())
    }
}
