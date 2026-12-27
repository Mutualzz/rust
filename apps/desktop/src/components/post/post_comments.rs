use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::FocusOnMouseDown;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, EventEmitter, Focusable, FontWeight,
    KeyBinding, MouseButton, MouseDownEvent, ObjectFit, Point, ScrollHandle, SharedString,
    Subscription, Window, actions, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::emoticon_conversion;
use mutualzz_client::post_comments::{
    CommentSort, MAX_COMMENT_STICKERS, PostComment, REPLY_PREVIEW_COUNT, build_comment_threads,
};
use mutualzz_protocol::Expression;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, IconButton, IconButtonProps, InputState,
    InputStateEvent, PaperProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::context_menu::ContextMenu;
use crate::components::context_menu::comment_context_menu::{
    CommentMenuTarget, comment_context_menu,
};
use crate::components::context_menu::message_context_menu::message_menu_elevation;
use crate::components::expression::expression_picker_trigger::{
    ExpressionPickerTrigger, ExpressionPickerTriggerEvent,
};
use crate::components::icon_button;
use crate::components::markdown::hover_toolbar::HoverToolbar;
use crate::components::markdown::markdown_input::element::MarkdownInputElements;
use crate::components::message::message_embed::{EmbedProps, message_embed};
use crate::components::modals::delete_confirm::{DeleteRequest, confirm_delete};
use crate::components::paper::{self, paper};
use crate::components::post::post_card::{PostAction, is_gif_url, markdown_content};
use crate::components::post::post_embed_preview::{PostPreviewProps, post_embed_preview};
use crate::components::profile::editor::profile_editor_page::MessagesPatcher;
use crate::components::skeletons::post_skeleton::comment_list_skeleton;
use crate::components::tooltip;
use crate::components::user::user_avatar::user_avatar;
use crate::components::views::text_channel_view::message::{full_timestamp, header_time};
use crate::stores::{account_settings_store, post_store};

const COMPOSER_KEY_CONTEXT: &str = "PostCommentComposer";
const AVATAR_SIZE: f32 = 28.0;
const STICKER_SIZE: u32 = 64;
const ROW_RADIUS: f32 = 10.0;
const ACTIVE_OUTLINE_INSET: f32 = 4.0;
const ACTIVE_OUTLINE_ALPHA: f32 = 0x66 as f32 / 255.0;
const BODY_RADIUS: f32 = 8.0;
const BODY_BACKGROUND_ALPHA: f32 = 0x88 as f32 / 255.0;
const TOOLBAR_RADIUS: f32 = 8.0;
const TOOLBAR_ELEVATION: i8 = 2;
const TOOLBAR_ELEVATION_EMBOSSED: i8 = 4;
const EMPTY_ICON_SIZE: f32 = 28.0;
const COMPOSER_BORDER_ALPHA: f32 = 0x44 as f32 / 255.0;
const REPLY_BANNER_ALPHA: f32 = 0x14 as f32 / 255.0;
const REMOVE_STICKER_OFFSET: f32 = -4.0;
const INPUT_RADIUS: f32 = 8.0;
const INPUT_PADDING_EM: f32 = 0.25;

actions!(post_comments, [SubmitComment]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        "enter",
        SubmitComment,
        Some(COMPOSER_KEY_CONTEXT),
    )]);
}

pub enum PostCommentsEvent {
    Report(String),
}

pub struct PostComments {
    post_id: String,
    rest: RestClient,
    client_state: Entity<mutualzz_client::ClientState>,
    patch_messages: MessagesPatcher,
    open_post: PostAction,
    input: Entity<InputState>,
    hover_toolbar: Entity<HoverToolbar>,
    emoji_autocomplete: Entity<crate::components::emoji_autocomplete::EmojiAutocomplete>,
    context_menu: Entity<ContextMenu>,
    composer_snapshot: String,
    stickers: Vec<Expression>,
    replying_to: Option<PostComment>,
    sort: CommentSort,
    expanded: HashMap<String, bool>,
    revealed: HashSet<String>,
    pending: bool,
    scroll_handle: ScrollHandle,
    expression_trigger: Entity<ExpressionPickerTrigger>,
    _trigger_subscription: Subscription,
    _input_subscription: Subscription,
}

