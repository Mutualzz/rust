use super::*;
use crate::components::channel::channel_name::{ChannelNameInTextLook, channel_name_in_text};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use mutualzz_client::automod::{
    AUTOMOD_TIMEOUT_OPTIONS, SPAM_CHECK_KEYS, TRIGGER_SPAM, automod_alert_of,
    is_automod_alert_message, is_automod_notice,
};
use mutualzz_client::system_channel::{
    SUPPRESS_JOIN_NOTIFICATION_REPLIES, has_system_channel_flag, is_member_join_message,
    member_join_line_key,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::Variant;

const AUTOMOD_CARD_RADIUS: f32 = 8.0;
const AUTOMOD_CARD_MAX_WIDTH: f32 = 520.0;
const AUTOMOD_AVATAR_SIZE: f32 = 28.0;

impl MessagePane {
    pub(super) fn author_cosmetics(
        &self,
        message: &Message,
        cx: &App,
    ) -> Option<mutualzz_protocol::EquippedCosmetics> {
        message
            .member
            .as_ref()
            .and_then(|member| member.equipped_cosmetics.clone())
            .or_else(|| {
                let author_id = message.author_id.as_deref()?;
                let state = self.client_state.read(cx);
                let space_id = state.channels.get(&message.channel_id)?.space_id.clone()?;
                state.known_member_cosmetics(&space_id, author_id).cloned()
            })
    }

    pub(super) fn author_member_avatar(&self, message: &Message, cx: &App) -> Option<String> {
        let author_id = message.author_id.as_deref()?;
        let state = self.client_state.read(cx);
        let space_id = state
            .channels
            .get(&message.channel_id)?
            .space_id
            .as_deref()?;
        state
            .known_member_avatar(space_id, author_id)
            .map(str::to_owned)
    }

    pub(super) fn resolve_author(&self, message: &Message, cx: &App) -> Option<User> {
        let cached = message.author_id.as_deref().and_then(|author_id| {
            self.chat_view
                .upgrade()
                .and_then(|chat| chat.read(cx).known_user(author_id, cx))
                .or_else(|| {
                    self.messages.messages().iter().find_map(|candidate| {
                        candidate
                            .author
                            .as_ref()
                            .filter(|author| author.id == author_id)
                            .cloned()
                    })
                })
        });
        cached.or_else(|| message.author.clone())
    }

    pub(super) fn coded_link_elements(
        &self,
        message: &Message,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(links) = message.coded_links.as_ref() else {
            return Vec::new();
        };
        let Some(chat) = self.chat_view.upgrade() else {
            return Vec::new();
        };
        links
            .iter()
            .map(|link| {
                let target_user_id = link
                    .user
                    .as_ref()
                    .or(link.inviter.as_ref())
                    .map(|user| user.id.clone());
                let relationship_type = target_user_id
                    .as_deref()
                    .and_then(|user_id| chat.read(cx).relationship_type_with(user_id, cx));
                let add_code = link.code.clone();
                let add_pane = cx.weak_entity();
                let add_chat = self.chat_view.clone();
                let open_code = link.code.clone();
                let open_chat = self.chat_view.clone();
                coded_link_preview(
                    link,
                    &self.rest,
                    CodedLinkProps {
                        current_user_id: self.current_user_id.clone(),
                        relationship_type,
                        adding_friend: self.adding_friend_codes.contains(&link.code),
                        on_add_friend: Rc::new(move |_window, cx| {
                            let code = add_code.clone();
                            let done_pane = add_pane.clone();
                            let done_code = code.clone();
                            let _ = add_pane.update(cx, |pane, cx| {
                                pane.adding_friend_codes.insert(code.clone());
                                cx.notify();
                            });
                            let _ = add_chat.update(cx, |chat, cx| {
                                chat.accept_friend_invite(
                                    code,
                                    Box::new(move |_succeeded, cx| {
                                        let _ = done_pane.update(cx, |pane, cx| {
                                            pane.adding_friend_codes.remove(&done_code);
                                            cx.notify();
                                        });
                                    }),
                                    cx,
                                );
                            });
                        }),
                        on_open: Rc::new(move |_window, cx| {
                            let _ = open_chat.update(cx, |chat, cx| {
                                chat.open_invite(open_code.clone(), cx);
                            });
                        }),
                    },
                    window,
                    cx,
                )
            })
            .collect()
    }

    pub(super) fn embed_elements(
        &self,
        message: &Message,
        reveal_all_spoilers: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let preferences = account_settings_store::messages(cx).clone();
        if !preferences.show_link_embeds {
            return Vec::new();
        }
        let in_nsfw_channel = self
            .client_state
            .read(cx)
            .channel_is_nsfw(&message.channel_id);
        let Some(embeds) = message.embeds.as_ref() else {
            return Vec::new();
        };
        let chat_view = self.chat_view.clone();
        let on_toggle_favorite: FavoriteToggle = Rc::new(move |entry, _window, cx| {
            let current = account_settings_store::messages(cx).favorite_gifs.clone();
            let next = mutualzz_client::toggle_favorite_gif(&current, &entry);
            let _ = chat_view.update(cx, |chat, cx| {
                chat.handle_messages_action(
                    MessagesAction::Patch(mutualzz_protocol::MessagePreferencesPatch {
                        favorite_gifs: Some(next),
                        ..mutualzz_protocol::MessagePreferencesPatch::default()
                    }),
                    cx,
                );
            });
        });
        embeds
            .iter()
            .enumerate()
            .filter_map(|(index, embed)| {
                let key = format!("embed-{}-{index}", message.id);
                if let (true, Some(post)) = (embed.embed_type == "post", embed.post.as_ref()) {
                    let post_id = post.id.clone();
                    let post_chat = self.chat_view.clone();
                    return Some(post_embed_preview(
                        post,
                        PostPreviewProps {
                            key,
                            rest: &self.rest,
                            on_open: Rc::new(move |window, cx| {
                                let post_id = post_id.clone();
                                let _ = post_chat.update(cx, |chat, cx| {
                                    chat.navigate(
                                        mutualzz_client::navigation::AppRoute::FeedPost(post_id),
                                        window,
                                        cx,
                                    )
                                });
                            }),
                            compact: false,
                        },
                        window,
                        cx,
                    ));
                }
                let reveal_key = key.clone();
                let pane = cx.weak_entity();
                message_embed(
                    embed,
                    EmbedProps {
                        revealed: reveal_all_spoilers || self.revealed_spoilers.contains(&key),
                        key,
                        on_reveal: Rc::new(move |_window, cx| {
                            let _ = pane.update(cx, |pane, cx| {
                                pane.reveal_spoiler(reveal_key.clone(), cx);
                            });
                        }),
                        autoplay: preferences.gif_autoplay,
                        favorite_gifs: &preferences.favorite_gifs,
                        on_toggle_favorite: on_toggle_favorite.clone(),
                        compact: false,
                        nsfw_blur: embed.nsfw == Some(true) && !in_nsfw_channel,
                    },
                    window,
                    cx,
                )
            })
            .collect()
    }

    pub(super) fn render_message(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        let Some(message) = self.messages.messages().get(index) else {
            return div().into_any_element();
        };
        if is_system_message(message) {
            let row = self.render_system_message(index, window, cx);
            return self.row_frame(index, Some(row), window, cx);
        }
        let blocked_run = self.messages.blocked_run(index, &self.blocked_user_ids);
        if blocked_run.is_some_and(|run| run.hides(index)) {
            return self.row_frame(index, None, window, cx);
        }
        let pane = cx.weak_entity();
        let reveal_pane = pane.clone();
        let image_pane = pane.clone();
        let attachment_handlers = AttachmentHandlers {
            on_reveal: Rc::new(move |attachment, _window, cx| {
                let attachment_id = attachment.id.clone();
                let _ = reveal_pane.update(cx, |pane, cx| pane.reveal_spoiler(attachment_id, cx));
            }),
            on_open_image: Rc::new(move |attachment, _window, cx| {
                let attachment = attachment.clone();
                let _ = image_pane.update(cx, |pane, cx| {
                    pane.image_viewer = Some(attachment);
                    cx.notify();
                });
            }),
        };
        let reveal_all_spoilers = account_settings_store::messages(cx).reveal_all_spoilers;
        let embed_elements = self.embed_elements(message, reveal_all_spoilers, window, cx);
        let coded_link_elements = self.coded_link_elements(message, window, cx);
        let in_nsfw_channel = self
            .client_state
            .read(cx)
            .channel_is_nsfw(&message.channel_id);
        let attachment_elements: Vec<AnyElement> = message
            .attachments
            .iter()
            .map(|attachment| {
                message_attachment(
                    attachment,
                    reveal_all_spoilers || self.revealed_spoilers.contains(&attachment.id),
                    attachment.is_nsfw() && !in_nsfw_channel,
                    attachment_handlers.clone(),
                    window,
                    cx,
                )
            })
            .collect();
        let pending_attachments = self.messages.pending_attachments(&message.id);
        let pending_attachments_element = (!pending_attachments.is_empty()).then(|| {
            pending_attachments_element(
                pending_attachments,
                self.messages.queued_progress(&message.id),
                cx,
            )
        });
        let content = message.content.clone().unwrap_or_default();
        let queued_status = self.messages.queued_status(&message.id).cloned();
        let is_sent = queued_status.is_none();
        let is_sending = queued_status == Some(QueuedMessageStatus::Sending);
        let flight_text_probe = self.send_flight_text_probe(message);
        let is_failed = matches!(queued_status, Some(QueuedMessageStatus::Failed(_)));
        let sticker_elements: Vec<AnyElement> = message
            .expressions
            .iter()
            .flatten()
            .filter(|expression| {
                expression.expression_type == mutualzz_protocol::EXPRESSION_TYPE_STICKER
            })
            .map(|sticker| {
                crate::components::message::message_sticker::message_sticker(
                    &message.id,
                    sticker,
                    &self.rest,
                    window,
                    cx,
                )
            })
            .collect();
        let is_editing = self.editing_message_id.as_deref() == Some(message.id.as_str());
        let edit_element = is_editing.then(|| self.render_edit_input(cx));
        let hide_invite_url = mutualzz_client::links::should_hide_invite_url_content(
            Some(content.as_str()),
            message.coded_links.as_ref().map_or(0, Vec::len),
        );
        let trimmed_content = content.trim();
        let is_only_gif_url = message
            .embeds
            .as_ref()
            .is_some_and(|embeds| embeds.iter().any(|embed| embed.embed_type == "gifv"))
            && !trimmed_content.contains(' ')
            && crate::components::post::post_card::is_gif_url(trimmed_content);
        let markdown_element = (!is_editing
            && !content.is_empty()
            && !hide_invite_url
            && !is_only_gif_url)
            .then(|| {
                let blocks = markdown_blocks_for(&mut self.markdown_cache, &message.id, &content);
                let roles = if markdown_has_mentions(&blocks, &MentionKind::Role) {
                    space_roles(&self.chat_view, &self.channel_id, cx)
                } else {
                    Vec::new()
                };
                let (users, member_names, member_cosmetics) = mention_users(
                    &blocks,
                    self.messages.messages(),
                    &self.client_state,
                    &self.channel_id,
                    cx,
                );
                markdown_renderer(
                    &blocks,
                    MarkdownContext {
                        line_clamp: None,
                        line_height: None,
                        block_effect: None,
                        block_fill: None,
                        on_open_profile: Some(crate::routes::authenticated::profile_popout_opener(
                            self.chat_view.clone(),
                        )),
                        key: &message.id,
                        rest: &self.rest,
                        users: &users,
                        member_names: Some(&member_names),
                        member_cosmetics: Some(&member_cosmetics),
                        roles: &roles,
                        text_color: if is_failed {
                            colors.danger
                        } else {
                            text_colors.primary
                        },
                        font_weight: None,
                        level: None,
                        emoji_only: is_emoji_only_message(&content),
                        font_scale: account_settings_store::messages(cx).chat_font_scale,
                    },
                    window,
                    cx,
                )
            });
        let edited_marker = (message.edited && markdown_element.is_some()).then(|| {
            Tooltip::new(
                SharedString::from(format!("edited-{}", message.id)),
                TooltipProps {
                    placement: TooltipPlacement::Right,
                    offset: px(EDITED_TOOLTIP_OFFSET),
                    ..crate::components::tooltip::props(full_timestamp(
                        message.updated_at.as_deref().unwrap_or(&message.created_at),
                    ))
                },
            )
            .child(
                div()
                    .ml(theme_spacing(0.25))
                    .user_select_none()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(text_colors.muted)
                    .child(t("chat:message.edited")),
            )
        });
        let thread_chip = is_sent
            .then(|| {
                crate::components::thread::thread_chip::thread_chip(
                    message,
                    &self.client_state,
                    window,
                    cx,
                )
            })
            .flatten();
        let show_reactions = is_sent
            && !message.reactions.is_empty()
            && self.editing_message_id.as_deref() != Some(message.id.as_str());
        let toggle_pane = pane.clone();
        let toggle_message_id = message.id.clone();
        let on_toggle_reaction: ReactionToggleHandler = Rc::new(move |emoji, _window, cx| {
            let message_id = toggle_message_id.clone();
            let _ = toggle_pane.update(cx, |pane, cx| pane.toggle_reaction(message_id, emoji, cx));
        });
        let author_hidden = message
            .author
            .as_ref()
            .is_none_or(|author| is_system_author(author) && !is_system_message(message));
        let author_name = if author_hidden {
            t("chat:unknown").to_owned()
        } else {
            message
                .member
                .as_ref()
                .and_then(|member| member.nickname.clone())
                .filter(|nickname| !nickname.is_empty())
                .or_else(|| {
                    message
                        .author
                        .as_ref()
                        .map(|author| author.display_name().to_owned())
                })
                .unwrap_or_else(|| t("chat:unknown").to_owned())
        };
        let author_pronouns = message
            .author
            .as_ref()
            .filter(|_author| !author_hidden)
            .and_then(|author| author.pronouns.clone())
            .filter(|pronouns| !pronouns.is_empty());
        let show_role_colors = account_settings_store::messages(cx).show_role_colors_in_messages;
        let (author_highest_role, author_icon_role) = self
            .chat_view
            .upgrade()
            .map(|chat| {
                chat.read(cx)
                    .author_roles(&self.channel_id, message.member.as_ref(), cx)
            })
            .unwrap_or_default();
        let role_color = show_role_colors
            .then(|| {
                self.chat_view.upgrade().and_then(|chat| {
                    chat.read(cx)
                        .author_role_color(&self.channel_id, message.member.as_ref(), cx)
                })
            })
            .flatten();
        let author_accent_color = message.author.as_ref().and_then(|author| {
            self.client_state
                .read(cx)
                .users
                .get(&author.id)
                .and_then(|user| user.accent_color.clone())
                .or_else(|| author.accent_color.clone())
        });
        let author_color = mutualzz_client::message_author_color(
            show_role_colors && !author_hidden,
            role_color.as_deref(),
            author_accent_color.as_deref(),
        )
        .and_then(|color| mutualzz_ui_core::parse_color(&color))
        .unwrap_or(text_colors.primary);
        let author_style = message
            .member
            .as_ref()
            .and_then(|member| member.display_name_style.clone())
            .or_else(|| {
                message.author.as_ref().and_then(|author| {
                    self.client_state
                        .read(cx)
                        .users
                        .get(&author.id)
                        .and_then(|user| user.display_name_style.clone())
                        .or_else(|| author.display_name_style.clone())
                })
            })
            .filter(|_style| !author_hidden);
        let author_style = if author_hidden {
            None
        } else {
            mutualzz_client::with_role_name_style(
                show_role_colors
                    .then(|| {
                        author_highest_role
                            .as_ref()
                            .map(mutualzz_client::role_name_style)
                    })
                    .flatten(),
                author_style,
                author_highest_role
                    .as_ref()
                    .is_some_and(mutualzz_client::role_overrides_member_style),
            )
        };
        let mut author_role_icon = if author_hidden {
            None
        } else {
            crate::components::role::role_icon::role_icon(
                author_icon_role.as_ref(),
                crate::components::role::role_icon::RoleIconProps::new(
                    format!("author-role-icon-{}", message.id),
                    px(TypographyLevel::BodyMd.style().font_size * 1.25),
                ),
                cx,
            )
        };
        let author_id = message.author.as_ref().map(|author| author.id.clone());
        let mut author_op_badge = {
            let state = self.client_state.read(cx);
            let is_original_poster = state.is_forum_post(&self.channel_id)
                && message.author_id.is_some()
                && state
                    .channels
                    .get(&self.channel_id)
                    .and_then(|channel| channel.thread.as_ref())
                    .and_then(|thread| thread.owner_id.as_deref())
                    == message.author_id.as_deref();
            (is_original_poster && !author_hidden).then(|| original_poster_badge(&message.id, cx))
        };
        let author_timeout_ends_at = {
            let state = self.client_state.read(cx);
            state
                .channels
                .get(&self.channel_id)
                .and_then(|channel| channel.space_id.as_deref())
                .filter(|space_id| {
                    mutualzz_client::permissions::has_permission(
                        state.own_space_permissions(space_id),
                        mutualzz_client::permissions::PERMISSION_MODERATE_MEMBERS,
                    )
                })
                .zip(message.author_id.as_deref())
                .and_then(|(space_id, author_id)| state.member_timeout_ends_at(space_id, author_id))
        };
        let mut author_label = Some(user_display_name(
            UserDisplayNameProps {
                id: SharedString::from(format!("author-name-{}", message.id)),
                text: &author_name,
                user_id: author_id.as_deref(),
                style: author_style.as_ref(),
                fallback_color: Some(author_color),
            },
            div,
            window,
            cx,
        ));
        let is_header = index == 0
            || blocked_run.is_some_and(|run| run.start == index)
            || !is_same_message_group(&self.messages.messages()[index - 1], message);
        let layout = message_layout(cx);
        let compact = layout.compact;
        let visual_header = is_header && !compact;
        let popout_opener =
            crate::routes::authenticated::profile_popout_opener(self.chat_view.clone());
        let popout_author = message.author.clone().filter(|_author| !author_hidden);
        let popout_name = author_name.clone();
        let popout_wrap = move |id: SharedString, element: AnyElement| -> AnyElement {
            match popout_author.clone() {
                Some(user) => {
                    let opener = popout_opener.clone();
                    let name = popout_name.clone();
                    crate::components::profile::trigger::profile_trigger(
                        id,
                        crate::components::profile::trigger::PopoverPlacement::Right,
                        element,
                        Rc::new(move |anchor, placement, window, cx| {
                            opener(
                                user.clone(),
                                Some(name.clone()),
                                anchor,
                                placement,
                                window,
                                cx,
                            )
                        }),
                    )
                }
                None => element,
            }
        };
        let author_cosmetics = self.author_cosmetics(message, cx);
        let author_member_avatar = self.author_member_avatar(message, cx);
        let header_avatar = visual_header.then(|| {
            let hover_message_id = message.id.clone();
            let is_hovered = self.hovered_avatar_message_id.as_deref() == Some(message.id.as_str());
            avatar::user_avatar_with_cosmetics(
                message.author.as_ref(),
                &self.rest,
                avatar::AVATAR_SIZE_LARGE,
                is_hovered,
                avatar::AvatarCosmetics {
                    member: author_cosmetics.as_ref(),
                    member_avatar: author_member_avatar.as_deref(),
                    ..avatar::AvatarCosmetics::default()
                },
                cx,
            )
            .id(SharedString::from(format!("avatar-{}", message.id)))
            .cursor_pointer()
            .on_hover(cx.listener(move |pane, hovered: &bool, _window, cx| {
                if *hovered {
                    pane.hovered_avatar_message_id = Some(hover_message_id.clone());
                } else if pane.hovered_avatar_message_id.as_deref()
                    == Some(hover_message_id.as_str())
                {
                    pane.hovered_avatar_message_id = None;
                }
                cx.notify();
            }))
        });
        let is_own_message = self.current_user_id.is_some()
            && self.current_user_id.as_deref() == message.author_id.as_deref();
        let can_react = is_sent && self.channel_allows(PERMISSION_ADD_REACTIONS, cx);
        let can_reply = is_sent && !is_own_message;
        let can_edit = is_sent && is_own_message;
        let can_delete = (is_own_message
            && mutualzz_client::system_channel::author_can_delete(message))
            || self
                .channel_permissions(cx)
                .is_some_and(|permissions| has_permission(permissions, PERMISSION_MANAGE_MESSAGES));
        let message_pinned = message.pinned;
        let is_pinned_notice =
            message.message_type == mutualzz_protocol::MESSAGE_TYPE_CHANNEL_PINNED;
        let thread_toolbar_action = is_sent
            .then(|| self.message_thread_action(&message.id, cx))
            .flatten();
        let show_toolbar = (is_sent || is_failed)
            && (can_react
                || can_reply
                || can_edit
                || can_delete
                || thread_toolbar_action.is_some());
        let toolbar_visible = self.hovered_row_id.as_deref() == Some(message.id.as_str())
            || self.hovered_toolbar_id.as_deref() == Some(message.id.as_str());
        let quick_items = if can_react && toolbar_visible {
            self.quick_reaction_items(TOOLBAR_QUICK_REACTION_LIMIT, cx)
        } else {
            Vec::new()
        };
        let has_quick_reactions = !quick_items.is_empty();
        let quick_buttons: Vec<AnyElement> = quick_items
            .into_iter()
            .map(|item| {
                let target_message_id = message.id.clone();
                let click_item = item.clone();
                let pane = cx.weak_entity();
                quick_reaction_button(
                    SharedString::from(format!("quick-react-{}-{}", message.id, item.key)),
                    &item,
                    TOOLBAR_BUTTON_SIZE,
                    move |_window, cx| {
                        let _ = pane.update(cx, |pane, cx| {
                            pane.quick_react(target_message_id.clone(), &click_item, cx);
                        });
                    },
                    cx,
                )
            })
            .collect();
        let message_content = message.content.clone().unwrap_or_default();
        let replied_source = (message.message_type == MESSAGE_TYPE_REPLY)
            .then(|| {
                message
                    .replied_to_id
                    .as_ref()
                    .and_then(|reply_id| {
                        self.messages
                            .messages()
                            .iter()
                            .find(|candidate| &candidate.id == reply_id)
                    })
                    .or(message.replied_to.as_deref())
            })
            .flatten();
        let replied_member_style = replied_source
            .and_then(|replied| replied.member.as_ref())
            .and_then(|member| member.display_name_style.clone());
        let is_reply_blocked = replied_source
            .and_then(|replied| replied.author_id.as_ref())
            .is_some_and(|author_id| self.blocked_user_ids.contains(author_id));
        let replied_author = replied_source.and_then(|replied| self.resolve_author(replied, cx));
        let replied_cosmetics =
            replied_source.and_then(|replied| self.author_cosmetics(replied, cx));
        let replied_member_avatar =
            replied_source.and_then(|replied| self.author_member_avatar(replied, cx));
        let reply_preview = (message.message_type == MESSAGE_TYPE_REPLY).then(|| {
            let replied_message = message
                .replied_to_id
                .as_ref()
                .and_then(|reply_id| {
                    self.messages
                        .messages()
                        .iter()
                        .find(|candidate| &candidate.id == reply_id)
                })
                .or(message.replied_to.as_deref())
                .filter(|_replied| !is_reply_blocked);
            let muted = text_colors.muted;
            let reply_content = match replied_message {
                Some(replied) => {
                    let replied_content = replied.content.clone().unwrap_or_default();
                    let reply_role_icon = self
                        .chat_view
                        .upgrade()
                        .and_then(|chat| {
                            chat.read(cx)
                                .author_roles(&self.channel_id, replied.member.as_ref(), cx)
                                .1
                        })
                        .and_then(|role| {
                            crate::components::role::role_icon::role_icon(
                                Some(&role),
                                crate::components::role::role_icon::RoleIconProps::new(
                                    format!("reply-role-icon-{}", message.id),
                                    px(TypographyLevel::BodyXs.style().font_size * 1.1),
                                ),
                                cx,
                            )
                        });
                    let blocks = markdown_blocks_for_role(
                        &mut self.markdown_cache,
                        &format!("reply-{}", replied.id),
                        &replied_content,
                        MarkdownRole::Preview,
                    );
                    let roles = if markdown_has_mentions(&blocks, &MentionKind::Role) {
                        space_roles(&self.chat_view, &self.channel_id, cx)
                    } else {
                        Vec::new()
                    };
                    let (users, member_names, member_cosmetics) = mention_users(
                        &blocks,
                        self.messages.messages(),
                        &self.client_state,
                        &self.channel_id,
                        cx,
                    );
                    let markdown = if is_member_join_message(replied) {
                        let replied_name = replied_author
                            .as_ref()
                            .map(|author| author.display_name().to_owned())
                            .unwrap_or_else(|| t("chat:unknown"));
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .truncate()
                            .child(t_args(
                                &member_join_line_key(&replied.id),
                                &[("name", &replied_name)],
                            ))
                            .into_any_element()
                    } else {
                        markdown_renderer(
                            &blocks,
                            MarkdownContext {
                                line_clamp: Some(1),
                                line_height: None,
                                block_effect: None,
                                block_fill: None,
                                on_open_profile: Some(
                                    crate::routes::authenticated::profile_popout_opener(
                                        self.chat_view.clone(),
                                    ),
                                ),
                                key: &format!("reply-{}-{}", message.id, replied.id),
                                rest: &self.rest,
                                users: &users,
                                member_names: Some(&member_names),
                                member_cosmetics: Some(&member_cosmetics),
                                roles: &roles,
                                text_color: muted,
                                font_weight: None,
                                level: Some(TypographyLevel::BodyXs),
                                emoji_only: false,
                                font_scale: 1.0,
                            },
                            window,
                            cx,
                        )
                    };
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(REPLY_CONTENT_GAP))
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .cursor_pointer()
                        .when(!compact, |reply| {
                            reply.child(avatar::user_avatar_with_cosmetics(
                                replied_author.as_ref(),
                                &self.rest,
                                REPLY_AVATAR_SIZE,
                                false,
                                avatar::AvatarCosmetics {
                                    member: replied_cosmetics.as_ref(),
                                    member_avatar: replied_member_avatar.as_deref(),
                                    ..avatar::AvatarCosmetics::default()
                                },
                                cx,
                            ))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(theme_spacing(0.5))
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(match replied_author.as_ref() {
                                    Some(author)
                                        if !is_system_author(author)
                                            || is_system_message(replied) =>
                                    {
                                        user_display_name(
                                            UserDisplayNameProps {
                                                id: SharedString::from(format!(
                                                    "reply-author-{}",
                                                    message.id
                                                )),
                                                text: author.display_name(),
                                                user_id: Some(&author.id),
                                                style: replied_member_style
                                                    .as_ref()
                                                    .or(author.display_name_style.as_ref()),
                                                fallback_color: None,
                                            },
                                            div,
                                            window,
                                            cx,
                                        )
                                    }
                                    _ => t("chat:unknown").into_any_element(),
                                })
                                .children(reply_role_icon),
                        )
                        .child(div().flex_1().min_w_0().overflow_hidden().child(markdown))
                }
                None => div().flex().flex_1().min_w_0().child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .italic()
                        .child(t(if is_reply_blocked {
                            "chat:reply.blockedMessage"
                        } else {
                            "chat:reply.replyPreviewMissing"
                        })),
                ),
            };
            let jump_target = replied_message.map(|replied| replied.id.clone());
            div()
                .id(SharedString::from(format!("reply-section-{}", message.id)))
                .flex()
                .flex_row()
                .items_center()
                .mb(theme_spacing(REPLY_MARGIN_BOTTOM))
                .when_some(jump_target, |section, target| {
                    section.on_click(cx.listener(move |pane, _event, _window, cx| {
                        pane.jump_to_message(target.clone(), cx);
                    }))
                })
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .self_stretch()
                        .items_end()
                        .justify_end()
                        .w(px(REPLY_CONNECTOR_AREA_WIDTH))
                        .pr(px(REPLY_CONNECTOR_PADDING_RIGHT))
                        .child(
                            div()
                                .w(px(REPLY_CONNECTOR_WIDTH))
                                .h(px(REPLY_CONNECTOR_HEIGHT))
                                .border_l(px(REPLY_CONNECTOR_BORDER))
                                .border_t(px(REPLY_CONNECTOR_BORDER))
                                .border_color(muted)
                                .rounded_tl(px(REPLY_CONNECTOR_RADIUS))
                                .opacity(REPLY_CONNECTOR_OPACITY),
                        ),
                )
                .child(reply_content)
        });
        let message_id = message.id.clone();
        let reactions = message.reactions.clone();

        let own_role_ids: Vec<String> = if message
            .mentions
            .iter()
            .any(|mention| mention.mention_type == "role")
        {
            self.chat_view
                .upgrade()
                .and_then(|chat| {
                    let state = chat.read(cx).client_state().read(cx);
                    let space_id = state.channels.get(&self.channel_id)?.space_id.clone()?;
                    state
                        .own_space_member(&space_id)
                        .map(|member| member.role_ids())
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let has_proper_mention = message.mentions.iter().any(|mention| {
            matches!(mention.mention_type.as_str(), "here" | "everyone")
                || (mention.mention_type == "user"
                    && self.current_user_id.is_some()
                    && mention.id.as_deref() == self.current_user_id.as_deref())
                || (mention.mention_type == "role"
                    && mention
                        .id
                        .as_ref()
                        .is_some_and(|role_id| own_role_ids.contains(role_id)))
        });

        let row_active = self.hovered_row_id.as_deref() == Some(message.id.as_str())
            || self.hovered_toolbar_id.as_deref() == Some(message.id.as_str());
        let row_hover_id = message.id.clone();
        let message_row = div()
            .id(SharedString::from(format!("message-row-{}", message.id)))
            .w_full()
            .on_hover(cx.listener(move |pane, hovered: &bool, _window, cx| {
                set_hovered(&mut pane.hovered_row_id, &row_hover_id, *hovered);
                cx.notify();
            }))
            .py(px(layout.padding_y))
            .when(is_header, |row| row.mt(px(layout.header_margin_top)))
            .flex()
            .flex_col()
            .relative()
            .group("message-row")
            .when(has_proper_mention, |row| {
                let warning = colors.warning;
                row.border_l_2().border_color(warning).bg(linear_gradient(
                    MENTION_GRADIENT_ANGLE,
                    linear_color_stop(with_alpha(warning, MENTION_HIGHLIGHT_ALPHA), 0.0),
                    linear_color_stop(transparent_black(), 1.0),
                ))
            })
            .on_mouse_up(
                MouseButton::Left,
                cx.listener({
                    let message_id = message_id.clone();
                    let message_content = message_content.clone();
                    move |pane, event: &MouseUpEvent, window, cx| {
                        if !is_sent
                            || event.click_count != 2
                            || window.is_over_text(event.position)
                            || pane.editing_message_id.as_deref() == Some(message_id.as_str())
                        {
                            return;
                        }
                        window.clear_text_selection();
                        if is_own_message {
                            pane.begin_edit(
                                message_id.clone(),
                                message_content.clone(),
                                window,
                                cx,
                            );
                        } else {
                            pane.begin_reply(message_id.clone(), cx);
                        }
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener({
                    let message_id = message_id.clone();
                    let message_content = message_content.clone();
                    move |pane, event: &MouseDownEvent, window, cx| {
                        if !is_sent
                            || pane.editing_message_id.as_deref() == Some(message_id.as_str())
                        {
                            return;
                        }
                        pane.show_message_context_menu(
                            MessageMenuTarget {
                                id: message_id.clone(),
                                content: message_content.clone(),
                                is_own: is_own_message,
                                quick_reactions: Vec::new(),
                                can_delete: false,
                                can_pin: false,
                                pinned: message_pinned,
                                is_pinned_notice,
                                link: None,
                                thread_action: None,
                            },
                            event.position,
                            window,
                            cx,
                        );
                    }
                }),
            )
            .when_some(reply_preview, |row, preview| row.child(preview))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .min_w_0()
                    .when(!visual_header, |row| row.items_center())
                    .child(
                        div()
                            .w(px(MESSAGE_INFO_WIDTH))
                            .flex()
                            .flex_none()
                            .flex_row()
                            .justify_center()
                            .pt(px(2.0))
                            .when_some(header_avatar, |info, avatar| {
                                info.child(popout_wrap(
                                    SharedString::from(format!("avatar-trigger-{message_id}")),
                                    avatar.into_any_element(),
                                ))
                            })
                            .when(!visual_header, |info| {
                                let time = div()
                                    .text_size(px(MESSAGE_TIME_FONT_SIZE))
                                    .text_color(text_colors.muted)
                                    .child(compact_time(&message.created_at));
                                if row_active {
                                    info.child(
                                        Tooltip::new(
                                            SharedString::from(format!(
                                                "compact-time-{message_id}"
                                            )),
                                            TooltipProps {
                                                placement: if message.edited {
                                                    TooltipPlacement::Top
                                                } else {
                                                    TooltipPlacement::Left
                                                },
                                                ..crate::components::tooltip::props(
                                                    full_timestamp(&message.created_at),
                                                )
                                            },
                                        )
                                        .child(time),
                                    )
                                } else {
                                    info.child(time.invisible())
                                }
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .flex_1()
                            .min_w_0()
                            .pr(theme_spacing(MESSAGE_CONTENT_PADDING_RIGHT))
                            .when(is_header && compact, |content| {
                                content.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_none()
                                        .items_baseline()
                                        .pb(theme_spacing(COMPACT_AUTHOR_PADDING_BOTTOM))
                                        .child(popout_wrap(
                                            SharedString::from(format!(
                                                "compact-author-trigger-{message_id}"
                                            )),
                                            message_author_row(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "compact-author-{message_id}"
                                                    )))
                                                    .when(!author_hidden, |name| {
                                                        name.cursor_pointer()
                                                            .hover(|style| style.underline())
                                                    })
                                                    .text_color(author_color)
                                                    .child(
                                                        author_label
                                                            .take()
                                                            .unwrap_or_else(|| div().into_any_element()),
                                                    ),
                                                author_role_icon.take(),
                                                author_op_badge.take(),
                                                author_pronouns.as_deref(),
                                                text_colors.muted,
                                            ),
                                        )),
                                )
                            })
                            .when(visual_header, |content| {
                                content.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_none()
                                        .items_center()
                                        .gap(theme_spacing(0.75))
                                        .min_w_0()
                                        .child(popout_wrap(
                                            SharedString::from(format!(
                                                "author-trigger-{message_id}"
                                            )),
                                            message_author_row(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "author-{message_id}"
                                                    )))
                                                    .when(!author_hidden, |name| {
                                                        name.cursor_pointer()
                                                            .hover(|style| style.underline())
                                                    })
                                                    .text_color(author_color)
                                                    .child(
                                                        author_label
                                                            .take()
                                                            .unwrap_or_else(|| div().into_any_element()),
                                                    ),
                                                author_role_icon.take(),
                                                author_op_badge.take(),
                                                author_pronouns.as_deref(),
                                                text_colors.muted,
                                            ),
                                        ))
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodySm)
                                                .text_color(text_colors.muted)
                                                .child("·"),
                                        )
                                        .child(
                                            Tooltip::new(
                                                SharedString::from(format!(
                                                    "header-time-{message_id}"
                                                )),
                                                crate::components::tooltip::props(full_timestamp(
                                                    &message.created_at,
                                                )),
                                            )
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .text_size(px(MESSAGE_TIME_FONT_SIZE))
                                                    .text_color(text_colors.muted)
                                                    .child(
                                                        if account_settings_store::messages(cx)
                                                            .uses_absolute_timestamps()
                                                        {
                                                            compact_time(&message.created_at)
                                                        } else {
                                                            header_time(&message.created_at)
                                                        },
                                                    ),
                                            ),
                                        )
                                        .children(author_timeout_ends_at.map(|ends_at| {
                                            let date = mutualzz_client::date_format::format_date(
                                                TIMEOUT_DATE_FORMAT,
                                                &ends_at.with_timezone(&Local),
                                            );
                                            Tooltip::new(
                                                SharedString::from(format!(
                                                    "header-timeout-{message_id}"
                                                )),
                                                crate::components::tooltip::props(t_args(
                                                    "space:moderation.timedOutUntil",
                                                    &[("date", &date)],
                                                )),
                                            )
                                            .child(mutualzz_ui::icon_slot(
                                                TIMEOUT_ICON_SIZE,
                                                Icon::new(IconName::Timer)
                                                    .weight(Weight::Fill)
                                                    .color(colors.danger),
                                            ))
                                        })),
                                )
                            })
                            .when(!sticker_elements.is_empty(), |content| {
                                content.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(theme_spacing(1.0))
                                        .mb(theme_spacing(1.0))
                                        .children(sticker_elements),
                                )
                            })
                            .children(edit_element)
                            .when_some(markdown_element, |content, markdown| {
                                content.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(theme_spacing(1.25))
                                        .when(is_sending, |row| row.opacity(SENDING_OPACITY))
                                        .when_some(flight_text_probe, |row, probe| {
                                            row.on_children_prepainted(
                                                move |children_bounds, _window, _cx| {
                                                    if let Some(bounds) = children_bounds.first() {
                                                        probe.set(Some(bounds.origin.y));
                                                    }
                                                },
                                            )
                                        })
                                        .child(markdown)
                                        .children(edited_marker),
                                )
                            })
                            .when(!attachment_elements.is_empty(), |content| {
                                content.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_start()
                                        .gap(theme_spacing(1.0))
                                        .pb(theme_spacing(0.25))
                                        .children(attachment_elements),
                                )
                            })
                            .children(pending_attachments_element)
                            .when(!embed_elements.is_empty(), |content| {
                                content.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .pb(theme_spacing(0.25))
                                        .children(embed_elements),
                                )
                            })
                            .when(!coded_link_elements.is_empty(), |content| {
                                content.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap(theme_spacing(1.0))
                                        .pb(theme_spacing(0.25))
                                        .children(coded_link_elements),
                                )
                            })
                            .children(thread_chip)
                            .when(show_reactions, |content| {
                                content.child(message_reactions(
                                    &self.channel_id,
                                    &message_id,
                                    &reactions,
                                    on_toggle_reaction,
                                    &self.rest,
                                    &self.client_state,
                                    cx,
                                ))
                            }),
                    ),
            )
            .when(show_toolbar && row_active, |row| {
                let toolbar_hover_id = message_id.clone();
                let react_message_id = message_id.clone();
                let toolbar_picker_bounds = self.toolbar_picker_bounds.clone();
                let reply_message_id = message_id.clone();
                let edit_message_id = message_id.clone();
                let edit_message_content = message_content.clone();
                let delete_message_id = message_id.clone();
                row.child(
                    div()
                        .absolute()
                        .top(px(if visual_header {
                            HEADER_TOOLBAR_TOP
                        } else {
                            COMPACT_TOOLBAR_TOP
                        }))
                        .right(px(TOOLBAR_INSET_RIGHT))
                        .id(SharedString::from(format!("message-toolbar-{message_id}")))
                        .on_hover(cx.listener(move |pane, hovered: &bool, _window, cx| {
                            set_hovered(&mut pane.hovered_toolbar_id, &toolbar_hover_id, *hovered);
                            cx.notify();
                        }))
                        .child(
                            paper(
                                PaperProps {
                                    elevation: crate::components::paper::embossed(
                                        TOOLBAR_ELEVATION_EMBOSSED,
                                        TOOLBAR_ELEVATION,
                                    ),
                                    surface_role: Some(if mutualzz_ui::has_wallpaper() {
                                        SurfaceRole::Wallpaper(
                                            mutualzz_ui_core::WallpaperSurfaceRole::Popout,
                                        )
                                    } else {
                                        SurfaceRole::Overlay(OverlaySurfaceRole::Toolbar)
                                    }),
                                    ..paper::default_props()
                                },
                                cx,
                            )
                            .p(theme_spacing(2.0))
                            .rounded(px(TOOLBAR_RADIUS))
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.25))
                            .when(can_react, |toolbar| {
                                toolbar.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(theme_spacing(0.75))
                                        .children(quick_buttons)
                                        .when(has_quick_reactions, |group| {
                                            group.child(
                                                div().self_stretch().opacity(QUICK_DIVIDER_OPACITY).child(
                                                    divider(
                                                        DividerProps {
                                                            orientation: DividerOrientation::Vertical,
                                                            ..DividerProps::default()
                                                        },
                                                        cx,
                                                    ),
                                                ),
                                            )
                                        })
                                        .child(crate::components::trigger_bounds::track_trigger_bounds(
                                            &toolbar_picker_bounds,
                                            toolbar_action(
                                                format!("react-{message_id}"),
                                                &t("chat:actions.addReaction"),
                                                IconName::Smiley,
                                                None,
                                                cx.listener(
                                                    move |pane, _event: &gpui::ClickEvent, window, cx| {
                                                        let trigger = pane.toolbar_picker_bounds.get();
                                                        pane.toggle_emoji_picker(
                                                            react_message_id.clone(),
                                                            trigger,
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                ),
                                                cx,
                                            ),
                                        )),
                                )
                            })
                            .when(can_reply, |toolbar| {
                                toolbar.child(toolbar_action(
                                    format!("reply-{message_id}"),
                                    &t("chat:actions.reply"),
                                    IconName::ArrowBendUpLeft,
                                    None,
                                    cx.listener(move |pane, _event, _window, cx| {
                                        pane.begin_reply(reply_message_id.clone(), cx);
                                    }),
                                    cx,
                                ))
                            })
                            .when_some(thread_toolbar_action, |toolbar, thread_action| {
                                let thread_message_id = message_id.clone();
                                let label = match &thread_action {
                                    mutualzz_client::threads::MessageThreadAction::Open(_) => {
                                        t("chat:threads.open")
                                    }
                                    mutualzz_client::threads::MessageThreadAction::Create {
                                        ..
                                    } => t("chat:threads.create"),
                                };
                                toolbar.child(toolbar_action(
                                    format!("thread-{message_id}"),
                                    &label,
                                    IconName::ChatsCircle,
                                    None,
                                    cx.listener(move |pane, _event, window, cx| {
                                        pane.run_thread_action(
                                            &thread_message_id,
                                            &thread_action,
                                            window,
                                            cx,
                                        );
                                    }),
                                    cx,
                                ))
                            })
                            .when(can_edit, |toolbar| {
                                toolbar.child(toolbar_action(
                                    format!("edit-{message_id}"),
                                    &t("chat:actions.edit"),
                                    IconName::PencilSimple,
                                    None,
                                    cx.listener(move |pane, _event, window, cx| {
                                        pane.begin_edit(
                                            edit_message_id.clone(),
                                            edit_message_content.clone(),
                                            window,
                                            cx,
                                        );
                                    }),
                                    cx,
                                ))
                            })
                            .when(can_delete, |toolbar| {
                                toolbar.child(toolbar_action(
                                    format!("delete-{message_id}"),
                                    &t("chat:actions.delete"),
                                    IconName::Trash,
                                    Some(ButtonColor::from(Color::Danger)),
                                    cx.listener(move |pane, _event, window, cx| {
                                        if is_failed {
                                            pane.remove_queued(&delete_message_id, cx);
                                        } else {
                                            pane.confirm_delete_message(
                                                delete_message_id.clone(),
                                                window,
                                                cx,
                                            );
                                        }
                                    }),
                                    cx,
                                ))
                            }),
                        ),
                )
            });

        self.row_frame(index, Some(message_row.into_any_element()), window, cx)
    }

    pub(super) fn list_welcome(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let dm_data = self
            .chat_view
            .upgrade()
            .and_then(|chat| chat.read(cx).dm_view_data(&self.channel_id, cx));
        match dm_data {
            Some(data) => dm_end_message(&data, cx).into_any_element(),
            None => {
                let channel_name = self
                    .channel_label
                    .strip_prefix("# ")
                    .unwrap_or(&self.channel_label)
                    .to_owned();
                let state = self.client_state.read(cx);
                let is_thread = state
                    .channels
                    .get(&self.channel_id)
                    .is_some_and(|channel| channel.is_thread());
                let is_forum_post = state.is_forum_post(&self.channel_id);
                let custom_icon = state
                    .channels
                    .get(&self.channel_id)
                    .filter(|channel| !channel.is_thread())
                    .and_then(|channel| stored_channel_custom_icon(channel, cx));
                space_end_message(
                    &channel_name,
                    self.can_read_history(cx),
                    is_thread,
                    is_forum_post,
                    custom_icon,
                    window,
                    cx,
                )
                .into_any_element()
            }
        }
    }

    pub(super) fn row_frame(
        &mut self,
        index: usize,
        row: Option<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let blocked_run = self.messages.blocked_run(index, &self.blocked_user_ids);
        let starts_blocked_run = blocked_run.is_some_and(|run| run.start == index);
        let is_expanded_run = blocked_run.is_some_and(|run| run.is_expanded);
        let blocked_notice = blocked_run
            .filter(|_run| starts_blocked_run)
            .map(|run| self.blocked_notice_row(index, run, cx));
        let highlight = self
            .messages
            .messages()
            .get(index)
            .map(|message| message.id.clone())
            .and_then(|message_id| self.highlight_color(&message_id, window, cx));
        let messages = self.messages.messages();
        let message = &messages[index];
        let show_date_separator =
            index == 0 || !is_same_local_day(&messages[index - 1].created_at, &message.created_at);
        let is_group_end = match &row {
            Some(_row) => messages
                .get(index + 1)
                .is_none_or(|next| !is_same_message_group(message, next)),
            None => starts_blocked_run,
        };
        let is_last = index + 1 == messages.len();
        let show_welcome = index == 0 && !self.messages.has_more_history();
        let show_history_skeleton = index == 0 && self.messages.has_more_history();
        let separator_label = show_date_separator
            .then(|| date_separator_label(&message.created_at, Local::now().date_naive()))
            .flatten();
        let keyboard_focusable = matches!(
            message.message_type,
            MESSAGE_TYPE_DEFAULT | MESSAGE_TYPE_REPLY
        );
        let is_focused_message = self.focused_message_id.as_deref() == Some(message.id.as_str());
        let show_focus_ring =
            is_focused_message && self.focus_visible && self.message_list_focus.is_focused(window);
        let focus_bounds = is_focused_message.then(|| self.focused_message_bounds.clone());
        let focus_message_id = message.id.clone();
        let flight_index = self.send_flight_index(message);
        let primary = cx.theme().colors.primary;
        let row = row.map(|row| {
            div()
                .relative()
                .when(keyboard_focusable, |wrapper| {
                    let message_pane = self.weak_self.clone();
                    wrapper.on_mouse_down(
                        MouseButton::Left,
                        move |event: &MouseDownEvent, window, cx| {
                            if event.click_count != 1 {
                                return;
                            }
                            let message_id = focus_message_id.clone();
                            let _ = message_pane.update(cx, |pane, cx| {
                                pane.focus_message_with_mouse(message_id, window, cx)
                            });
                        },
                    )
                })
                .when_some(focus_bounds, |wrapper, bounds| {
                    wrapper.on_children_prepainted(move |children_bounds, _window, _cx| {
                        bounds.set(children_bounds.first().copied());
                    })
                })
                .child(row)
                .when(show_focus_ring, |wrapper| {
                    wrapper.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(FOCUS_RING_RADIUS))
                            .border_2()
                            .border_color(primary),
                    )
                })
                .into_any_element()
        });
        let column = div()
            .w_full()
            .flex()
            .flex_col()
            .when(show_history_skeleton, |column| {
                column.child(
                    crate::components::skeletons::message_skeleton::message_list_skeleton(
                        "history",
                        mutualzz_i18n::t("chat:loading"),
                        crate::components::skeletons::message_skeleton::MORE_HISTORY_GROUP_COUNT,
                    ),
                )
            })
            .when(show_welcome, |column| {
                column.child(self.list_welcome(window, cx))
            })
            .when_some(separator_label, |column, label| {
                column.child(message_date_separator(label, cx))
            })
            .children(blocked_notice)
            .when(starts_blocked_run && is_expanded_run, |column| {
                column.child(div().h(px(message_layout(cx).group_gap)))
            })
            .children(row.map(|row| match highlight {
                Some(color) => div().bg(color).child(row).into_any_element(),
                None => row,
            }))
            .when(is_group_end, |column| {
                column.pb(px(message_layout(cx).group_gap))
            })
            .when(is_last, |column| {
                column.child(div().h(px(LIST_FOOTER_HEIGHT)))
            })
            .into_any_element();
        self.wrap_send_flight(flight_index, column)
    }

    fn blocked_notice_row(
        &self,
        index: usize,
        run: mutualzz_client::BlockedRun,
        cx: &App,
    ) -> AnyElement {
        let message_id = self.messages.messages()[index].id.clone();
        let pane = self.weak_self.clone();
        let notice = BlockedMessagesNotice::new(
            SharedString::from(format!("blocked-{message_id}")),
            move |_window, cx| {
                let _ = pane.update(cx, |pane, cx| pane.toggle_blocked(&message_id, cx));
            },
        )
        .count(run.count)
        .expanded(run.is_expanded);
        system_message_row(
            icon_slot(SYSTEM_ICON_SIZE, Icon::new(IconName::Prohibit)).into_any_element(),
            notice.into_any_element(),
            None,
            cx,
        )
    }

    pub(super) fn render_system_message(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let message = &self.messages.messages()[index];
        let text_colors = cx.theme().typography.colors;
        let info_color = cx.theme().colors.info;
        let is_ephemeral = message.is_ephemeral();
        let ephemeral_id = message.id.clone();
        let secondary_text = |text: String| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.secondary)
                .child(text)
        };
        let author_name = message
            .author
            .as_ref()
            .map(|author| author.display_name().to_owned())
            .unwrap_or_else(|| t("chat:unknown").to_owned());
        let (info, content): (AnyElement, AnyElement) = if is_automod_alert_message(message) {
            let message = message.clone();
            self.automod_alert_content(&message, window, cx)
        } else if is_automod_notice(message) {
            let notice_color = cx.theme().colors.danger;
            (
                icon_slot(
                    SYSTEM_ICON_SIZE,
                    Icon::new(IconName::ShieldWarning).weight(Weight::Fill),
                )
                .text_color(notice_color)
                .into_any_element(),
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(FontWeight::BOLD)
                            .text_color(text_colors.primary)
                            .child(t("chat:system.automod.blockedTitle")),
                    )
                    .children(
                        message
                            .content
                            .clone()
                            .filter(|content| !content.is_empty())
                            .map(secondary_text),
                    )
                    .child(
                        self.ephemeral_footer(ephemeral_id.clone(), cx)
                            .pt(theme_spacing(0.5)),
                    )
                    .into_any_element(),
            )
        } else if is_call_notice_message(message) {
            (
                icon_slot(
                    SYSTEM_ICON_SIZE,
                    Icon::new(IconName::PhoneSlash).weight(Weight::Fill),
                )
                .into_any_element(),
                secondary_text(message.content.clone().unwrap_or_default()).into_any_element(),
            )
        } else if is_member_join_message(message) {
            self.member_join_content(message, &author_name, window, cx)
        } else if message.message_type == MESSAGE_TYPE_CHANNEL_PINNED {
            (
                icon_slot(
                    SYSTEM_ICON_SIZE,
                    Icon::new(IconName::PushPin).weight(Weight::Fill),
                )
                .into_any_element(),
                secondary_text(t_args(
                    "chat:system.pinnedMessage",
                    &[("name", &author_name)],
                ))
                .into_any_element(),
            )
        } else {
            let content = message.content.clone().unwrap_or_default();
            let markdown = (!content.is_empty()).then(|| {
                let blocks = markdown_blocks_for(&mut self.markdown_cache, &message.id, &content);
                let roles = if markdown_has_mentions(&blocks, &MentionKind::Role) {
                    space_roles(&self.chat_view, &self.channel_id, cx)
                } else {
                    Vec::new()
                };
                let (users, member_names, member_cosmetics) = mention_users(
                    &blocks,
                    self.messages.messages(),
                    &self.client_state,
                    &self.channel_id,
                    cx,
                );
                markdown_renderer(
                    &blocks,
                    MarkdownContext {
                        block_effect: None,
                        block_fill: None,
                        on_open_profile: Some(crate::routes::authenticated::profile_popout_opener(
                            self.chat_view.clone(),
                        )),
                        key: &message.id,
                        rest: &self.rest,
                        users: &users,
                        member_names: Some(&member_names),
                        member_cosmetics: Some(&member_cosmetics),
                        roles: &roles,
                        text_color: text_colors.primary,
                        font_weight: None,
                        level: None,
                        emoji_only: is_emoji_only_message(&content),
                        font_scale: account_settings_store::messages(cx).chat_font_scale,
                        line_clamp: None,
                        line_height: None,
                    },
                    window,
                    cx,
                )
            });
            (
                avatar::user_avatar_with_cosmetics(
                    message.author.as_ref(),
                    &self.rest,
                    avatar::AVATAR_SIZE_LARGE,
                    false,
                    avatar::AvatarCosmetics {
                        member: self.author_cosmetics(message, cx).as_ref(),
                        member_avatar: self.author_member_avatar(message, cx).as_deref(),
                        ..avatar::AvatarCosmetics::default()
                    },
                    cx,
                )
                .into_any_element(),
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_color(text_colors.primary).child(author_name))
                    .children(markdown)
                    .when(is_ephemeral, |column| {
                        column.child(self.ephemeral_footer(ephemeral_id.clone(), cx))
                    })
                    .into_any_element(),
            )
        };
        let row = system_message_row(info, content, is_ephemeral.then_some(info_color), cx);
        let message = &self.messages.messages()[index];
        let is_own = self.current_user_id.is_some()
            && self.current_user_id.as_deref() == message.author_id.as_deref();
        let can_delete = !is_ephemeral
            && ((message.message_type == MESSAGE_TYPE_CHANNEL_PINNED && is_own)
                || self.channel_permissions(cx).is_some_and(|permissions| {
                    has_permission(permissions, PERMISSION_MANAGE_MESSAGES)
                }));
        if !can_delete {
            return row;
        }
        let message_id = message.id.clone();
        let pinned = message.pinned;
        div()
            .id(SharedString::from(format!("system-notice-{message_id}")))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |pane, event: &MouseDownEvent, window, cx| {
                    pane.show_message_context_menu(
                        MessageMenuTarget {
                            id: message_id.clone(),
                            content: String::new(),
                            is_own,
                            quick_reactions: Vec::new(),
                            can_delete: false,
                            can_pin: false,
                            pinned,
                            is_pinned_notice: true,
                            link: None,
                            thread_action: None,
                        },
                        event.position,
                        window,
                        cx,
                    );
                }),
            )
            .child(row)
            .into_any_element()
    }

    fn ephemeral_footer(&self, message_id: String, cx: &mut Context<Self>) -> gpui::Div {
        let text_colors = cx.theme().typography.colors;
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .child(icon_slot(EPHEMERAL_ICON_SIZE, Icon::new(IconName::Eye)))
            .child(
                div()
                    .typography(TypographyLevel::LabelXs)
                    .text_color(text_colors.secondary)
                    .child(t("chat:system.ephemeralOnlyYou")),
            )
            .child(
                div()
                    .id(SharedString::from(format!(
                        "dismiss-ephemeral-{message_id}"
                    )))
                    .cursor_pointer()
                    .text_color(text_colors.accent)
                    .hover(|link| link.underline())
                    .on_click(cx.listener(move |pane, _event, _window, cx| {
                        pane.dismiss_ephemeral(message_id.clone(), cx);
                    }))
                    .child(t("chat:system.dismissMessage")),
            )
    }

    fn automod_alert_content(
        &mut self,
        message: &Message,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        let Some(alert) = automod_alert_of(message).cloned() else {
            return (div().into_any_element(), div().into_any_element());
        };
        let (space_id, alert_channel_name, can_moderate) = {
            let state = self.client_state.read(cx);
            let space_id = state
                .channels
                .get(&self.channel_id)
                .and_then(|channel| channel.space_id.clone());
            let alert_channel_name = alert
                .channel_id
                .as_deref()
                .and_then(|channel_id| state.channels.get(channel_id))
                .and_then(|channel| channel.name.clone());
            let can_moderate = space_id.as_deref().is_some_and(|space_id| {
                has_permission(
                    state.own_space_permissions(space_id),
                    mutualzz_client::permissions::PERMISSION_MODERATE_MEMBERS,
                )
            });
            (space_id, alert_channel_name, can_moderate)
        };
        let title_look = ChannelNameInTextLook {
            level: Some(TypographyLevel::BodySm),
            text_color: text_colors.secondary,
            bold: false,
        };
        let title = if alert.source != "message" {
            let source = t(&format!("chat:system.automod.sources.{}", alert.source));
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.secondary)
                .child(t_args(
                    if alert.blocked {
                        "chat:system.automod.alertBlockedElsewhere"
                    } else {
                        "chat:system.automod.alertFlaggedElsewhere"
                    },
                    &[("source", &source)],
                ))
                .into_any_element()
        } else {
            let key = if alert.blocked {
                "chat:system.automod.alertBlocked"
            } else {
                "chat:system.automod.alertFlagged"
            };
            match alert_channel_name {
                Some(name) => channel_name_in_text(
                    &format!("automod-alert-title-{}", message.id),
                    |placeholder| t_args(key, &[("channel", &format!("#{placeholder}"))]),
                    &name,
                    title_look,
                    window,
                    cx,
                ),
                None => div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(text_colors.secondary)
                    .child(t_args(key, &[("channel", &t("chat:unknown"))]))
                    .into_any_element(),
            }
        };
        let author = message.author.clone();
        let author_name = message
            .member
            .as_ref()
            .and_then(|member| member.nickname.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                author
                    .as_ref()
                    .map(|author| author.display_name().to_owned())
            })
            .unwrap_or_else(|| t("chat:unknown"));
        let can_timeout = can_moderate
            && author
                .as_ref()
                .is_some_and(|author| self.current_user_id.as_deref() != Some(author.id.as_str()));
        let open_profile = author.clone().map(|user| {
            let opener =
                crate::routes::authenticated::profile_popout_opener(self.chat_view.clone());
            let popout_name = author_name.clone();
            Rc::new(
                move |anchor, placement, window: &mut Window, cx: &mut App| {
                    opener(
                        user.clone(),
                        Some(popout_name.clone()),
                        anchor,
                        placement,
                        window,
                        cx,
                    )
                },
            ) as crate::components::profile::trigger::OpenPopout
        });
        let author_row = author
            .as_ref()
            .zip(open_profile.clone())
            .map(|(user, open)| {
                let name_style = message
                    .member
                    .as_ref()
                    .and_then(|member| member.display_name_style.clone())
                    .or_else(|| {
                        self.client_state
                            .read(cx)
                            .known_member_name_style(space_id.as_deref()?, &user.id)
                            .cloned()
                    });
                let name_element = user_display_name(
                    UserDisplayNameProps {
                        id: SharedString::from(format!("automod-alert-name-{}", message.id)),
                        text: &author_name,
                        user_id: Some(user.id.as_str()),
                        style: name_style.as_ref(),
                        fallback_color: Some(text_colors.primary),
                    },
                    move || {
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(FontWeight::BOLD)
                            .text_color(text_colors.primary)
                    },
                    window,
                    cx,
                );
                crate::components::profile::trigger::profile_trigger(
                    SharedString::from(format!("automod-alert-author-{}", message.id)),
                    crate::components::profile::trigger::PopoverPlacement::Right,
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .cursor_pointer()
                        .child(crate::components::user::user_avatar::user_avatar(
                            Some(user),
                            &self.rest,
                            AUTOMOD_AVATAR_SIZE,
                            false,
                            cx,
                        ))
                        .child(name_element),
                    open,
                )
            });
        let content = message.content.clone().unwrap_or_default();
        let markdown =
            (!content.is_empty()).then(|| self.system_markdown(&message.id, &content, window, cx));
        let matched = alert.matched_keyword.clone().map(|keyword| {
            if alert.trigger_type == TRIGGER_SPAM && SPAM_CHECK_KEYS.contains(&keyword.as_str()) {
                t(&format!("space:automod.editor.spamCheck.{keyword}.title"))
            } else {
                keyword
            }
        });
        let timeout_key = alert.timeout_seconds.and_then(|seconds| {
            AUTOMOD_TIMEOUT_OPTIONS
                .iter()
                .find(|(_key, option_seconds)| *option_seconds == seconds)
                .map(|(key, _seconds)| *key)
        });
        let meta_text = |text: String| {
            div()
                .typography(TypographyLevel::LabelXs)
                .text_color(text_colors.secondary)
                .child(text)
        };
        let timeout_button = (can_timeout && space_id.is_some()).then(|| {
            let chat = self.chat_view.clone();
            let space_id = space_id.clone().unwrap_or_default();
            let user = author.clone();
            Button::new(
                SharedString::from(format!("automod-alert-timeout-{}", message.id)),
                t("chat:system.automod.timeOut"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Soft,
                    color: Color::Danger.into(),
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                let Some(user) = user.clone() else {
                    return;
                };
                let space_id = space_id.clone();
                let _ = chat.update(cx, |chat, cx| chat.open_member_timeout(space_id, user, cx));
            })
        });
        let profile_button = open_profile.map(|open| {
            crate::components::profile::trigger::profile_trigger(
                SharedString::from(format!("automod-alert-profile-{}", message.id)),
                crate::components::profile::trigger::PopoverPlacement::Right,
                Button::new(
                    SharedString::from(format!("automod-alert-profile-button-{}", message.id)),
                    t("chat:system.automod.viewProfile"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Soft,
                        color: Color::Neutral.into(),
                        ..ButtonProps::default()
                    },
                ),
                open,
            )
        });
        let card = paper(paper::default_props(), cx)
            .flex_col()
            .rounded(px(AUTOMOD_CARD_RADIUS))
            .p(theme_spacing(1.5))
            .mt(theme_spacing(0.75))
            .gap(theme_spacing(1.0))
            .max_w(px(AUTOMOD_CARD_MAX_WIDTH))
            .children(author_row)
            .children(markdown)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.5))
                    .child(meta_text(format!(
                        "{}: {}",
                        t("chat:system.automod.rule"),
                        alert.rule_name
                    )))
                    .children(matched.map(|matched| {
                        meta_text(format!("{}: {matched}", t("chat:system.automod.matched")))
                    }))
                    .children(timeout_key.map(|key| {
                        div()
                            .typography(TypographyLevel::LabelXs)
                            .text_color(colors.danger)
                            .child(t_args(
                                "chat:system.automod.timedOut",
                                &[(
                                    "duration",
                                    &t(&format!("space:moderation.timeoutDurations.{key}")),
                                )],
                            ))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.0))
                    .children(timeout_button)
                    .children(profile_button),
            );
        (
            icon_slot(
                SYSTEM_ICON_SIZE,
                Icon::new(IconName::ShieldWarning).weight(Weight::Fill),
            )
            .text_color(if alert.blocked {
                colors.danger
            } else {
                colors.warning
            })
            .into_any_element(),
            div()
                .flex()
                .flex_col()
                .child(title)
                .child(card)
                .into_any_element(),
        )
    }

    fn system_markdown(
        &mut self,
        message_id: &str,
        content: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let blocks = markdown_blocks_for(&mut self.markdown_cache, message_id, content);
        let roles = if markdown_has_mentions(&blocks, &MentionKind::Role) {
            space_roles(&self.chat_view, &self.channel_id, cx)
        } else {
            Vec::new()
        };
        let (users, member_names, member_cosmetics) = mention_users(
            &blocks,
            self.messages.messages(),
            &self.client_state,
            &self.channel_id,
            cx,
        );
        markdown_renderer(
            &blocks,
            MarkdownContext {
                block_effect: None,
                block_fill: None,
                on_open_profile: Some(crate::routes::authenticated::profile_popout_opener(
                    self.chat_view.clone(),
                )),
                key: message_id,
                rest: &self.rest,
                users: &users,
                member_names: Some(&member_names),
                member_cosmetics: Some(&member_cosmetics),
                roles: &roles,
                text_color: text_colors.primary,
                font_weight: None,
                level: None,
                emoji_only: is_emoji_only_message(content),
                font_scale: account_settings_store::messages(cx).chat_font_scale,
                line_clamp: None,
                line_height: None,
            },
            window,
            cx,
        )
    }

    fn member_join_content(
        &self,
        message: &Message,
        author_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let text_colors = cx.theme().typography.colors;
        let success = cx.theme().colors.success;
        let name = message
            .member
            .as_ref()
            .and_then(|member| member.nickname.clone())
            .filter(|nickname| !nickname.is_empty())
            .unwrap_or_else(|| author_name.to_owned());
        let line = t_args(
            &member_join_line_key(&message.id),
            &[("name", &MEMBER_JOIN_NAME_TOKEN)],
        );
        let (before_name, after_name) = line
            .split_once(MEMBER_JOIN_NAME_TOKEN)
            .map(|(before, after)| (before.to_owned(), after.to_owned()))
            .unwrap_or((line.clone(), String::new()));
        let (space_id, space_flags) = {
            let state = self.client_state.read(cx);
            let space_id = state
                .channels
                .get(&self.channel_id)
                .and_then(|channel| channel.space_id.clone());
            let space_flags = space_id.as_deref().and_then(|space_id| {
                state
                    .spaces
                    .iter()
                    .find(|space| space.id == space_id)
                    .and_then(|space| space.system_channel_flags)
            });
            (space_id, space_flags)
        };
        let name_style = message
            .member
            .as_ref()
            .and_then(|member| member.display_name_style.clone())
            .or_else(|| {
                let author_id = message.author_id.as_deref()?;
                self.client_state
                    .read(cx)
                    .known_member_name_style(space_id.as_deref()?, author_id)
                    .cloned()
            });
        let author = message.author.clone();
        let name_element = user_display_name(
            UserDisplayNameProps {
                id: SharedString::from(format!("member-join-name-{}", message.id)),
                text: &name,
                user_id: author.as_ref().map(|author| author.id.as_str()),
                style: name_style.as_ref(),
                fallback_color: Some(text_colors.primary),
            },
            move || {
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(text_colors.primary)
                    .cursor_pointer()
                    .hover(|name| name.underline())
            },
            window,
            cx,
        );
        let name_element = match author.clone() {
            Some(user) => {
                let opener =
                    crate::routes::authenticated::profile_popout_opener(self.chat_view.clone());
                let popout_name = name.clone();
                crate::components::profile::trigger::profile_trigger(
                    SharedString::from(format!("member-join-trigger-{}", message.id)),
                    crate::components::profile::trigger::PopoverPlacement::Right,
                    name_element,
                    Rc::new(move |anchor, placement, window, cx| {
                        opener(
                            user.clone(),
                            Some(popout_name.clone()),
                            anchor,
                            placement,
                            window,
                            cx,
                        )
                    }),
                )
            }
            None => name_element,
        };
        let is_sent = self.messages.queued_status(&message.id).is_none();
        let can_wave = is_sent
            && author
                .as_ref()
                .is_some_and(|author| self.current_user_id.as_deref() != Some(author.id.as_str()))
            && space_id.is_some()
            && !has_system_channel_flag(space_flags, SUPPRESS_JOIN_NOTIFICATION_REPLIES)
            && self.channel_allows(mutualzz_client::permissions::PERMISSION_VIEW_CHANNEL, cx)
            && self.channel_allows(mutualzz_client::permissions::PERMISSION_SEND_MESSAGES, cx);
        let wave_message_id = message.id.clone();
        let wave_button = can_wave.then(|| {
            div().flex().flex_row().pt(theme_spacing(0.75)).child(
                Button::new(
                    SharedString::from(format!("member-join-wave-{}", message.id)),
                    t_args("chat:system.memberJoin.wave", &[("name", &name)]),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Soft,
                        color: Color::Neutral.into(),
                        ..ButtonProps::default()
                    },
                )
                .start_element(
                    gpui::img(
                        crate::components::message::message_reaction_emoji::twemoji_url(WAVE_EMOJI),
                    )
                    .size(px(WAVE_EMOJI_SIZE)),
                )
                .on_click(cx.listener(move |pane, _event, window, cx| {
                    pane.send_wave(wave_message_id.clone(), window, cx);
                })),
            )
        });
        (
            icon_slot(
                SYSTEM_ICON_SIZE,
                Icon::new(IconName::ArrowRight).weight(Weight::Bold),
            )
            .text_color(success)
            .into_any_element(),
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_baseline()
                        .typography(TypographyLevel::BodySm)
                        .text_color(text_colors.secondary)
                        .when(!before_name.is_empty(), |line| line.child(before_name))
                        .child(name_element)
                        .when(!after_name.is_empty(), |line| line.child(after_name)),
                )
                .children(wave_button)
                .into_any_element(),
        )
    }
}

