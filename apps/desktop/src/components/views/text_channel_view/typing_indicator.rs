use super::*;
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::components::user_typing_trio::{UserTypingTrioProps, user_typing_trio};
use mutualzz_i18n::t;

impl MessagePane {
    pub(super) fn typing_indicator(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !account_settings_store::messages(cx).show_typing_indicators {
            return None;
        }
        let chat = self.chat_view.upgrade()?;
        let (user_ids, mut users, next_expiry) =
            chat.read(cx).typing_in_channel(&self.channel_id, cx);
        if let Some(expires_at) = next_expiry
            && self.typing_refresh_at != Some(expires_at)
        {
            self.typing_refresh_at = Some(expires_at);
            self._typing_refresh = cx.spawn(async move |pane, cx| {
                let wait = expires_at.saturating_duration_since(Instant::now());
                cx.background_executor().timer(wait).await;
                let _ = pane.update(cx, |pane, cx| {
                    pane.typing_refresh_at = None;
                    cx.notify();
                });
            });
        }
        for author in self
            .messages
            .messages()
            .iter()
            .filter_map(|message| message.author.as_ref())
        {
            users
                .entry(author.id.clone())
                .or_insert_with(|| author.clone());
        }
        let typists: Vec<User> = user_ids
            .iter()
            .filter_map(|user_id| users.get(user_id).cloned())
            .collect();
        let space_id = self
            .client_state
            .read(cx)
            .channels
            .get(&self.channel_id)
            .and_then(|channel| channel.space_id.clone());
        let custom_texts: Vec<Option<String>> = {
            let state = self.client_state.read(cx);
            typists
                .iter()
                .take(2)
                .map(|user| {
                    crate::utils::typing_emojis::resolve_user_typing_text(
                        state,
                        Some(user),
                        space_id.as_deref(),
                        cx,
                    )
                })
                .collect()
        };
        let has_custom: Vec<bool> = custom_texts.iter().map(Option::is_some).collect();
        let segments = typing_segments(typists.len(), &has_custom)?;
        let member_styles: Vec<Option<mutualzz_protocol::DisplayNameStyle>> = {
            let state = self.client_state.read(cx);
            typists
                .iter()
                .map(|user| {
                    space_id.as_deref().and_then(|space_id| {
                        state.known_member_name_style(space_id, &user.id).cloned()
                    })
                })
                .collect()
        };
        let secondary = cx.theme().typography.colors.secondary;
        let mut text_parts = Vec::new();
        for segment in segments {
            match segment {
                TypingSegment::Text(text) => {
                    text_parts.push(div().whitespace_nowrap().child(text).into_any_element())
                }
                TypingSegment::CustomText(index) => {
                    if let Some(Some(custom_text)) = custom_texts.get(index) {
                        text_parts.push(
                            div()
                                .whitespace_nowrap()
                                .child(custom_text.clone())
                                .into_any_element(),
                        );
                    }
                }
                TypingSegment::Name(index) => {
                    let Some(user) = typists.get(index) else {
                        continue;
                    };
                    let trio = user_typing_trio(
                        UserTypingTrioProps {
                            id: SharedString::from(format!(
                                "typing-trio-{}-{}",
                                self.channel_id, user.id
                            )),
                            user: Some(user),
                            space_id: space_id.as_deref(),
                            emoji_size: 16.0,
                            dot_size: 5.0,
                        },
                        self.client_state.read(cx),
                        &self.rest,
                        cx,
                    );
                    let name = user_display_name(
                        UserDisplayNameProps {
                            id: SharedString::from(format!(
                                "typing-name-{}-{}",
                                self.channel_id, user.id
                            )),
                            text: user.display_name(),
                            user_id: Some(&user.id),
                            style: member_styles
                                .get(index)
                                .and_then(Option::as_ref)
                                .or(user.display_name_style.as_ref()),
                            fallback_color: None,
                        },
                        div,
                        window,
                        cx,
                    );
                    text_parts.push(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.5))
                            .child(trio)
                            .child(name)
                            .into_any_element(),
                    );
                }
            }
        }
        Some(
            paper(
                PaperProps {
                    elevation: crate::components::paper::embossed(
                        TYPING_ELEVATION_EMBOSSED,
                        TYPING_ELEVATION,
                    ),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .p(theme_spacing(1.25))
            .rounded_t(px(COMPOSER_RADIUS))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .text_size(px(chat_text_size(cx)))
                    .text_color(secondary)
                    .children(text_parts),
            )
            .into_any_element(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TypingSegment {
    Name(usize),
    CustomText(usize),
    Text(String),
}

fn template_segments(
    template: &str,
    placeholder_segments: &dyn Fn(&str) -> Vec<TypingSegment>,
) -> Vec<TypingSegment> {
    let mut segments = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        let Some(length) = rest[start..].find("}}") else {
            break;
        };
        if start > 0 {
            segments.push(TypingSegment::Text(rest[..start].to_owned()));
        }
        let placeholder = rest[start + 2..start + length].trim();
        segments.extend(placeholder_segments(placeholder));
        rest = &rest[start + length + 2..];
    }
    if !rest.is_empty() {
        segments.push(TypingSegment::Text(rest.to_owned()));
    }
    segments
}

fn named_segments(key: &str) -> Vec<TypingSegment> {
    template_segments(&t(key), &|placeholder| {
        vec![TypingSegment::Name(usize::from(placeholder == "name2"))]
    })
}

fn person_placeholder(placeholder: &str, index: usize) -> TypingSegment {
    if placeholder == "text" {
        TypingSegment::CustomText(index)
    } else {
        TypingSegment::Name(index)
    }
}

fn person_segments(key: &str, index: usize) -> Vec<TypingSegment> {
    template_segments(&t(key), &|placeholder| {
        vec![person_placeholder(placeholder, index)]
    })
}

pub(super) fn typing_segments(count: usize, has_custom: &[bool]) -> Option<Vec<TypingSegment>> {
    let custom = |index: usize| has_custom.get(index).copied().unwrap_or(false);
    let segment_key = |index: usize| {
        if custom(index) {
            "chat:typing.segmentCustom"
        } else {
            "chat:typing.segment"
        }
    };
    Some(match count {
        0 => return None,
        1 if custom(0) => person_segments("chat:typing.oneCustom", 0),
        1 => named_segments("chat:typing.one"),
        2 if custom(0) || custom(1) => {
            template_segments(&t("chat:typing.twoCustom"), &|placeholder| {
                let index = usize::from(placeholder == "second");
                person_segments(segment_key(index), index)
            })
        }
        2 => named_segments("chat:typing.two"),
        _ => named_segments("chat:typing.many"),
    })
}
