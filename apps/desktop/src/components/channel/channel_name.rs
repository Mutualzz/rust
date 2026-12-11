use std::collections::HashMap;
use std::rc::Rc;

use gpui::{AnyElement, App, AppContext, Entity, Hsla, SharedString, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{
    MarkdownBlock, MarkdownInline, MarkdownRole, markdown_plain_text, parse_markdown_with_role,
};
use mutualzz_ui::{InputAtoms, InputState, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

use crate::components::channel_picker::ChannelPicker;
use crate::components::emoji_autocomplete::EmojiAutocomplete;
use crate::components::expression::expression_picker_trigger::ExpressionPickerTrigger;
use crate::components::markdown::hover_toolbar::HoverToolbar;
use crate::components::markdown::markdown_input::element::MarkdownInputElements;
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::mention_picker::MentionPicker;
use crate::stores::{client_state_store, rest_client_store};

pub struct ChannelNameLook {
    pub level: Option<TypographyLevel>,
    pub text_color: Hsla,
    pub hash: bool,
}

pub fn channel_name_plain(name: &str) -> String {
    markdown_plain_text(name, MarkdownRole::Label)
}

pub fn channel_name_input(
    rest: &RestClient,
    placeholder: impl Into<SharedString>,
    cx: &mut App,
) -> Entity<InputState> {
    let atoms: Rc<dyn InputAtoms> = Rc::new(MarkdownInputElements::new(
        rest.clone(),
        Rc::new(|_user_id: &str, _cx: &App| None),
        Rc::new(|_role_id: &str, _cx: &App| None),
    ));
    let placeholder = placeholder.into();
    cx.new(|cx| {
        InputState::new(cx)
            .with_atoms(atoms)
            .with_placeholder(placeholder)
    })
}

pub fn channel_name(
    key: &str,
    name: &str,
    look: ChannelNameLook,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(rest) = rest_client_store::get(cx) else {
        let text = format!(
            "{}{}",
            if look.hash { "#" } else { "" },
            channel_name_plain(name)
        );
        let plain = match look.level {
            Some(level) => div().typography(level),
            None => div(),
        };
        return plain
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .text_color(look.text_color)
            .child(text)
            .into_any_element();
    };
    let rest = &rest;
    let blocks = parse_markdown_with_role(name, MarkdownRole::Label);
    let rendered = markdown_renderer(
        &blocks,
        MarkdownContext {
            key,
            rest,
            users: &HashMap::new(),
            member_names: None,
            member_cosmetics: None,
            roles: &[],
            text_color: look.text_color,
            font_weight: None,
            level: look.level,
            emoji_only: false,
            font_scale: 1.0,
            on_open_profile: None,
            block_effect: None,
            block_fill: None,
            line_clamp: Some(1),
            line_height: None,
        },
        window,
        cx,
    );
    if !look.hash {
        return rendered;
    }
    let hash = match look.level {
        Some(level) => div().typography(level),
        None => div(),
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .overflow_hidden()
        .child(hash.flex_none().text_color(look.text_color).child("#"))
        .child(div().flex_1().min_w_0().overflow_hidden().child(rendered))
        .into_any_element()
}

pub struct ChannelNameInTextLook {
    pub level: Option<TypographyLevel>,
    pub text_color: Hsla,
    pub bold: bool,
}

const NAME_PLACEHOLDER: &str = "\u{e000}";

pub fn channel_name_in_text(
    key: &str,
    sentence: impl Fn(&str) -> String,
    name: &str,
    look: ChannelNameInTextLook,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let formatted = sentence(NAME_PLACEHOLDER);
    let Some((before, after)) = formatted.split_once(NAME_PLACEHOLDER) else {
        return text_block(formatted, &look);
    };
    let Some(rest) = rest_client_store::get(cx) else {
        return text_block(sentence(&channel_name_plain(name)), &look);
    };
    let mut inlines = vec![MarkdownInline::Text(before.to_owned())];
    for block in parse_markdown_with_role(name, MarkdownRole::Label) {
        if let MarkdownBlock::Paragraph(children) | MarkdownBlock::Inline(children) = block {
            inlines.extend(children);
        }
    }
    inlines.push(MarkdownInline::Text(after.replace(NAME_PLACEHOLDER, "")));
    let inlines = if look.bold {
        vec![MarkdownInline::Strong(inlines)]
    } else {
        inlines
    };
    markdown_renderer(
        &[MarkdownBlock::Paragraph(inlines)],
        MarkdownContext {
            key,
            rest: &rest,
            users: &HashMap::new(),
            member_names: None,
            member_cosmetics: None,
            roles: &[],
            text_color: look.text_color,
            font_weight: None,
            level: look.level,
            emoji_only: false,
            font_scale: 1.0,
            on_open_profile: None,
            block_effect: None,
            block_fill: None,
            line_clamp: None,
            line_height: None,
        },
        window,
        cx,
    )
}

fn text_block(text: String, look: &ChannelNameInTextLook) -> AnyElement {
    let block = match look.level {
        Some(level) => div().typography(level),
        None => div(),
    };
    block
        .when(look.bold, |block| block.font_weight(gpui::FontWeight::BOLD))
        .text_color(look.text_color)
        .child(text)
        .into_any_element()
}

pub fn channel_name_option_content(
    key: String,
    name: String,
    hash: bool,
) -> mutualzz_ui::OptionContent {
    Rc::new(move |window: &mut Window, cx: &mut App| {
        let text_color = mutualzz_ui::ActiveTheme::theme(cx)
            .typography
            .colors
            .primary;
        channel_name(
            &key,
            &name,
            ChannelNameLook {
                level: None,
                text_color,
                hash,
            },
            window,
            cx,
        )
    })
}

pub struct ChannelTextAddonsOptions<'a> {
    pub id: &'a str,
    pub input: &'a Entity<InputState>,
    pub rest: &'a RestClient,
    pub space_id: Option<String>,
    pub channel_id: Option<String>,
    pub mentions: bool,
    pub timestamp_picker: bool,
    pub label_formatting: bool,
    pub style_formatting: bool,
}

pub struct ChannelTextAddons {
    emojis: Option<Entity<EmojiAutocomplete>>,
    toolbar: Entity<HoverToolbar>,
    channels: Option<Entity<ChannelPicker>>,
    mentions: Option<Entity<MentionPicker>>,
    picker: Option<Entity<ExpressionPickerTrigger>>,
}

impl ChannelTextAddons {
    pub fn new(options: ChannelTextAddonsOptions, cx: &mut App) -> Self {
        let client_state = client_state_store::get(cx);
        let toolbar = {
            let input = options.input.clone();
            let label_formatting = options.label_formatting;
            let style_formatting = options.style_formatting;
            cx.new(|cx| {
                let toolbar = HoverToolbar::new(input, cx);
                let toolbar = if label_formatting {
                    toolbar.label_formatting()
                } else {
                    toolbar
                };
                if style_formatting {
                    toolbar
                } else {
                    toolbar.without_style_formatting()
                }
            })
        };
        let emojis = client_state.clone().map(|state| {
            let input = options.input.clone();
            let rest = options.rest.clone();
            let channel_id = options.channel_id.clone();
            cx.new(|cx| EmojiAutocomplete::new(input, state, rest, channel_id, false, cx))
        });
        let channels =
            client_state
                .clone()
                .zip(options.space_id.clone())
                .map(|(state, space_id)| {
                    let input = options.input.clone();
                    cx.new(|cx| ChannelPicker::new(input, state, space_id, cx))
                });
        let mentions = if options.mentions {
            client_state
                .clone()
                .zip(options.channel_id.clone())
                .map(|(state, channel_id)| {
                    let input = options.input.clone();
                    let rest = options.rest.clone();
                    let space_id = options.space_id.clone();
                    cx.new(|cx| MentionPicker::new(input, state, rest, space_id, channel_id, cx))
                })
        } else {
            None
        };
        let picker = client_state.map(|state| {
            let id = SharedString::from(format!("{}-expressions", options.id));
            let input = options.input.clone();
            let rest = options.rest.clone();
            let timestamp_picker = options.timestamp_picker;
            cx.new(|cx| {
                let trigger = ExpressionPickerTrigger::new(id, input, rest, state, cx).emoji_only();
                if timestamp_picker {
                    trigger.with_timestamp_picker()
                } else {
                    trigger
                }
            })
        });
        Self {
            emojis,
            toolbar,
            channels,
            mentions,
            picker,
        }
    }

    pub fn picker_element(&self) -> Option<AnyElement> {
        self.picker.clone().map(IntoElement::into_any_element)
    }

    pub fn overlays(&self) -> Vec<AnyElement> {
        let mut overlays = vec![self.toolbar.clone().into_any_element()];
        overlays.extend(self.emojis.clone().map(IntoElement::into_any_element));
        overlays.extend(self.channels.clone().map(IntoElement::into_any_element));
        overlays.extend(self.mentions.clone().map(IntoElement::into_any_element));
        overlays
    }
}