const MEMBER_JOIN_NAME_TOKEN: &str = "\u{2063}name\u{2063}";
const WAVE_EMOJI_SIZE: f32 = 20.0;
pub(super) const WAVE_EMOJI: &str = "👋";

fn system_message_row(
    info: AnyElement,
    content: AnyElement,
    highlight: Option<Hsla>,
    cx: &App,
) -> AnyElement {
    div()
        .py(px(message_layout(cx).padding_y))
        .mt(px(message_layout(cx).header_margin_top))
        .flex()
        .flex_row()
        .overflow_hidden()
        .when_some(highlight, |row, color| {
            row.border_l_2().border_color(color).bg(linear_gradient(
                MENTION_GRADIENT_ANGLE,
                linear_color_stop(with_alpha(color, MENTION_HIGHLIGHT_ALPHA), 0.0),
                linear_color_stop(transparent_black(), 1.0),
            ))
        })
        .child(
            div()
                .w(px(MESSAGE_INFO_WIDTH))
                .flex()
                .flex_none()
                .flex_row()
                .justify_center()
                .pt(px(MESSAGE_INFO_PADDING_TOP))
                .child(info),
        )
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .justify_center()
                .flex_1()
                .min_w_0()
                .pr(theme_spacing(MESSAGE_CONTENT_PADDING_RIGHT))
                .child(content),
        )
        .into_any_element()
}