impl EventEmitter<PostCommentsEvent> for PostComments {}

impl PostComments {
    pub fn new(
        post_id: String,
        rest: RestClient,
        client_state: Entity<mutualzz_client::ClientState>,
        patch_messages: MessagesPatcher,
        open_post: PostAction,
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
                .with_placeholder(t("chat:feed.comments.placeholder"))
                .with_atoms(atoms)
                .with_multiline(1, None)
                .with_enter_submits(mutualzz_client::markdown::is_line_inside_code_block)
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
        let input_subscription = cx.subscribe_in(
            &input,
            window,
            |comments, input, event: &InputStateEvent, window, cx| match event {
                InputStateEvent::Edited => {
                    comments.convert_emoticons(input, window, cx);
                    cx.notify();
                }
            },
        );
        let expression_trigger = {
            let input = input.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                ExpressionPickerTrigger::new("comment-expressions", input, rest, client_state, cx)
            })
        };
        let trigger_subscription = cx.subscribe_in(
            &expression_trigger,
            window,
            |comments, _trigger, event: &ExpressionPickerTriggerEvent, window, cx| match event {
                ExpressionPickerTriggerEvent::Gif(url) => comments.insert_gif(url, window, cx),
                ExpressionPickerTriggerEvent::Sticker(sticker) => {
                    comments.select_sticker(sticker.clone(), cx)
                }
                ExpressionPickerTriggerEvent::ToggleFavoriteGif(entry) => {
                    let current = account_settings_store::messages(cx).favorite_gifs.clone();
                    let next = mutualzz_client::toggle_favorite_gif(&current, entry);
                    (comments.patch_messages)(
                        mutualzz_protocol::MessagePreferencesPatch {
                            favorite_gifs: Some(next),
                            ..mutualzz_protocol::MessagePreferencesPatch::default()
                        },
                        cx,
                    );
                }
            },
        );
        post_store::ensure_comments(&post_id, &rest, cx);
        window.focus(&input.focus_handle(cx), cx);
        Self {
            post_id,
            rest,
            client_state,
            patch_messages,
            open_post,
            input,
            hover_toolbar,
            emoji_autocomplete,
            context_menu: ContextMenu::entity(cx),
            composer_snapshot: String::new(),
            stickers: Vec::new(),
            replying_to: None,
            sort: CommentSort::Newest,
            expanded: HashMap::new(),
            revealed: HashSet::new(),
            pending: false,
            scroll_handle: ScrollHandle::new(),
            expression_trigger,
            _trigger_subscription: trigger_subscription,
            _input_subscription: input_subscription,
        }
    }

    pub fn post_id(&self) -> &str {
        &self.post_id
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

    fn account_id(&self, cx: &App) -> Option<String> {
        self.client_state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone())
    }

    fn comment(&self, comment_id: &str, cx: &App) -> Option<PostComment> {
        post_store::comments(&self.post_id, cx)
            .and_then(|comments| comments.list.get(comment_id))
            .cloned()
    }

    fn reply_placeholder(&self) -> String {
        match &self.replying_to {
            Some(comment) => t_args(
                "chat:feed.comments.replyPlaceholder",
                &[(
                    "name",
                    &(comment
                        .author
                        .as_ref()
                        .map(|author| author.display_name().to_owned())
                        .unwrap_or_else(|| t("chat:feed.comments.replyFallback"))),
                )],
            ),
            None => t("chat:feed.comments.placeholder").to_owned(),
        }
    }

    fn set_replying_to(&mut self, comment: Option<PostComment>, cx: &mut Context<Self>) {
        self.replying_to = comment;
        let placeholder = self.reply_placeholder();
        self.input.update(cx, |input, cx| {
            input.set_placeholder(Some(placeholder.into()), cx);
        });
        cx.notify();
    }

    pub fn reply(&mut self, comment_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(comment) = self.comment(comment_id, cx) else {
            return;
        };
        let mention = comment.replied_to_id.as_ref().map(|_replied_to_id| {
            let name = comment
                .author
                .as_ref()
                .map(|author| author.display_name().to_owned())
                .unwrap_or_else(|| "user".to_owned());
            format!("@{name} ")
        });
        self.set_replying_to(Some(comment), cx);
        self.input.update(cx, |input, cx| {
            input.clear(window, cx);
            if let Some(mention) = mention {
                input.insert_text(&mention, window, cx);
            }
        });
        window.focus(&self.input.focus_handle(cx), cx);
    }

    pub fn delete_comment(
        &mut self,
        comment_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let post_id = self.post_id.clone();
        let rest = self.rest.clone();
        let target_id = comment_id.to_owned();
        confirm_delete(
            DeleteRequest {
                modal_id: format!("delete-comment-{comment_id}"),
                title: t("chat:feed.actions.deleteComment").into(),
                description: t("chat:feed.deleteCommentConfirm").into(),
                on_confirm: Rc::new(move |_window, cx| {
                    post_store::delete_comment(&post_id, &target_id, &rest, cx)
                }),
            },
            window,
            cx,
        );
    }

    pub fn report(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        cx.emit(PostCommentsEvent::Report(comment_id.to_owned()));
    }

    fn copy_text(&self, comment_id: &str, cx: &mut Context<Self>) {
        let Some(comment) = self.comment(comment_id, cx) else {
            return;
        };
        let plain_text = comment.plain_text();
        if !plain_text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(plain_text.to_owned()));
        }
    }

    fn can_delete(&self, comment: &PostComment, cx: &App) -> bool {
        let account_id = self.account_id(cx);
        let post_author_id = post_store::post(&self.post_id, cx).map(|post| post.author_id);
        account_id.is_some()
            && (Some(&comment.author_id) == account_id.as_ref()
                || post_author_id.as_ref() == account_id.as_ref())
    }

    fn can_report(&self, comment: &PostComment, cx: &App) -> bool {
        self.account_id(cx).as_ref() != Some(&comment.author_id)
    }

    fn open_context_menu(
        &mut self,
        comment_id: &str,
        position: Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(comment) = self.comment(comment_id, cx) else {
            return;
        };
        let entries = comment_context_menu(
            CommentMenuTarget {
                comment_id: comment.id.clone(),
                plain_text: comment.plain_text().to_owned(),
                can_delete: self.can_delete(&comment, cx),
                can_report: self.can_report(&comment, cx),
            },
            cx.weak_entity(),
        );
        self.context_menu.update(cx, |menu, cx| {
            menu.show(position, message_menu_elevation(), entries, window, cx);
        });
    }

    fn can_submit(&self, cx: &App) -> bool {
        !self.input.read(cx).text().trim().is_empty() || !self.stickers.is_empty()
    }

    fn submit(&mut self, _: &SubmitComment, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_submit(cx) || self.pending {
            return;
        }
        let content = self.input.read(cx).text().trim().to_owned();
        let expression_ids: Vec<String> = self
            .stickers
            .iter()
            .map(|sticker| sticker.id.clone())
            .collect();
        let replied_to_id = self.replying_to.as_ref().map(|comment| comment.id.clone());
        self.pending = true;
        cx.notify();
        let task = post_store::add_comment(
            &self.post_id,
            content,
            expression_ids,
            replied_to_id,
            &self.rest,
            cx,
        );
        let window_handle = window.window_handle();
        cx.spawn(async move |comments, cx| {
            let created = task.await;
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = comments.update(cx, |comments, cx| {
                    comments.pending = false;
                    if created {
                        comments.stickers.clear();
                        comments.set_replying_to(None, cx);
                        comments
                            .input
                            .update(cx, |input, cx| input.clear(window, cx));
                        comments.scroll_handle.scroll_to_bottom();
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn select_sticker(&mut self, sticker: Expression, cx: &mut Context<Self>) {
        if self
            .stickers
            .iter()
            .any(|existing| existing.id == sticker.id)
            || self.stickers.len() >= MAX_COMMENT_STICKERS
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

    fn sort_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let sort_button = |id: &'static str,
                           label: &str,
                           icon: IconName,
                           sort: CommentSort,
                           comments: &Self,
                           cx: &mut Context<Self>| {
            Tooltip::new(id, tooltip::props(label)).child(
                IconButton::new(
                    SharedString::from(format!("{id}-button")),
                    Icon::new(icon),
                    IconButtonProps {
                        variant: if comments.sort == sort {
                            Variant::Soft
                        } else {
                            Variant::Plain
                        },
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(label.to_owned())
                .on_click(cx.listener(move |comments, _event, _window, cx| {
                    comments.sort = sort;
                    cx.notify();
                })),
            )
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(theme_spacing(0.5))
            .pb(theme_spacing(0.5))
            .child(sort_button(
                "comment-sort-newest",
                &t("chat:feed.comments.sortNewest"),
                IconName::SortDescending,
                CommentSort::Newest,
                self,
                cx,
            ))
            .child(sort_button(
                "comment-sort-oldest",
                &t("chat:feed.comments.sortOldest"),
                IconName::SortAscending,
                CommentSort::Oldest,
                self,
                cx,
            ))
            .into_any_element()
    }

    fn toolbar_button(
        &self,
        id: String,
        label: &str,
        icon: IconName,
        danger: bool,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut props = IconButtonProps {
            size: SizeValue::Size(Size::Sm),
            ..icon_button::default_props(cx)
        };
        if danger {
            props.color = ButtonColor::from(Color::Danger);
        }
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            tooltip::props(label),
        )
        .child(
            IconButton::new(SharedString::from(id), Icon::new(icon), props)
                .aria_label(label.to_owned())
                .on_click(
                    cx.listener(move |comments, _event, window, cx| on_click(comments, window, cx)),
                ),
        )
        .into_any_element()
    }

    fn comment_toolbar(
        &self,
        comment: &PostComment,
        group: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let comment_id = comment.id.clone();
        let has_text = !comment.plain_text().is_empty();
        let can_delete = self.can_delete(comment, cx);
        let can_report = self.can_report(comment, cx);
        let surface = cx.theme().colors.surface.solid();
        let reply_id = comment_id.clone();
        let copy_id = comment_id.clone();
        let delete_id = comment_id.clone();
        let report_id = comment_id.clone();
        let reply = self.toolbar_button(
            format!("comment-reply-{comment_id}"),
            &t("chat:feed.comments.reply"),
            IconName::ArrowBendUpLeft,
            false,
            move |comments, window, cx| comments.reply(&reply_id, window, cx),
            cx,
        );
        let copy = has_text.then(|| {
            self.toolbar_button(
                format!("comment-copy-{comment_id}"),
                &t("chat:actions.copyText"),
                IconName::Copy,
                false,
                move |comments, _window, cx| comments.copy_text(&copy_id, cx),
                cx,
            )
        });
        let delete = can_delete.then(|| {
            self.toolbar_button(
                format!("comment-delete-{comment_id}"),
                &t("chat:feed.actions.deleteComment"),
                IconName::Trash,
                true,
                move |comments, window, cx| comments.delete_comment(&delete_id, window, cx),
                cx,
            )
        });
        let report = can_report.then(|| {
            self.toolbar_button(
                format!("comment-report-{comment_id}"),
                &t("chat:feed.actions.reportComment"),
                IconName::Flag,
                true,
                move |comments, _window, cx| comments.report(&report_id, cx),
                cx,
            )
        });
        paper(
            PaperProps {
                elevation: paper::embossed(TOOLBAR_ELEVATION_EMBOSSED, TOOLBAR_ELEVATION),
                ..paper::default_props()
            },
            cx,
        )
        .flex_row()
        .flex_none()
        .items_center()
        .gap(theme_spacing(0.25))
        .p(theme_spacing(0.5))
        .rounded(px(TOOLBAR_RADIUS))
        .bg(surface)
        .id(SharedString::from(format!("comment-toolbar-{comment_id}")))
        .transition_properties(
            &[gpui::TransitionProperty::Opacity],
            std::time::Duration::from_millis(150),
            gpui::css_ease,
        )
        .opacity(0.0)
        .group_hover(group.clone(), |style| style.opacity(1.0))
        .child(reply)
        .children(copy)
        .children(delete)
        .children(report)
        .into_any_element()
    }

    fn comment_body(
        &self,
        comment: &PostComment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let preferences = account_settings_store::messages(cx).clone();
        let trimmed = comment.content.trim();
        let has_gif_embed = comment
            .embeds
            .iter()
            .any(|embed| embed.embed_type == "gifv");
        let is_only_gif_url =
            has_gif_embed && !trimmed.is_empty() && is_gif_url(trimmed) && !trimmed.contains(' ');
        let content = (!comment.content.is_empty() && !is_only_gif_url).then(|| {
            markdown_content(
                &format!("post-comment-{}", comment.id),
                &comment.content,
                &self.rest,
                Some(TypographyLevel::BodySm),
                window,
                cx,
            )
        });
        let stickers: Vec<AnyElement> = comment
            .stickers()
            .map(|sticker| {
                img(self.rest.sticker_url(sticker, STICKER_SIZE))
                    .size(px(STICKER_SIZE as f32))
                    .object_fit(ObjectFit::Contain)
                    .into_any_element()
            })
            .collect();
        let favorite_patch = self.patch_messages.clone();
        let on_toggle_favorite: crate::components::message::message_embed::FavoriteToggle =
            Rc::new(move |entry, _window, cx| {
                let current = account_settings_store::messages(cx).favorite_gifs.clone();
                let next = mutualzz_client::toggle_favorite_gif(&current, &entry);
                favorite_patch(
                    mutualzz_protocol::MessagePreferencesPatch {
                        favorite_gifs: Some(next),
                        ..mutualzz_protocol::MessagePreferencesPatch::default()
                    },
                    cx,
                );
            });
        let embeds: Vec<AnyElement> = comment
            .embeds
            .iter()
            .enumerate()
            .filter_map(|(index, embed)| {
                let key = format!("post-comment-embed-{}-{index}", comment.id);
                if let (true, Some(post)) = (embed.embed_type == "post", embed.post.as_ref()) {
                    let post_id = post.id.clone();
                    let open_post = self.open_post.clone();
                    return Some(post_embed_preview(
                        post,
                        PostPreviewProps {
                            key,
                            rest: &self.rest,
                            on_open: Rc::new(move |window, cx| {
                                open_post(post_id.clone(), window, cx)
                            }),
                            compact: true,
                        },
                        window,
                        cx,
                    ));
                }
                let reveal_key = key.clone();
                let reveal_comments = cx.weak_entity();
                message_embed(
                    embed,
                    EmbedProps {
                        revealed: preferences.reveal_all_spoilers || self.revealed.contains(&key),
                        key,
                        on_reveal: Rc::new(move |_window, cx| {
                            let reveal_key = reveal_key.clone();
                            let _ = reveal_comments.update(cx, |comments, cx| {
                                comments.revealed.insert(reveal_key);
                                cx.notify();
                            });
                        }),
                        autoplay: preferences.gif_autoplay,
                        favorite_gifs: &preferences.favorite_gifs,
                        on_toggle_favorite: on_toggle_favorite.clone(),
                        compact: true,
                        nsfw_blur: false,
                    },
                    window,
                    cx,
                )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .min_w_0()
            .max_w_full()
            .overflow_hidden()
            .children(content)
            .when(!stickers.is_empty(), |body| {
                body.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(theme_spacing(1.0))
                        .max_w_full()
                        .children(stickers),
                )
            })
            .when(!embeds.is_empty(), |body| {
                body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.0))
                        .min_w_0()
                        .max_w_full()
                        .children(embeds),
                )
            })
            .into_any_element()
    }

    fn comment_row(
        &self,
        comment: &PostComment,
        is_reply: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let is_active = !is_reply
            && self
                .replying_to
                .as_ref()
                .is_some_and(|replying_to| replying_to.id == comment.id);
        let is_gif_primary = comment.is_gif_primary();
        let group = SharedString::from(format!("comment-row-{}", comment.id));
        let author_name = comment
            .author
            .as_ref()
            .map(|author| author.display_name().to_owned())
            .unwrap_or_else(|| t("chat:unknownUser").to_owned());
        let avatar = user_avatar(comment.author.as_ref(), &self.rest, AVATAR_SIZE, false, cx);
        let toolbar = self.comment_toolbar(comment, &group, cx);
        let body = self.comment_body(comment, window, cx);
        let menu_id = comment.id.clone();
        let reply_id = comment.id.clone();
        let mut primary = theme.colors.primary;
        primary.a *= ACTIVE_OUTLINE_ALPHA;
        let mut body_background = theme.colors.background.solid();
        body_background.a *= BODY_BACKGROUND_ALPHA;
        div()
            .id(SharedString::from(format!("comment-{}", comment.id)))
            .group(group)
            .relative()
            .flex()
            .flex_row()
            .gap(theme_spacing(2.0))
            .w_full()
            .py(theme_spacing(0.5))
            .rounded(px(ROW_RADIUS))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |comments, event: &MouseDownEvent, window, cx| {
                    comments.open_context_menu(&menu_id, event.position, window, cx);
                }),
            )
            .when(is_active, |row| {
                row.child(
                    div()
                        .absolute()
                        .top(px(-ACTIVE_OUTLINE_INSET))
                        .left(px(-ACTIVE_OUTLINE_INSET))
                        .right(px(-ACTIVE_OUTLINE_INSET))
                        .bottom(px(-ACTIVE_OUTLINE_INSET))
                        .border_2()
                        .border_color(primary)
                        .rounded(px(ROW_RADIUS + ACTIVE_OUTLINE_INSET)),
                )
            })
            .child(avatar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.25))
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(theme_spacing(1.0))
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_baseline()
                                    .gap(theme_spacing(1.0))
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodySm)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .child(author_name),
                                    )
                                    .child(
                                        Tooltip::new(
                                            SharedString::from(format!(
                                                "comment-time-{}",
                                                comment.id
                                            )),
                                            tooltip::props(full_timestamp(&comment.created_at)),
                                        )
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_color(theme.typography.colors.secondary)
                                                .child(header_time(&comment.created_at)),
                                        ),
                                    ),
                            )
                            .child(toolbar),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(1.0))
                            .when(!is_gif_primary, |body| body.p(theme_spacing(1.5)))
                            .rounded(px(BODY_RADIUS))
                            .min_w_0()
                            .max_w_full()
                            .when(!is_reply && !is_gif_primary, |body| {
                                body.bg(body_background)
                            })
                            .child(body),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "comment-reply-link-{}",
                                comment.id
                            )))
                            .typography(TypographyLevel::BodyXs)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.typography.colors.secondary)
                            .cursor_pointer()
                            .hover(|link| link.underline())
                            .on_click(cx.listener(move |comments, _event, window, cx| {
                                comments.reply(&reply_id, window, cx);
                            }))
                            .child(t("chat:feed.comments.reply")),
                    ),
            )
            .into_any_element()
    }

    fn reply_thread(
        &mut self,
        parent_id: &str,
        replies: &[PostComment],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if replies.is_empty() {
            return None;
        }
        let expanded = *self
            .expanded
            .entry(parent_id.to_owned())
            .or_insert(replies.len() <= REPLY_PREVIEW_COUNT);
        let hidden_count = replies.len().saturating_sub(REPLY_PREVIEW_COUNT);
        let visible = if expanded {
            replies
        } else {
            &replies[..REPLY_PREVIEW_COUNT.min(replies.len())]
        };
        let rows: Vec<AnyElement> = visible
            .iter()
            .map(|reply| self.comment_row(reply, true, window, cx))
            .collect();
        let secondary = cx.theme().typography.colors.secondary;
        let muted = cx.theme().typography.colors.muted;
        let toggle = |id: String, label: String, next: bool, cx: &mut Context<Self>| {
            let parent = parent_id.to_owned();
            div()
                .id(SharedString::from(id))
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(secondary)
                .cursor_pointer()
                .hover(|link| link.underline())
                .on_click(cx.listener(move |comments, _event, _window, cx| {
                    comments.expanded.insert(parent.clone(), next);
                    cx.notify();
                }))
                .child(label)
        };
        let view_more = (!expanded && hidden_count > 0).then(|| {
            toggle(
                format!("comment-view-replies-{parent_id}"),
                t_count("chat:feed.comments.viewReplies", hidden_count as i64, &[]),
                true,
                cx,
            )
        });
        let hide = (expanded && replies.len() > REPLY_PREVIEW_COUNT).then(|| {
            toggle(
                format!("comment-hide-replies-{parent_id}"),
                t("chat:feed.comments.hideReplies").to_owned(),
                false,
                cx,
            )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.75))
                .pl(theme_spacing(4.5))
                .pt(theme_spacing(0.5))
                .min_w_0()
                .max_w_full()
                .border_l_2()
                .border_color(muted)
                .overflow_hidden()
                .children(rows)
                .children(view_more)
                .children(hide)
                .into_any_element(),
        )
    }

    fn comment_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (comments, is_loading, loading_more, has_more) =
            match post_store::comments(&self.post_id, cx) {
                Some(state) => (
                    state.list.all().to_vec(),
                    state.loading,
                    state.loading_more,
                    state.has_more,
                ),
                None => (Vec::new(), true, false, false),
            };
        let mut elements = Vec::new();
        if !is_loading && comments.len() > 1 {
            elements.push(self.sort_header(cx));
        }
        if is_loading {
            elements.push(comment_list_skeleton(
                mutualzz_i18n::t("chat:feed.comments.loading"),
                3,
            ));
        }
        if !is_loading && comments.is_empty() {
            let theme = cx.theme().clone();
            elements.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .items_center()
                    .justify_center()
                    .py(theme_spacing(4.0))
                    .text_center()
                    .child(
                        Icon::new(IconName::ChatCircle)
                            .size(px(EMPTY_ICON_SIZE))
                            .text_color(theme.typography.colors.muted),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(theme.typography.colors.secondary)
                            .child(t("chat:feed.empty.comments")),
                    )
                    .into_any_element(),
            );
        }
        let threads: Vec<(PostComment, Vec<PostComment>)> =
            build_comment_threads(&comments, self.sort)
                .into_iter()
                .map(|thread| {
                    (
                        thread.comment.clone(),
                        thread.replies.into_iter().cloned().collect(),
                    )
                })
                .collect();
        for (comment, replies) in threads {
            let row = self.comment_row(&comment, false, window, cx);
            let thread = self.reply_thread(&comment.id, &replies, window, cx);
            elements.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.75))
                    .child(row)
                    .children(thread)
                    .into_any_element(),
            );
        }
        if has_more {
            elements.push(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        Button::new(
                            "comments-load-more",
                            if loading_more {
                                t("chat:feed.comments.loadingMore")
                            } else {
                                t("chat:feed.comments.loadMore")
                            },
                            ButtonProps {
                                variant: Variant::Plain,
                                size: SizeValue::Size(Size::Sm),
                                loading: loading_more,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(
                            |comments, _event, _window, cx| {
                                post_store::load_more_comments(
                                    &comments.post_id,
                                    &comments.rest,
                                    cx,
                                );
                            },
                        )),
                    )
                    .into_any_element(),
            );
        }
        elements
    }

    fn composer(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let mut border = theme.typography.colors.muted;
        border.a *= COMPOSER_BORDER_ALPHA;
        let mut banner_background = theme.colors.primary;
        banner_background.a *= REPLY_BANNER_ALPHA;
        let banner = self.replying_to.as_ref().map(|comment| {
            let name = comment
                .author
                .as_ref()
                .map(|author| author.display_name().to_owned())
                .unwrap_or_else(|| t("chat:unknown").to_owned());
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(1.0))
                .px(theme_spacing(1.25))
                .py(theme_spacing(0.75))
                .rounded(px(BODY_RADIUS))
                .bg(banner_background)
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(theme.typography.colors.secondary)
                        .child(t_args("chat:reply.banner", &[("name", &name)])),
                )
                .child(
                    IconButton::new(
                        "comment-clear-reply",
                        Icon::new(IconName::X),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(cx.listener(|comments, _event, _window, cx| {
                        comments.set_replying_to(None, cx);
                    })),
                )
        });
        let stickers: Vec<AnyElement> = self
            .stickers
            .iter()
            .map(|sticker| {
                let sticker_id = sticker.id.clone();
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
                            .child(
                                Tooltip::new(
                                    SharedString::from(format!(
                                        "comment-remove-sticker-tooltip-{}",
                                        sticker.id
                                    )),
                                    tooltip::props(t("chat:composer.removeSticker")),
                                )
                                .child(
                                    IconButton::new(
                                        SharedString::from(format!(
                                            "comment-remove-sticker-{}",
                                            sticker.id
                                        )),
                                        Icon::new(IconName::X),
                                        IconButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .on_click(cx.listener(
                                        move |comments, _event, _window, cx| {
                                            comments
                                                .stickers
                                                .retain(|sticker| sticker.id != sticker_id);
                                            cx.notify();
                                        },
                                    )),
                                ),
                            ),
                    )
                    .into_any_element()
            })
            .collect();
        let can_submit = self.can_submit(cx);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let send = Tooltip::new(
            "comment-send-tooltip",
            tooltip::props(t("chat:feed.comments.sendReply")),
        )
        .child(
            IconButton::new(
                "comment-send",
                Icon::new(IconName::ChatCircle).weight(Weight::Fill),
                IconButtonProps {
                    disabled: !can_submit || self.pending,
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("chat:feed.comments.sendReply"))
            .on_click(cx.listener(|comments, _event, window, cx| {
                comments.submit(&SubmitComment, window, cx);
            })),
        );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(theme_spacing(1.5))
            .pt(theme_spacing(2.5))
            .min_w_0()
            .max_w_full()
            .border_t_1()
            .border_color(border)
            .children(banner)
            .when(!stickers.is_empty(), |composer| {
                composer.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(theme_spacing(1.0))
                        .max_w_full()
                        .children(stickers),
                )
            })
            .child(
                div()
                    .key_context(COMPOSER_KEY_CONTEXT)
                    .on_action(cx.listener(Self::submit))
                    .relative()
                    .flex()
                    .flex_row()
                    .items_center()
                    .border_1()
                    .border_color(theme.colors.neutral)
                    .rounded(px(INPUT_RADIUS))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .p(font_size * INPUT_PADDING_EM)
                            .focus_on_mouse_down(self.input.read(cx).focus_handle(cx))
                            .child(self.input.clone()),
                    )
                    .child(self.expression_trigger.clone())
                    .child(send),
            )
            .into_any_element()
    }
}

impl Render for PostComments {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.comment_list(window, cx);
        let composer = self.composer(window, cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .id(SharedString::from(format!(
                        "post-comments-{}",
                        self.post_id
                    )))
                    .track_scroll(&self.scroll_handle)
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.5))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pr(theme_spacing(0.5))
                    .pb(theme_spacing(0.5))
                    .children(list),
            )
            .child(composer)
            .child(self.context_menu.clone())
            .child(self.hover_toolbar.clone())
            .child(self.emoji_autocomplete.clone())
    }
}
