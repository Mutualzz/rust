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
        let segments = typing_segments(typists.len())?;
        let space_id = self
            .client_state
            .read(cx)
            .channels
            .get(&self.channel_id)
            .and_then(|channel| channel.space_id.clone());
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
                            .gap(px(6.0))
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
    Text(String),
}

fn template_segments(template: &str) -> Vec<TypingSegment> {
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
        segments.push(TypingSegment::Name(usize::from(placeholder == "name2")));
        rest = &rest[start + length + 2..];
    }
    if !rest.is_empty() {
        segments.push(TypingSegment::Text(rest.to_owned()));
    }
    segments
}

pub(super) fn typing_segments(count: usize) -> Option<Vec<TypingSegment>> {
    let key = match count {
        0 => return None,
        1 => "chat:typing.one",
        2 => "chat:typing.two",
        _ => "chat:typing.many",
    };
    Some(template_segments(&t(key)))
}