pub(crate) fn toolbar_action(
    id: String,
    label: &str,
    icon: IconName,
    color: Option<ButtonColor>,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::AnyElement {
    let defaults = icon_button::default_props(cx);
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        TooltipProps {
            offset: px(TOOLBAR_TOOLTIP_OFFSET),
            ..crate::components::tooltip::props(label)
        },
    )
    .child(
        IconButton::new(
            SharedString::from(id),
            Icon::new(icon).weight(Weight::Fill),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                color: color.unwrap_or(defaults.color),
                ..defaults
            },
        )
        .on_click(on_click),
    )
    .into_any_element()
}

pub(crate) struct MessageLayout {
    pub(crate) compact: bool,
    pub(crate) padding_y: f32,
    pub(crate) header_margin_top: f32,
    pub(crate) group_gap: f32,
}

pub(crate) fn message_layout(cx: &App) -> MessageLayout {
    let compact = account_settings_store::messages(cx).is_compact();
    MessageLayout {
        compact,
        padding_y: if compact {
            COMPACT_PADDING_Y
        } else {
            DEFAULT_PADDING_Y
        },
        header_margin_top: if compact {
            COMPACT_HEADER_MARGIN_TOP
        } else {
            DEFAULT_HEADER_MARGIN_TOP
        },
        group_gap: match mutualzz_ui_core::UiDensityScale::current() {
            mutualzz_ui_core::UiDensityScale::Compact => COMPACT_DENSITY_GROUP_GAP,
            mutualzz_ui_core::UiDensityScale::Default => DEFAULT_DENSITY_GROUP_GAP,
            mutualzz_ui_core::UiDensityScale::Spacious => SPACIOUS_DENSITY_GROUP_GAP,
        },
    }
}

