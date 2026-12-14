use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, Focusable, FontWeight, ScrollHandle, SharedString, Task,
    Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::forums::{
    forum_post_preview, forum_preview_blocks, oldest_archived_at, visible_forum_posts,
};
use mutualzz_client::markdown::{MarkdownRole, MentionKind};
use mutualzz_client::permissions::PERMISSION_SEND_MESSAGES;
use mutualzz_i18n::t;
use mutualzz_protocol::{ForumLayout, ForumSortOrder, ReactionEmoji};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, CircularProgress, CircularProgressProps, Input, InputProps,
    InputState, PaperProps, Popover, PopoverAlign, PopoverPlacement, PopoverProps, Radio,
    RadioProps, StyledTypography, radio_group,
};
use mutualzz_ui_core::{
    Color, ColorValue, ShapeValue, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    WallpaperSurfaceRole, theme_spacing,
};

use super::MessagePane;
use super::message::{markdown_blocks_for_role, markdown_has_mentions, mention_users, space_roles};
use crate::components::forum::forum_post_card::{ForumPostCardProps, forum_post_card};
use crate::components::forum::forum_tags::{TagPillOptions, forum_tag_pill};
use crate::components::markdown::markdown_renderer::{
    MarkdownContext, MarkdownLook, markdown_renderer,
};
use crate::components::paper::{self, paper};
use crate::stores::forum_queries;

const GALLERY_CARD_MIN_WIDTH: f32 = 240.0;
const ARCHIVED_LOAD_MARGIN: f32 = 400.0;
const SEARCH_MIN_HEIGHT: f32 = 52.0;
const SEARCH_FONT_SIZE: f32 = 16.8;
const SEARCH_ICON_SIZE: f32 = 22.0;
const SORT_MENU_MIN_WIDTH: f32 = 220.0;
const SORT_MENU_PADDING: f32 = 12.0;
const SORT_MENU_ELEVATION: i8 = 2;
const SORT_MENU_ELEVATION_EMBOSSED: i8 = 5;
const GUIDELINES_RADIUS: f32 = 12.0;
const PILL_RADIUS: f32 = 999.0;

pub(super) struct ForumFile {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub spoiler: bool,
}

pub(super) struct ForumComposerState {
    pub title_input: Entity<InputState>,
    pub tag_ids: Vec<String>,
    pub files: Vec<ForumFile>,
    pub pending: bool,
}

pub(super) struct ForumViewState {
    pub search_input: Entity<InputState>,
    pub selected_tag_ids: Vec<String>,
    pub sort_order: Option<ForumSortOrder>,
    pub layout: Option<ForumLayout>,
    pub archived_has_more: bool,
    pub archived_cursor: Option<String>,
    pub loading_archived: bool,
    pub sort_menu_open: bool,
    pub composer: Option<ForumComposerState>,
    pub scroll_handle: ScrollHandle,
    pub emoji_trigger: crate::components::trigger_bounds::TriggerBounds,
    pub gallery_width: Rc<std::cell::Cell<f32>>,
    pub archived_task: Task<()>,
}

impl ForumViewState {
    pub fn new(placeholder: SharedString, cx: &mut App) -> Self {
        Self {
            search_input: cx.new(|cx| InputState::new(cx).with_placeholder(placeholder)),
            selected_tag_ids: Vec::new(),
            sort_order: None,
            layout: None,
            archived_has_more: true,
            archived_cursor: None,
            loading_archived: false,
            sort_menu_open: false,
            composer: None,
            scroll_handle: ScrollHandle::new(),
            emoji_trigger: crate::components::trigger_bounds::trigger_bounds(),
            gallery_width: Rc::new(std::cell::Cell::new(0.0)),
            archived_task: Task::ready(()),
        }
    }
}

struct PostCardData {
    id: String,
    focus: crate::components::thread::KeyboardFocus,
    preview: Option<AnyElement>,
}

impl MessagePane {
    pub(super) fn is_forum(&self) -> bool {
        self.forum.is_some()
    }

