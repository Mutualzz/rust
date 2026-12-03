use super::*;
use mutualzz_i18n::t;

use crate::components::channel::message_search_result_row::{
    MessageSearchResultRowProps, blocked_search_result_row, message_search_result_row,
};
use crate::components::message::message_preview_content::{
    PreviewHandlers, message_preview_content,
};

pub type SearchSelect = Rc<dyn Fn(String, String, &mut Window, &mut App)>;

impl ChatView {
    pub(crate) fn search_result_rows(
        &mut self,
        space_id: Option<&str>,
        messages: &[mutualzz_protocol::Message],
        on_select: SearchSelect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let message_refs: Vec<&mutualzz_protocol::Message> = messages.iter().collect();
        let handlers = self.preview_handlers(&message_refs, cx);
        messages
            .iter()
            .map(|message| {
                self.search_result_row(space_id, message, &handlers, on_select.clone(), window, cx)
            })
            .collect()
    }

    pub(crate) fn open_search_result(
        &mut self,
        channel_id: &str,
        message_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.jump_to_message(channel_id, Some(message_id), window, cx);
    }

    fn search_display_name(&self, space_id: Option<&str>, author: &User, cx: &App) -> String {
        let state = self.state.read(cx);
        let member_name = space_id.and_then(|space_id| {
            state
                .known_space_member_users(space_id)
                .into_iter()
                .find(|(user, _nickname)| user.id == author.id)
                .map(|(user, nickname)| {
                    nickname
                        .map(str::to_owned)
                        .unwrap_or_else(|| user.display_name().to_owned())
                })
        });
        member_name
            .or_else(|| {
                state
                    .users
                    .get(&author.id)
                    .map(|user| user.display_name().to_owned())
            })
            .unwrap_or_else(|| author.display_name().to_owned())
    }

    pub(super) fn blocked_reveal(
        &self,
        key: &str,
        message: &mutualzz_protocol::Message,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl Fn(&mut Window, &mut App) + 'static + use<>> {
        let is_blocked = message
            .author_id
            .as_deref()
            .is_some_and(|author_id| self.state.read(cx).i_blocked(author_id));
        if !is_blocked {
            return None;
        }
        let revealed = window.use_keyed_state(
            SharedString::from(format!("{key}-revealed")),
            cx,
            |_window, _cx| false,
        );
        if *revealed.read(cx) {
            return None;
        }
        Some(move |_window: &mut Window, cx: &mut App| {
            revealed.update(cx, |is_revealed, cx| {
                *is_revealed = true;
                cx.notify();
            });
        })
    }

    fn search_result_row(
        &self,
        space_id: Option<&str>,
        message: &mutualzz_protocol::Message,
        handlers: &PreviewHandlers,
        on_select: SearchSelect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = format!("search-result-{}", message.id);
        if let Some(on_show) = self.blocked_reveal(&key, message, window, cx) {
            return blocked_search_result_row(SharedString::from(key), on_show, cx);
        }
        let author = message.author.clone();
        let display_name = author
            .as_ref()
            .map(|author| self.search_display_name(space_id, author, cx))
            .unwrap_or_else(|| t("chat:unknownUser").to_owned());
        let state = self.state.read(cx);
        let space =
            space_id.and_then(|space_id| state.spaces.iter().find(|space| space.id == space_id));
        let show_role_colors =
            crate::stores::account_settings_store::messages(cx).show_role_colors_in_messages;
        let author_color = author.as_ref().map(|author| {
            let role_ids = space
                .and_then(|space| space.members.as_ref())
                .and_then(|members| members.iter().find(|member| member.user_id == author.id))
                .map(|member| member.role_ids())
                .unwrap_or_default();
            let role_color = space.and_then(|space| {
                mutualzz_client::highest_role(space, role_ids.iter().map(String::as_str))
                    .and_then(|role| role.color.clone())
            });
            let accent = state
                .users
                .get(&author.id)
                .and_then(|user| user.accent_color.clone())
                .or_else(|| author.accent_color.clone());
            mutualzz_client::message_author_color(
                show_role_colors,
                role_color.as_deref(),
                accent.as_deref(),
            )
            .and_then(|color| mutualzz_ui_core::parse_color(&color))
            .unwrap_or(cx.theme().typography.colors.primary)
        });
        let is_mobile = author.as_ref().is_some_and(|author| {
            state
                .presences
                .get(&author.id)
                .and_then(|presence| presence.device.as_deref())
                == Some("mobile")
        });
        let time_label = chrono::DateTime::parse_from_rfc3339(&message.created_at)
            .map(|time| {
                mutualzz_client::message_search::format_search_result_time(
                    time.with_timezone(&chrono::Local),
                    chrono::Local::now(),
                )
            })
            .unwrap_or_default();
        let rest = self.rest.clone();
        let content = message_preview_content(&key, message, handlers, &rest, window, cx);
        let channel_id = message.channel_id.clone();
        let message_id = message.id.clone();
        message_search_result_row(
            MessageSearchResultRowProps {
                id: SharedString::from(key),
                author,
                display_name,
                author_color,
                is_mobile,
                time_label,
                content,
                on_click: Rc::new(move |window, cx| {
                    on_select(channel_id.clone(), message_id.clone(), window, cx)
                }),
            },
            &rest,
            cx,
        )
    }
}