pub(super) fn set_hovered(slot: &mut Option<String>, message_id: &str, hovered: bool) {
    if hovered {
        *slot = Some(message_id.to_owned());
    } else if slot.as_deref() == Some(message_id) {
        *slot = None;
    }
}

pub(crate) fn chat_text_size(cx: &App) -> f32 {
    TypographyLevel::BodyMd.style().font_size * account_settings_store::messages(cx).chat_font_scale
}

pub(crate) fn compact_time(created_at: &str) -> String {
    local_timestamp(created_at)
        .map(|timestamp| mutualzz_client::date_format::format_date("h:mm A", &timestamp))
        .unwrap_or_default()
}

pub(crate) fn full_timestamp(created_at: &str) -> String {
    local_timestamp(created_at)
        .map(|timestamp| {
            mutualzz_client::date_format::format_date("dddd, MMMM D, YYYY h:mm A", &timestamp)
        })
        .unwrap_or_default()
}

pub(super) fn calendar_time(timestamp: DateTime<Local>, today: NaiveDate) -> String {
    let day_offset = (timestamp.date_naive() - today).num_days();
    mutualzz_i18n::calendar(
        day_offset,
        &mutualzz_client::date_format::calendar_time(&timestamp),
    )
}

pub(crate) fn header_time(created_at: &str) -> String {
    local_timestamp(created_at)
        .map(|timestamp| calendar_time(timestamp, Local::now().date_naive()))
        .unwrap_or_default()
}