    pub(super) fn can_post_in_forum(&self, cx: &App) -> bool {
        self.client_state
            .read(cx)
            .has_channel_permission(&self.channel_id, PERMISSION_SEND_MESSAGES)
    }

    fn forum_effective_sort(&self, cx: &App) -> ForumSortOrder {
        self.forum
            .as_ref()
            .and_then(|forum| forum.sort_order)
            .or_else(|| {
                forum_queries::forum(&self.channel_id, cx).map(|forum| forum.default_sort_order)
            })
            .unwrap_or_default()
    }

    fn forum_effective_layout(&self, cx: &App) -> ForumLayout {
        self.forum
            .as_ref()
            .and_then(|forum| forum.layout)
            .or_else(|| {
                forum_queries::forum(&self.channel_id, cx).map(|forum| forum.default_layout)
            })
            .unwrap_or_default()
    }

    pub(super) fn open_forum_composer(
        &mut self,
        initial_title: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_post_in_forum(cx) {
            return;
        }
        let Some(forum) = self.forum.as_mut() else {
            return;
        };
        let has_title = initial_title.is_some();
        let muted = cx.theme().typography.colors.muted;
        let title_input = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(t("chat:forum.postTitle"))
                .with_placeholder_color(muted)
                .with_max_length(mutualzz_client::forums::FORUM_POST_TITLE_MAX_LENGTH)
        });
        if let Some(title) = initial_title {
            title_input.update(cx, |input, cx| input.set_content(title, window, cx));
        }
        forum.composer = Some(ForumComposerState {
            title_input: title_input.clone(),
            tag_ids: Vec::new(),
            files: Vec::new(),
            pending: false,
        });
        forum
            .search_input
            .update(cx, |input, cx| input.set_content("", window, cx));
        if has_title {
            window.focus(&self.composer_input.focus_handle(cx), cx);
        } else {
            window.focus(&title_input.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn close_forum_composer(&mut self, cx: &mut Context<Self>) {
        let Some(forum) = self.forum.as_mut() else {
            return;
        };
        forum.composer = None;
        self.composer_input
            .update(cx, |input, cx| input.clear_content(cx));
        cx.notify();
    }

    pub(super) fn add_forum_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(composer) = self
            .forum
            .as_mut()
            .and_then(|forum| forum.composer.as_mut())
        else {
            return;
        };
        for path in paths {
            if composer.files.len() >= mutualzz_client::forums::FORUM_POST_MAX_ATTACHMENTS {
                break;
            }
            let Ok(metadata) = std::fs::metadata(&path) else {
                continue;
            };
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_owned();
            composer.files.push(ForumFile {
                path,
                name,
                size: metadata.len(),
                spoiler: false,
            });
        }
        cx.notify();
    }

    fn toggle_forum_tag_filter(&mut self, tag_id: &str, cx: &mut Context<Self>) {
        let Some(forum) = self.forum.as_mut() else {
            return;
        };
        forum.selected_tag_ids =
            mutualzz_client::forums::toggle_tag(&forum.selected_tag_ids, tag_id);
        forum.archived_cursor = None;
        forum.archived_has_more = true;
        forum.loading_archived = false;
        forum.archived_task = Task::ready(());
        cx.notify();
    }

    fn load_archived_forum_posts(&mut self, cx: &mut Context<Self>) {
        let Some(forum) = self.forum.as_mut() else {
            return;
        };
        if forum.loading_archived || !forum.archived_has_more {
            return;
        }
        forum.loading_archived = true;
        let selected_tag_ids = forum.selected_tag_ids.clone();
        let before = forum.archived_cursor.clone();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.threads(&channel_id, true, before.as_deref(), &selected_tag_ids)
                .await
        });
        let task = cx.spawn(async move |pane, cx| {
            let result = request.await;
            let _ = pane.update(cx, |pane, cx| {
                let page = match result {
                    Ok(response) => {
                        let cursor = oldest_archived_at(&response.threads);
                        let has_more = forum_queries::store_thread_list(response, cx).has_more;
                        Some((cursor, has_more))
                    }
                    Err(error) => {
                        crate::components::toast::show_error(
                            forum_error_message(&error, "chat:forum.loadFailed"),
                            cx,
                        );
                        None
                    }
                };
                if let Some(forum) = pane.forum.as_mut() {
                    forum.loading_archived = false;
                    if let Some((cursor, has_more)) = page {
                        forum.archived_has_more = has_more && cursor.is_some();
                        if cursor.is_some() {
                            forum.archived_cursor = cursor;
                        }
                    }
                }
                cx.notify();
            });
        });
        if let Some(forum) = self.forum.as_mut() {
            forum.archived_task = task;
        }
    }

    fn toggle_forum_reaction(
        &mut self,
        post_id: String,
        emoji: ReactionEmoji,
        cx: &mut Context<Self>,
    ) {
        let added = self.client_state.update(cx, |state, cx| {
            let added = state.toggle_forum_first_message_reaction(&post_id, &emoji);
            cx.notify();
            added
        });
        let Some(added) = added else {
            return;
        };
        let rest = self.rest.clone();
        let request_post_id = post_id.clone();
        let request_emoji = emoji.clone();
        let request = Tokio::spawn_result(cx, async move {
            if added {
                rest.add_reaction(&request_post_id, &request_post_id, &request_emoji)
                    .await
            } else {
                rest.remove_reaction(&request_post_id, &request_post_id, &request_emoji)
                    .await
            }
        });
        cx.spawn(async move |pane, cx| {
            if request.await.is_err() {
                let _ = pane.update(cx, |pane, cx| {
                    pane.client_state.update(cx, |state, cx| {
                        state.toggle_forum_first_message_reaction(&post_id, &emoji);
                        cx.notify();
                    });
                });
            }
        })
        .detach();
    }

    fn forum_markdown(
        &mut self,
        key: &str,
        source: &str,
        look: MarkdownLook,
        line_clamp: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let blocks = markdown_blocks_for_role(&mut self.markdown_cache, key, source, look.role);
        self.render_forum_blocks(key, &blocks, look, line_clamp, window, cx)
    }

    fn render_forum_blocks(
        &mut self,
        key: &str,
        blocks: &[mutualzz_client::markdown::MarkdownBlock],
        look: MarkdownLook,
        line_clamp: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let roles = if markdown_has_mentions(blocks, &MentionKind::Role) {
            space_roles(&self.chat_view, &self.channel_id, cx)
        } else {
            Vec::new()
        };
        let (users, member_names, member_cosmetics) =
            mention_users(blocks, &[], &self.client_state, &self.channel_id, cx);
        markdown_renderer(
            blocks,
            MarkdownContext {
                key,
                rest: &self.rest,
                users: &users,
                member_names: Some(&member_names),
                member_cosmetics: Some(&member_cosmetics),
                roles: &roles,
                text_color: look.text_color,
                font_weight: None,
                level: look.level,
                emoji_only: false,
                font_scale: 1.0,
                on_open_profile: Some(crate::routes::authenticated::profile_popout_opener(
                    self.chat_view.clone(),
                )),
                block_effect: None,
                block_fill: None,
                line_clamp,
                line_height: None,
            },
            window,
            cx,
        )
    }

    fn post_card_data(
        &mut self,
        post_id: &str,
        line_clamp: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PostCardData {
        let focus = crate::components::thread::keyboard_focus(
            &format!("forum-post-card-{post_id}"),
            window,
            cx,
        );
        let show_role_colors =
            crate::stores::account_settings_store::messages(cx).show_role_colors_in_messages;
        let (has_message, content, author_name, member, accent_color) = {
            let state = self.client_state.read(cx);
            let space_id = state
                .channels
                .get(post_id)
                .and_then(|post| post.space_id.clone());
            match state.forum_first_message(post_id) {
                Some(message) => {
                    let author_id = message.author.as_ref().map(|author| author.id.clone());
                    let name = space_id
                        .as_deref()
                        .zip(author_id.as_deref())
                        .and_then(|(space_id, author_id)| {
                            state.known_member_nickname(space_id, author_id)
                        })
                        .map(str::to_owned)
                        .or_else(|| {
                            message
                                .author
                                .as_ref()
                                .map(|author| author.display_name().to_owned())
                        })
                        .unwrap_or_else(|| t("chat:unknown"));
                    let accent_color = message.author.as_ref().and_then(|author| {
                        state
                            .users
                            .get(&author.id)
                            .and_then(|user| user.accent_color.clone())
                            .or_else(|| author.accent_color.clone())
                    });
                    (
                        true,
                        message.content.clone(),
                        name,
                        message.member.clone(),
                        accent_color,
                    )
                }
                None => (false, None, String::new(), None, None),
            }
        };
        let role_color = show_role_colors
            .then(|| {
                self.chat_view.upgrade().and_then(|chat| {
                    chat.read(cx)
                        .author_role_color(&self.channel_id, member.as_ref(), cx)
                })
            })
            .flatten();
        let author_color = mutualzz_client::message_author_color(
            show_role_colors,
            role_color.as_deref(),
            accent_color.as_deref(),
        );
        let muted = cx.theme().typography.colors.muted;
        let preview = has_message.then(|| {
            let preview_blocks = forum_post_preview(content.as_deref()).map(|preview| {
                markdown_blocks_for_role(
                    &mut self.markdown_cache,
                    &format!("forum-preview-{post_id}"),
                    &preview,
                    MarkdownRole::Preview,
                )
                .as_ref()
                .clone()
            });
            let blocks = forum_preview_blocks(&author_name, author_color, preview_blocks);
            self.render_forum_blocks(
                &format!("forum-preview-{post_id}"),
                &blocks,
                MarkdownLook {
                    role: MarkdownRole::Preview,
                    level: Some(TypographyLevel::BodySm),
                    text_color: muted,
                },
                Some(line_clamp),
                window,
                cx,
            )
        });
        PostCardData {
            id: post_id.to_owned(),
            focus,
            preview,
        }
    }

    fn forum_sort_menu(
        &self,
        sort: ForumSortOrder,
        layout: ForumLayout,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self
            .forum
            .as_ref()
            .is_some_and(|forum| forum.sort_menu_open);
        let radio = |checked: bool| RadioProps {
            color: ColorValue::Theme(Color::Neutral),
            checked,
            ..RadioProps::default()
        };
        let section_label = |key: &str, cx: &App| {
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::BOLD)
                .text_color(cx.theme().typography.colors.secondary)
                .child(t(key))
        };
        let sort_option =
            |id: &'static str, label: &str, value: ForumSortOrder, cx: &mut Context<Self>| {
                Radio::new(id, radio(sort == value))
                    .label(t(label))
                    .on_select({
                        let pane = cx.weak_entity();
                        move |_window, cx| {
                            let _ = pane.update(cx, |pane, cx| {
                                if let Some(forum) = pane.forum.as_mut() {
                                    forum.sort_order = Some(value);
                                }
                                cx.notify();
                            });
                        }
                    })
                    .into_any_element()
            };
        let layout_option =
            |id: &'static str, label: &str, value: ForumLayout, cx: &mut Context<Self>| {
                Radio::new(id, radio(layout == value))
                    .label(t(label))
                    .on_select({
                        let pane = cx.weak_entity();
                        move |_window, cx| {
                            let _ = pane.update(cx, |pane, cx| {
                                if let Some(forum) = pane.forum.as_mut() {
                                    forum.layout = Some(value);
                                }
                                cx.notify();
                            });
                        }
                    })
                    .into_any_element()
            };
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .min_w(px(SORT_MENU_MIN_WIDTH))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .child(section_label("chat:forum.sortBy", cx))
                    .child(radio_group(
                        false,
                        false,
                        vec![
                            sort_option(
                                "forum-sort-latest-activity",
                                "chat:forum.sortLatestActivity",
                                ForumSortOrder::LatestActivity,
                                cx,
                            ),
                            sort_option(
                                "forum-sort-creation-date",
                                "chat:forum.sortCreationDate",
                                ForumSortOrder::CreationDate,
                                cx,
                            ),
                        ],
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .child(section_label("chat:forum.viewAs", cx))
                    .child(radio_group(
                        false,
                        false,
                        vec![
                            layout_option(
                                "forum-layout-list",
                                "chat:forum.layoutList",
                                ForumLayout::List,
                                cx,
                            ),
                            layout_option(
                                "forum-layout-gallery",
                                "chat:forum.layoutGallery",
                                ForumLayout::Gallery,
                                cx,
                            ),
                        ],
                    )),
            );
        let pane = cx.weak_entity();
        Popover::new(
            "forum-sort-menu",
            PopoverProps {
                color: ColorValue::Theme(Color::Neutral),
                placement: Some(PopoverPlacement::Bottom),
                align: PopoverAlign::Start,
                elevation: paper::embossed(SORT_MENU_ELEVATION_EMBOSSED, SORT_MENU_ELEVATION),
                padding: px(SORT_MENU_PADDING),
                ..PopoverProps::default()
            },
        )
        .trigger(
            Button::new(
                "forum-sort-trigger",
                t("chat:forum.sortAndView"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Outlined,
                    color: Color::Neutral.into(),
                    shape: ShapeValue::Radius(PILL_RADIUS),
                    ..ButtonProps::default()
                },
            )
            .start_decorator(Icon::new(IconName::SortAscending).weight(Weight::Bold))
            .end_decorator(Icon::new(IconName::CaretDown).weight(Weight::Bold)),
        )
        .open(open)
        .on_open_change(move |is_open, _window, cx| {
            let _ = pane.update(cx, |pane, cx| {
                if let Some(forum) = pane.forum.as_mut() {
                    forum.sort_menu_open = is_open;
                }
                cx.notify();
            });
        })
        .child(content)
        .into_any_element()
    }

    fn forum_search_box(&self, can_post: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let forum = self.forum.as_ref()?;
        let search_input = forum.search_input.clone();
        let new_topic = can_post.then(|| {
            let search_input = search_input.clone();
            Button::new(
                "forum-new-topic",
                t("chat:forum.newPost"),
                ButtonProps::default(),
            )
            .start_decorator(Icon::new(IconName::Plus).weight(Weight::Bold))
            .on_click(cx.listener(move |pane, _event, window, cx| {
                let title = search_input.read(cx).text().trim().to_owned();
                pane.open_forum_composer((!title.is_empty()).then_some(title), window, cx);
            }))
        });
        let enter_input = search_input.clone();
        Some(
            div()
                .w_full()
                .text_size(px(SEARCH_FONT_SIZE))
                .on_key_down(
                    cx.listener(move |pane, event: &gpui::KeyDownEvent, window, cx| {
                        if event.keystroke.key != "enter" || !can_post {
                            return;
                        }
                        let title = enter_input.read(cx).text().trim().to_owned();
                        if title.is_empty() {
                            return;
                        }
                        cx.stop_propagation();
                        pane.open_forum_composer(Some(title), window, cx);
                    }),
                )
                .child(
                    Input::new(
                        "forum-search",
                        &search_input,
                        InputProps {
                            size: SizeValue::Size(Size::Lg),
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                    .min_height(px(SEARCH_MIN_HEIGHT))
                    .start_decorator(
                        Icon::new(IconName::MagnifyingGlass).size(px(SEARCH_ICON_SIZE)),
                    )
                    .when_some(new_topic, |input, button| input.end_decorator(button)),
                )
                .into_any_element(),
        )
    }

    fn forum_guidelines(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let topic = self.channel_topic.clone()?;
        let primary = cx.theme().typography.colors.primary;
        let secondary = cx.theme().typography.colors.secondary;
        let markdown = self.forum_markdown(
            "forum-guidelines",
            &topic,
            MarkdownLook {
                role: MarkdownRole::Channel,
                level: Some(TypographyLevel::BodyMd),
                text_color: primary,
            },
            None,
            window,
            cx,
        );
        Some(
            paper(
                PaperProps {
                    elevation: paper::embossed(5, 1),
                    surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_col()
            .gap(theme_spacing(1.0))
            .p(theme_spacing(3.0))
            .rounded(px(GUIDELINES_RADIUS))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .text_color(secondary)
                    .child(t("chat:forum.guidelines")),
            )
            .child(markdown)
            .into_any_element(),
        )
    }

    pub(super) fn forum_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let forum_data = forum_queries::forum(&self.channel_id, cx);
        let is_loading = forum_queries::forum_posts_loading(&self.channel_id, cx);
        let sort = self.forum_effective_sort(cx);
        let layout = self.forum_effective_layout(cx);
        let can_post = self.can_post_in_forum(cx);
        let (search, selected_tag_ids, loading_archived, archived_has_more, composer_open) =
            match self.forum.as_ref() {
                Some(forum) => (
                    forum.search_input.read(cx).text().to_owned(),
                    forum.selected_tag_ids.clone(),
                    forum.loading_archived,
                    forum.archived_has_more,
                    forum.composer.is_some(),
                ),
                None => return div().into_any_element(),
            };
        let (all_post_count, visible_ids) = {
            let state = self.client_state.read(cx);
            let posts: Vec<_> = state
                .threads_for_parent(&self.channel_id)
                .into_iter()
                .filter(|post| state.can_view_channel(&post.id))
                .collect();
            let count = posts.len();
            let visible = visible_forum_posts(posts, &search, &selected_tag_ids, sort)
                .into_iter()
                .map(|post| post.id.clone())
                .collect::<Vec<_>>();
            (count, visible)
        };

        let can_load_archived = !is_loading && archived_has_more && !loading_archived;
        if can_load_archived && let Some(forum) = self.forum.as_ref() {
            let offset = forum.scroll_handle.offset();
            let max_offset = forum.scroll_handle.max_offset();
            let remaining = f32::from(max_offset.y) + f32::from(offset.y);
            if remaining <= ARCHIVED_LOAD_MARGIN {
                self.load_archived_forum_posts(cx);
            }
        }

        let line_clamp = if layout == ForumLayout::Gallery { 2 } else { 1 };
        let card_data: Vec<PostCardData> = visible_ids
            .iter()
            .map(|post_id| self.post_card_data(post_id, line_clamp, window, cx))
            .collect();

        let guidelines = self.forum_guidelines(window, cx);
        let composer_or_search = if composer_open && can_post {
            Some(self.forum_composer(window, cx))
        } else {
            self.forum_search_box(can_post, cx)
        };
        let sort_menu = self.forum_sort_menu(sort, layout, cx);

        let open_thread_id = self
            .chat_view
            .upgrade()
            .and_then(|chat| chat.read(cx).open_thread_id().map(str::to_owned));
        let tags = forum_data
            .as_ref()
            .map(|forum| forum.sorted_tags())
            .unwrap_or_default();
        let weak_pane = cx.weak_entity();
        let tag_pills: Vec<AnyElement> = {
            let state = self.client_state.read(cx);
            tags.iter()
                .map(|tag| {
                    let tag_id = tag.id.clone();
                    let pane = weak_pane.clone();
                    forum_tag_pill(
                        SharedString::from(format!("forum-filter-tag-{}", tag.id)),
                        tag,
                        TagPillOptions {
                            selected: selected_tag_ids.contains(&tag.id),
                            disabled: false,
                            on_toggle: Some(Rc::new(move |_window, cx| {
                                let _ = pane.update(cx, |pane, cx| {
                                    pane.toggle_forum_tag_filter(&tag_id, cx)
                                });
                            })),
                        },
                        state,
                        &self.rest,
                        cx,
                    )
                })
                .collect()
        };

        let cards: Vec<AnyElement> = {
            let state = self.client_state.read(cx);
            card_data
                .into_iter()
                .filter_map(|data| {
                    let post = state.channels.get(&data.id)?;
                    let open_chat = self.chat_view.clone();
                    let open_id = data.id.clone();
                    let menu_id = data.id.clone();
                    let reaction_pane = weak_pane.clone();
                    let reaction_post_id = data.id.clone();
                    Some(forum_post_card(
                        ForumPostCardProps {
                            post,
                            forum: forum_data.as_ref(),
                            first_message: state.forum_first_message(&data.id),
                            layout,
                            unread: state.channel_is_unread(post),
                            open: open_thread_id.as_deref() == Some(data.id.as_str()),
                            preview: data.preview,
                            focus: data.focus,
                            on_open: Rc::new(move |window, cx| {
                                let open_id = open_id.clone();
                                let _ = open_chat.update(cx, |chat, cx| {
                                    chat.open_thread_in_panel(open_id, window, cx)
                                });
                            }),
                            on_context_menu: Rc::new(move |position, window, cx| {
                                crate::routes::authenticated::open_thread_menu(
                                    menu_id.clone(),
                                    position,
                                    window,
                                    cx,
                                )
                            }),
                            on_toggle_reaction: Rc::new(move |emoji, _window, cx| {
                                let post_id = reaction_post_id.clone();
                                let _ = reaction_pane.update(cx, |pane, cx| {
                                    pane.toggle_forum_reaction(post_id, emoji, cx)
                                });
                            }),
                        },
                        state,
                        &self.rest,
                        cx,
                    ))
                })
                .collect()
        };

        let text_colors = cx.theme().typography.colors;
        let list = if !is_loading && cards.is_empty() {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(1.0))
                .py(theme_spacing(6.0))
                .text_center()
                .child(
                    div()
                        .typography(TypographyLevel::TitleMd)
                        .font_weight(FontWeight::BOLD)
                        .child(if all_post_count == 0 {
                            t("chat:forum.emptyTitle")
                        } else {
                            t("chat:forum.noMatches")
                        }),
                )
                .when(all_post_count == 0, |empty| {
                    empty.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(text_colors.muted)
                            .child(t("chat:forum.emptyBody")),
                    )
                })
                .into_any_element()
        } else if layout == ForumLayout::Gallery {
            let measured_width = self
                .forum
                .as_ref()
                .map(|forum| forum.gallery_width.clone())
                .unwrap_or_default();
            let gap = f32::from(theme_spacing(2.0));
            let columns = gallery_column_count(measured_width.get(), gap);
            let pane_id = cx.entity_id();
            div()
                .w_full()
                .relative()
                .child(
                    gpui::canvas(
                        move |bounds, _window, cx| {
                            let width = f32::from(bounds.size.width);
                            if (measured_width.get() - width).abs() > 0.5 {
                                measured_width.set(width);
                                cx.notify(pane_id);
                            }
                        },
                        |_bounds, _state, _window, _cx| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h_0(),
                )
                .grid()
                .grid_cols(columns as u16)
                .gap(theme_spacing(2.0))
                .children(cards)
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(theme_spacing(2.0))
                .children(cards)
                .into_any_element()
        };

        let scroll_handle = self
            .forum
            .as_ref()
            .map(|forum| forum.scroll_handle.clone())
            .unwrap_or_default();
        div()
            .id("forum-scroll")
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&scroll_handle)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(theme_spacing(3.0))
                    .p(theme_spacing(4.0))
                    .children(guidelines)
                    .children(composer_or_search)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(theme_spacing(1.5))
                            .child(sort_menu)
                            .children(tag_pills),
                    )
                    .child(list)
                    .when(is_loading || loading_archived, |column| {
                        column.child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_center()
                                .py(theme_spacing(4.0))
                                .child(CircularProgress::new(
                                    "forum-loading",
                                    CircularProgressProps {
                                        size: SizeValue::Size(Size::Sm),
                                        ..CircularProgressProps::default()
                                    },
                                )),
                        )
                    }),
            )
            .into_any_element()
    }
}

fn gallery_column_count(content_width: f32, gap: f32) -> usize {
    if content_width <= GALLERY_CARD_MIN_WIDTH {
        return 1;
    }
    (((content_width + gap) / (GALLERY_CARD_MIN_WIDTH + gap)).floor() as usize).max(1)
}

pub(super) fn forum_error_message(error: &anyhow::Error, fallback_key: &str) -> String {
    let message = error.to_string();
    if message.trim().is_empty() {
        t(fallback_key)
    } else {
        message
    }
}
