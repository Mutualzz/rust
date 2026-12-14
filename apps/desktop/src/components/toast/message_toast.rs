use gpui::{AnyElement, App, Window, div, prelude::*, px};
use mutualzz_client::{MessageNotification, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use std::collections::HashMap;

use mutualzz_client::markdown::{MarkdownRole, parse_markdown_with_role};

use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::user::user_avatar::user_avatar;

const AVATAR_SIZE: f32 = 48.0;
const MAX_CHARS: usize = 400;
const MIN_WIDTH: f32 = 320.0;
const MAX_WIDTH: f32 = 520.0;
const VIEWPORT_WIDTH_RATIO: f32 = 0.36;
const CONTENT_MARGIN_TOP: f32 = 1.5;
const LINK_MARGIN_TOP: f32 = 2.0;

pub type OpenChannelHandler = Box<dyn Fn(&mut Window, &mut App)>;

fn skip_mention_token(rest: &str) -> Option<usize> {
    if let Some(after) = rest.strip_prefix("<@") {
        let after = after
            .strip_prefix('!')
            .or_else(|| after.strip_prefix('&'))
            .unwrap_or(after);
        let digits = after
            .chars()
            .take_while(|character| character.is_ascii_digit())
            .count();
        if digits > 0 && after[digits..].starts_with('>') {
            return Some(rest.len() - after.len() + digits + 1);
        }
        return None;
    }
    ["@everyone", "@here"]
        .into_iter()
        .find(|token| rest.starts_with(token))
        .map(str::len)
}

fn strip_mentions(content: &str) -> String {
    let mut stripped = String::with_capacity(content.len());
    let mut index = 0;
    while index < content.len() {
        let rest = &content[index..];
        if let Some(length) = skip_mention_token(rest) {
            index += length;
            continue;
        }
        let character = rest.chars().next().unwrap_or_default();
        stripped.push(character);
        index += character.len_utf8();
    }
    stripped
}

fn toast_text(content: &str) -> Option<String> {
    let plain = strip_mentions(content);
    if plain.trim().is_empty() {
        return None;
    }
    if plain.chars().count() > MAX_CHARS {
        let mut preview: String = plain.chars().take(MAX_CHARS).collect();
        preview.push('…');
        return Some(preview);
    }
    Some(plain)
}

pub fn message_toast(
    id: u64,
    notification: &MessageNotification,
    rest: &RestClient,
    on_open_channel: OpenChannelHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let viewport_width = f32::from(window.viewport_size().width);
    let max_width = (viewport_width * VIEWPORT_WIDTH_RATIO).clamp(MIN_WIDTH, MAX_WIDTH);
    let author_name = notification
        .author
        .as_ref()
        .map(|author| author.display_name().to_owned())
        .unwrap_or_else(|| t("chat:deletedUser"));

    let link = div()
        .flex()
        .flex_row()
        .mt(theme_spacing(LINK_MARGIN_TOP))
        .child(
            div()
                .id(("toast-open-channel", id))
                .cursor_pointer()
                .text_color(text_colors.accent)
                .underline()
                .child(t("chat:toast.openChannel"))
                .on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    on_open_channel(window, cx);
                }),
        );

    let body = match toast_text(&notification.content) {
        None => div()
            .flex()
            .flex_col()
            .child(
                div()
                    .mt(theme_spacing(CONTENT_MARGIN_TOP))
                    .typography(TypographyLevel::BodySm)
                    .text_color(text_colors.muted)
                    .child(t("chat:toast.onlyMentioned")),
            )
            .child(link),
        Some(text) => {
            let blocks = parse_markdown_with_role(&text, MarkdownRole::Preview);
            let markdown = markdown_renderer(
                &blocks,
                MarkdownContext {
                    key: &format!("toast-{id}"),
                    rest,
                    users: &HashMap::new(),
                    member_names: None,
                    member_cosmetics: None,
                    roles: &[],
                    text_color: text_colors.primary,
                    font_weight: None,
                    level: None,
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
            );
            div()
                .flex()
                .flex_col()
                .mt(theme_spacing(CONTENT_MARGIN_TOP))
                .child(div().max_w_full().child(markdown))
                .child(link)
        }
    };

    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(theme_spacing(1.25))
        .w_full()
        .max_w(px(max_width))
        .child(div().flex_none().child(user_avatar(
            notification.author.as_ref(),
            rest,
            AVATAR_SIZE,
            false,
            cx,
        )))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.75))
                .child(
                    div()
                        .typography(TypographyLevel::LabelSm)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .max_w_full()
                        .child(author_name),
                )
                .child(body),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_are_removed_like_electron() {
        assert_eq!(
            strip_mentions("<@123> hi <@!45> <@&6> @everyone @here!"),
            " hi    !"
        );
        assert_eq!(strip_mentions("<@abc> stays"), "<@abc> stays");
    }

    #[test]
    fn only_mentions_and_long_text() {
        assert_eq!(toast_text("<@1> @here "), None);
        let long_text = "é".repeat(MAX_CHARS + 5);
        let preview = toast_text(&long_text).unwrap();
        assert_eq!(preview.chars().count(), MAX_CHARS + 1);
        assert!(preview.ends_with('…'));
    }
}