pub(super) fn is_same_message_group(
    previous: &mutualzz_protocol::Message,
    current: &mutualzz_protocol::Message,
) -> bool {
    if previous.author_id != current.author_id
        || previous.message_type != MESSAGE_TYPE_DEFAULT
        || current.message_type != MESSAGE_TYPE_DEFAULT
    {
        return false;
    }
    let (Some(previous_time), Some(current_time)) = (
        local_timestamp(&previous.created_at),
        local_timestamp(&current.created_at),
    ) else {
        return false;
    };
    previous_time.date_naive() == current_time.date_naive()
        && (current_time - previous_time).num_seconds() <= GROUP_WINDOW_SECONDS
}

pub(super) type CachedMarkdown = (String, Rc<Vec<MarkdownBlock>>);

pub(super) fn markdown_blocks_for(
    cache: &mut HashMap<String, CachedMarkdown>,
    message_id: &str,
    content: &str,
) -> Rc<Vec<MarkdownBlock>> {
    markdown_blocks_for_role(cache, message_id, content, MarkdownRole::Chat)
}

pub(super) fn markdown_blocks_for_role(
    cache: &mut HashMap<String, CachedMarkdown>,
    message_id: &str,
    content: &str,
    role: MarkdownRole,
) -> Rc<Vec<MarkdownBlock>> {
    if let Some((cached_content, blocks)) = cache.get(message_id)
        && cached_content == content
    {
        return blocks.clone();
    }
    let blocks = Rc::new(parse_markdown_with_role(content, role));
    cache.insert(message_id.to_owned(), (content.to_owned(), blocks.clone()));
    blocks
}

pub(crate) fn markdown_has_mentions(blocks: &[MarkdownBlock], wanted: &MentionKind) -> bool {
    let mut found = false;
    MarkdownBlock::visit_inlines(blocks, &mut |inline| {
        found |= matches!(inline, MarkdownInline::Mention { kind, .. } if kind == wanted);
    });
    found
}

pub(super) fn space_roles(
    chat_view: &WeakEntity<crate::routes::authenticated::ChatView>,
    channel_id: &str,
    cx: &App,
) -> Vec<mutualzz_protocol::Role> {
    chat_view
        .upgrade()
        .map(|chat| chat.read(cx).channel_roles(channel_id, cx))
        .unwrap_or_default()
}

pub(super) fn mentioned_user_ids(blocks: &[MarkdownBlock]) -> Vec<String> {
    let mut ids = Vec::new();
    MarkdownBlock::visit_inlines(blocks, &mut |inline| {
        if let MarkdownInline::Mention {
            kind: MentionKind::User,
            id,
        } = inline
            && !ids.contains(id)
        {
            ids.push(id.clone());
        }
    });
    ids
}

pub(super) type MentionUsers = (
    HashMap<String, User>,
    HashMap<String, String>,
    HashMap<String, mutualzz_protocol::EquippedCosmetics>,
);

pub(crate) fn mention_users(
    blocks: &[MarkdownBlock],
    messages: &[Message],
    client_state: &Entity<mutualzz_client::ClientState>,
    channel_id: &str,
    cx: &mut App,
) -> MentionUsers {
    {
        let ids = mentioned_user_ids(blocks);
        let mut users = HashMap::new();
        let mut member_names = HashMap::new();
        let mut member_cosmetics = HashMap::new();
        if ids.is_empty() {
            return (users, member_names, member_cosmetics);
        }
        let state = client_state.read(cx);
        let space_id = state
            .channels
            .get(channel_id)
            .and_then(|channel| channel.space_id.clone());
        let recipients: Vec<User> = state
            .channels
            .get(channel_id)
            .and_then(|channel| channel.recipients.clone())
            .unwrap_or_default();
        let mut missing = Vec::new();
        for id in &ids {
            let window_member = space_id.as_ref().and_then(|space_id| {
                state
                    .member_list_windows
                    .get(space_id)
                    .into_iter()
                    .flat_map(|window| window.rows.iter().flatten())
                    .find_map(|row| match row {
                        mutualzz_client::MemberListRow::Member(member) if &member.user_id == id => {
                            Some(member.as_ref().clone())
                        }
                        _ => None,
                    })
            });
            let searched_member = space_id
                .as_ref()
                .and_then(|space_id| state.searched_member(space_id, id).cloned());
            let author_message = messages.iter().find(|message| {
                message
                    .author
                    .as_ref()
                    .is_some_and(|author| &author.id == id)
            });
            let user = state
                .users
                .get(id)
                .cloned()
                .or_else(|| state.current_user.clone().filter(|user| &user.id == id))
                .or_else(|| {
                    window_member
                        .as_ref()
                        .and_then(|member| member.user.clone())
                })
                .or_else(|| {
                    searched_member
                        .as_ref()
                        .and_then(|member| member.user.clone())
                })
                .or_else(|| author_message.and_then(|message| message.author.clone()))
                .or_else(|| recipients.iter().find(|user| &user.id == id).cloned());
            let nickname = window_member
                .as_ref()
                .and_then(|member| member.nickname.clone())
                .or_else(|| {
                    searched_member
                        .as_ref()
                        .and_then(|member| member.nickname.clone())
                })
                .or_else(|| {
                    author_message
                        .and_then(|message| message.member.as_ref())
                        .and_then(|member| member.nickname.clone())
                })
                .filter(|nickname| !nickname.is_empty());
            if let Some(nickname) = nickname {
                member_names.insert(id.clone(), nickname);
            }
            let cosmetics = space_id
                .as_deref()
                .and_then(|space_id| state.known_member_cosmetics(space_id, id).cloned())
                .or_else(|| {
                    author_message
                        .and_then(|message| message.member.as_ref())
                        .and_then(|member| member.equipped_cosmetics.clone())
                });
            if let Some(cosmetics) = cosmetics {
                member_cosmetics.insert(id.clone(), cosmetics);
            }
            let member_style = space_id
                .as_deref()
                .and_then(|space_id| state.known_member_name_style(space_id, id).cloned())
                .or_else(|| {
                    author_message
                        .and_then(|message| message.member.as_ref())
                        .and_then(|member| member.display_name_style.clone())
                });
            match user {
                Some(mut user) => {
                    if member_style.is_some() {
                        user.display_name_style = member_style;
                    }
                    users.insert(id.clone(), user);
                }
                None => missing.push(id.clone()),
            }
        }
        if let (Some(space_id), false) = (space_id, missing.is_empty()) {
            crate::stores::member_search::request_members(client_state, &space_id, missing, cx);
        }
        (users, member_names, member_cosmetics)
    }
}

const TIMEOUT_ICON_SIZE: f32 = 14.0;
const TIMEOUT_DATE_FORMAT: &str = "MMM D, YYYY h:mm A";
const EPHEMERAL_ICON_SIZE: f32 = 14.0;

const OP_BADGE_HEIGHT: f32 = 16.0;
const OP_BADGE_RADIUS: f32 = 4.0;
const OP_BADGE_FONT_SIZE: f32 = 10.4;
const OP_BADGE_LETTER_SPACING: f32 = 0.02;
const OP_BADGE_BACKGROUND_ALPHA: u8 = 18;

fn original_poster_badge(message_id: &str, cx: &App) -> AnyElement {
    let primary = cx.theme().colors.primary;
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("op-badge-tooltip-{message_id}")),
        crate::components::tooltip::props(t("chat:forum.originalPoster")),
    )
    .child(
        div()
            .id(SharedString::from(format!("op-badge-{message_id}")))
            .flex()
            .flex_none()
            .items_center()
            .h(px(OP_BADGE_HEIGHT))
            .px(theme_spacing(1.0))
            .rounded(px(OP_BADGE_RADIUS))
            .text_size(px(OP_BADGE_FONT_SIZE))
            .font_weight(gpui::FontWeight::BOLD)
            .letter_spacing(gpui::LetterSpacing::Em(OP_BADGE_LETTER_SPACING))
            .text_color(primary)
            .bg(mutualzz_ui_core::with_alpha(
                primary,
                OP_BADGE_BACKGROUND_ALPHA,
            ))
            .child(t("chat:forum.originalPosterShort")),
    )
    .into_any_element()
}

fn message_author_row(
    name: impl IntoElement,
    role_icon: Option<AnyElement>,
    op_badge: Option<AnyElement>,
    pronouns: Option<&str>,
    muted: gpui::Hsla,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.75))
        .min_w_0()
        .child(name)
        .children(role_icon)
        .children(op_badge)
        .when_some(pronouns, |row, pronouns| {
            row.child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child("·"),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(pronouns.to_owned()),
            )
        })
        .into_any_element()
}

fn is_system_author(author: &mutualzz_protocol::User) -> bool {
    author.id == mutualzz_protocol::SYSTEM_USER_ID
        || author.username.trim().eq_ignore_ascii_case("asmodeus")
}

pub(super) fn is_system_message(message: &Message) -> bool {
    message.message_type != MESSAGE_TYPE_DEFAULT && message.message_type != MESSAGE_TYPE_REPLY
}

pub(super) fn is_call_notice_message(message: &Message) -> bool {
    if message.message_type == MESSAGE_TYPE_CALL_MISSED
        || message.message_type == MESSAGE_TYPE_CALL_ENDED
    {
        return true;
    }
    let content = message
        .content
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if content.is_empty() || message.message_type != MESSAGE_TYPE_SYSTEM {
        return false;
    }
    [
        "call ended",
        "you missed a call",
        "missed a call",
        "missed call",
    ]
    .iter()
    .any(|prefix| {
        content.starts_with(prefix)
            && content[prefix.len()..]
                .chars()
                .next()
                .is_none_or(|next| !next.is_alphanumeric() && next != '_')
    })
}

const PENDING_MAX_WIDTH: f32 = 300.0;
const PENDING_IMAGE_MAX_HEIGHT: f32 = 200.0;
const PENDING_IMAGE_RADIUS: f32 = 6.0;
const PENDING_IMAGE_OPACITY: f32 = 0.5;
const PENDING_CARD_RADIUS: f32 = 8.0;
const PENDING_CARD_MIN_WIDTH: f32 = 180.0;
const PENDING_CARD_PADDING_X: f32 = 2.5;
const PENDING_CARD_PADDING_Y: f32 = 1.75;
const PENDING_ICON_BOX: f32 = 30.0;
const PENDING_ICON_RADIUS: f32 = 6.0;
const PENDING_ICON_SIZE: f32 = 15.0;
const PENDING_ICON_BACKGROUND_ALPHA: f32 = 34.0 / 255.0;
const PENDING_TRACK_ALPHA: f32 = 136.0 / 255.0;
const PENDING_BAR_HEIGHT: f32 = 3.0;
const PENDING_BAR_RADIUS: f32 = 2.0;
const PENDING_BAR_MARGIN_TOP: f32 = 1.5;

fn pending_progress_fill(progress: u8, primary: Hsla) -> gpui::Div {
    div()
        .h_full()
        .w(gpui::relative(f32::from(progress.min(100)) / 100.0))
        .bg(primary)
        .rounded(px(PENDING_BAR_RADIUS))
}

fn pending_attachments_element(
    attachments: &[mutualzz_client::PendingAttachment],
    progress: u8,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let surface = colors.surface.solid();
    let muted = theme.typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .pb(theme_spacing(0.25))
        .children(attachments.iter().map(|attachment| {
            let preview = attachment
                .preview_path
                .clone()
                .filter(|_| attachment.content_type.starts_with("image/"));
            match preview {
                Some(preview_path) => {
                    let (width, height) = crate::components::message::message_attachment::fit_within(
                        attachment.preview_size.map(|size| size.0),
                        attachment.preview_size.map(|size| size.1),
                        PENDING_MAX_WIDTH,
                        PENDING_IMAGE_MAX_HEIGHT,
                    );
                    paper(
                        PaperProps {
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .relative()
                    .w_full()
                    .max_w(px(PENDING_MAX_WIDTH))
                    .max_h(px(PENDING_IMAGE_MAX_HEIGHT))
                    .rounded(px(PENDING_IMAGE_RADIUS))
                    .overflow_hidden()
                    .child(
                        crate::utils::local_image::resource_img(preview_path).rounded(px(PENDING_IMAGE_RADIUS))
                            .w(px(width))
                            .h(px(height))
                            .object_fit(gpui::ObjectFit::Contain)
                            .opacity(PENDING_IMAGE_OPACITY),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(PENDING_BAR_HEIGHT))
                            .bg(Hsla {
                                a: PENDING_TRACK_ALPHA,
                                ..surface
                            })
                            .child(pending_progress_fill(progress, colors.primary)),
                    )
                    .into_any_element()
                }
                None => div()
                    .relative()
                    .w_full()
                    .min_w(px(PENDING_CARD_MIN_WIDTH))
                    .max_w(px(PENDING_MAX_WIDTH))
                    .rounded(px(PENDING_CARD_RADIUS))
                    .border_1()
                    .border_color(surface)
                    .px(theme_spacing(PENDING_CARD_PADDING_X))
                    .py(theme_spacing(PENDING_CARD_PADDING_Y))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(0.75))
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(PENDING_ICON_BOX))
                                    .rounded(px(PENDING_ICON_RADIUS))
                                    .bg(Hsla {
                                        a: PENDING_ICON_BACKGROUND_ALPHA,
                                        ..colors.info
                                    })
                                    .child(
                                        Icon::new(IconName::File)
                                            .weight(Weight::Fill)
                                            .size(px(PENDING_ICON_SIZE))
                                            .color(colors.info),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodySm)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(attachment.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(muted)
                                            .child(
                                                crate::components::message::message_attachment::format_bytes(
                                                    attachment.size,
                                                ),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .mt(theme_spacing(PENDING_BAR_MARGIN_TOP))
                            .h(px(PENDING_BAR_HEIGHT))
                            .rounded(px(PENDING_BAR_RADIUS))
                            .bg(surface)
                            .overflow_hidden()
                            .child(pending_progress_fill(progress, colors.primary)),
                    )
                    .into_any_element(),
            }
        }))
        .into_any_element()
}
