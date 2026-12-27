use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, FontWeight, Hsla, ObjectFit, Pixels, SharedString, StyledImage, Window, div,
    img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_guide::{
    GuideRulesTodo, SpaceGuide, SpaceGuideResource, SpaceGuideTodo, is_todo_done,
    space_guide_progress,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{Channel, Space};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, parse_css_color, theme_spacing, with_alpha};

use super::guide_welcome_card::{
    GuideWelcomeCardProps, guide_welcome_card, welcome_author, welcome_viewer_name,
};
use crate::components::channel::channel_icon::channel_entity_icon;
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::channel::space_page_shell::space_page_shell;
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::space::space_icon::space_icon;

const CONTENT_MAX_WIDTH_REMS: f32 = 60.0;
const BANNER_HEIGHT: f32 = 200.0;
const BANNER_RADIUS: f32 = 12.0;
const BANNER_ALPHA: u8 = 35;
const ICON_SIZE: f32 = 80.0;
const ICON_FRAME_RADIUS: f32 = 20.0;
const TODO_RADIUS: f32 = 8.0;
const TODO_ICON_SIZE: f32 = 24.0;
const TODO_CHANNEL_ICON_SIZE: f32 = 14.0;
const ROW_IDLE_ALPHA: u8 = 6;
const ROW_HOVER_ALPHA: u8 = 12;
const RESOURCE_BORDER_ALPHA: u8 = 10;
const RESOURCE_RADIUS: f32 = 10.0;
const RESOURCE_PLACEHOLDER_ALPHA: u8 = 25;
const RESOURCE_PLACEHOLDER_ICON_SIZE: f32 = 40.0;
const RESOURCE_PLACEHOLDER_OPACITY: f32 = 0.6;
const RESOURCE_ASPECT_RATIO: f32 = 16.0 / 9.0;
const RESOURCE_MIN_WIDTH: f32 = 220.0;
const RESOURCE_DESCRIPTION_LINES: usize = 2;
const ROW_TRANSITION: Duration = Duration::from_millis(120);

pub type OpenGuideChannel = Rc<dyn Fn(&str, &mut Window, &mut App)>;
pub type GuideRowClick = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct SpaceGuidePageData {
    pub space: Space,
    pub guide: SpaceGuide,
    pub rules_todo: Option<GuideRulesTodo>,
    pub channels: Vec<Channel>,
    pub icon_url: Option<String>,
    pub banner_url: Option<String>,
}

pub fn space_guide_page_data(
    state: &ClientState,
    rest: &RestClient,
    space_id: &str,
    guide: SpaceGuide,
) -> Option<SpaceGuidePageData> {
    let space = state
        .spaces
        .iter()
        .find(|space| space.id == space_id)?
        .clone();
    let channels = guide
        .todos
        .iter()
        .map(|todo| todo.channel_id.as_str())
        .chain(
            guide
                .resources
                .iter()
                .map(|resource| resource.channel_id.as_str()),
        )
        .filter_map(|channel_id| state.channels.get(channel_id).cloned())
        .collect();
    Some(SpaceGuidePageData {
        icon_url: rest.space_icon_url(&space),
        banner_url: rest
            .space_guide_banner_url(&space.id, space.guide_banner.as_deref())
            .or_else(|| rest.space_banner_url_for(&space.id, space.banner.as_deref())),
        rules_todo: state.guide_rules_todo(space_id),
        channels,
        guide,
        space,
    })
}

fn section_title(title: String, trailing: Option<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex_1()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::BOLD)
                .child(title),
        )
        .children(trailing)
        .into_any_element()
}

fn guide_channel_name(
    key: &str,
    channel: &Channel,
    level: TypographyLevel,
    text_color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    channel_name(
        key,
        channel.name.as_deref().unwrap_or_default(),
        ChannelNameLook {
            level: Some(level),
            text_color,
            hash: false,
        },
        window,
        cx,
    )
}

struct TodoRowProps {
    key: String,
    title: String,
    done: bool,
    leading: Option<AnyElement>,
    channel: Option<Channel>,
    on_click: GuideRowClick,
}

fn todo_row(props: TodoRowProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let text_colors = theme.typography.colors;
    let idle = with_alpha(colors.neutral, ROW_IDLE_ALPHA);
    let hover = with_alpha(colors.neutral, ROW_HOVER_ALPHA);
    let done = props.done;
    let channel_row = props.channel.as_ref().map(|channel| {
        let name = guide_channel_name(
            &format!("guide-todo-channel-{}", props.key),
            channel,
            TypographyLevel::BodyXs,
            text_colors.muted,
            window,
            cx,
        );
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .children(channel_entity_icon(channel, TODO_CHANNEL_ICON_SIZE, cx))
            .child(name)
    });
    let on_click = props.on_click;
    div()
        .id(SharedString::from(format!("guide-todo-{}", props.key)))
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(3.0))
        .w_full()
        .py(theme_spacing(3.0))
        .px(theme_spacing(4.0))
        .rounded(px(TODO_RADIUS))
        .bg(idle)
        .text_color(text_colors.primary)
        .cursor_pointer()
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            ROW_TRANSITION,
            gpui::css_ease,
        )
        .hover(move |style| style.bg(hover))
        .on_click(move |_event, window, cx| on_click(window, cx))
        .child(
            div()
                .flex()
                .text_color(if done { colors.success } else { colors.neutral })
                .child(if done {
                    Icon::new(IconName::CheckCircle)
                        .weight(Weight::Fill)
                        .size(px(TODO_ICON_SIZE))
                } else {
                    Icon::new(IconName::Circle).size(px(TODO_ICON_SIZE))
                }),
        )
        .children(props.leading)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(done, |title| {
                            title.line_through().text_color(text_colors.muted)
                        })
                        .child(props.title),
                )
                .children(channel_row),
        )
        .child(Icon::new(IconName::CaretRight).weight(Weight::Bold))
        .into_any_element()
}

fn client_state_emoji(todo: &SpaceGuideTodo, rest: &RestClient, cx: &App) -> Option<AnyElement> {
    let state = crate::stores::client_state_store::get(cx)?;
    forum_tag_emoji(
        todo.emoji_id.as_deref(),
        todo.emoji_unicode.as_deref(),
        TODO_ICON_SIZE,
        state.read(cx),
        rest,
    )
}

fn resource_card(
    data: &SpaceGuidePageData,
    resource: &SpaceGuideResource,
    rest: &RestClient,
    on_open: OpenGuideChannel,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let text_colors = theme.typography.colors;
    let idle = with_alpha(colors.neutral, ROW_IDLE_ALPHA);
    let hover = with_alpha(colors.neutral, ROW_HOVER_ALPHA);
    let placeholder = data
        .space
        .banner_color
        .as_deref()
        .and_then(parse_css_color)
        .unwrap_or_else(|| with_alpha(colors.primary, RESOURCE_PLACEHOLDER_ALPHA));
    let channel = data
        .channels
        .iter()
        .find(|channel| channel.id == resource.channel_id);
    let image_url = resource
        .image
        .as_deref()
        .and_then(|image| rest.space_guide_resource_url(&data.space.id, image));
    let media = match image_url {
        Some(url) => div()
            .flex()
            .size_full()
            .child(
                img(url)
                    .size_full()
                    .rounded_t(px(RESOURCE_RADIUS))
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element(),
        None => div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .opacity(RESOURCE_PLACEHOLDER_OPACITY)
            .children(channel.and_then(|channel| {
                channel_entity_icon(channel, RESOURCE_PLACEHOLDER_ICON_SIZE, cx)
            }))
            .into_any_element(),
    };
    let channel_id = resource.channel_id.clone();
    div()
        .id(SharedString::from(format!(
            "guide-resource-{}",
            resource.id
        )))
        .flex()
        .flex_col()
        .w_full()
        .overflow_hidden()
        .rounded(px(RESOURCE_RADIUS))
        .border_1()
        .border_color(with_alpha(colors.neutral, RESOURCE_BORDER_ALPHA))
        .bg(idle)
        .text_color(text_colors.primary)
        .cursor_pointer()
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            ROW_TRANSITION,
            gpui::css_ease,
        )
        .hover(move |style| style.bg(hover))
        .on_click(move |_event, window, cx| on_open(&channel_id, window, cx))
        .child(
            div()
                .flex()
                .w_full()
                .aspect_ratio(RESOURCE_ASPECT_RATIO)
                .rounded_t(px(RESOURCE_RADIUS))
                .bg(placeholder)
                .child(media),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .p(theme_spacing(3.0))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(resource.title.clone()),
                )
                .children(
                    resource
                        .description
                        .clone()
                        .filter(|description| !description.is_empty())
                        .map(|description| {
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(text_colors.muted)
                                .line_clamp(RESOURCE_DESCRIPTION_LINES)
                                .child(description)
                        }),
                ),
        )
        .into_any_element()
}

fn resource_columns(width: Pixels, gap: Pixels) -> u16 {
    let width = f32::from(width);
    let gap = f32::from(gap);
    (((width + gap) / (RESOURCE_MIN_WIDTH + gap)).floor() as u16).max(1)
}

fn resource_grid(cards: Vec<AnyElement>, window: &mut Window, cx: &mut App) -> AnyElement {
    let measured: Rc<Cell<Pixels>> = window
        .use_keyed_state("space-guide-resource-width", cx, |_window, _cx| {
            Rc::new(Cell::new(px(0.0)))
        })
        .read(cx)
        .clone();
    let gap = theme_spacing(3.0);
    let columns = resource_columns(measured.get(), gap);
    div()
        .w_full()
        .on_children_prepainted(move |children, window, _cx| {
            let Some(bounds) = children.first() else {
                return;
            };
            if measured.replace(bounds.size.width) != bounds.size.width {
                window.refresh();
            }
        })
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(columns)
                .gap(gap)
                .children(cards),
        )
        .into_any_element()
}

pub fn space_guide_page(
    data: SpaceGuidePageData,
    rest: &RestClient,
    on_open: OpenGuideChannel,
    on_open_rules: GuideRowClick,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let muted = theme.typography.colors.muted;
    let primary = colors.primary;
    let surface = colors.surface.solid();
    let banner_background = data
        .space
        .banner_color
        .as_deref()
        .and_then(parse_css_color)
        .unwrap_or_else(|| with_alpha(colors.primary, BANNER_ALPHA));
    let progress = space_guide_progress(&data.guide, data.rules_todo);
    let (author, viewer_name) = match crate::stores::client_state_store::get(cx) {
        Some(state) => {
            let state = state.read(cx);
            (
                data.guide
                    .welcome_author_id
                    .as_deref()
                    .and_then(|author_id| welcome_author(state, &data.space.id, author_id)),
                welcome_viewer_name(state, &data.space.id),
            )
        }
        None => (None, String::new()),
    };
    let welcome = guide_welcome_card(
        GuideWelcomeCardProps {
            author,
            viewer_name,
            message: data.guide.welcome_message.clone(),
            compact: false,
            trailing: None,
        },
        rest,
        cx,
    );
    let rules_row = data.rules_todo.map(|rules_todo| {
        todo_row(
            TodoRowProps {
                key: "rules".to_owned(),
                title: t("space:guide.rulesTodo"),
                done: rules_todo.done,
                leading: Some(
                    div()
                        .flex()
                        .text_color(primary)
                        .child(Icon::new(IconName::Scroll).size(px(TODO_ICON_SIZE)))
                        .into_any_element(),
                ),
                channel: None,
                on_click: on_open_rules.clone(),
            },
            window,
            cx,
        )
    });
    let todos = (progress.total > 0).then(|| {
        let rows: Vec<AnyElement> = rules_row
            .into_iter()
            .chain(data.guide.todos.iter().map(|todo| {
                let channel = data
                    .channels
                    .iter()
                    .find(|channel| channel.id == todo.channel_id)
                    .cloned();
                let open = on_open.clone();
                let channel_id = todo.channel_id.clone();
                todo_row(
                    TodoRowProps {
                        key: todo.id.clone(),
                        title: todo.title.clone(),
                        done: is_todo_done(&data.guide, &todo.id),
                        leading: client_state_emoji(todo, rest, cx),
                        channel,
                        on_click: Rc::new(move |window, cx| open(&channel_id, window, cx)),
                    },
                    window,
                    cx,
                )
            }))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(section_title(
                t("space:guide.todosTitle"),
                Some(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t_args(
                            "space:guide.progress",
                            &[("done", &progress.done), ("total", &progress.total)],
                        ))
                        .into_any_element(),
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .children(rows),
            )
    });
    let resources = (!data.guide.resources.is_empty()).then(|| {
        let cards: Vec<AnyElement> = data
            .guide
            .resources
            .iter()
            .map(|resource| resource_card(&data, resource, rest, on_open.clone(), cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(section_title(t("space:guide.resourcesTitle"), None))
            .child(resource_grid(cards, window, cx))
    });
    let icon = space_icon(
        "space-guide-icon",
        &data.space.name,
        data.icon_url.clone(),
        false,
        ICON_SIZE,
        cx,
    );
    let header = div()
        .flex()
        .flex_col()
        .child(
            div()
                .relative()
                .flex()
                .h(px(BANNER_HEIGHT))
                .rounded(px(BANNER_RADIUS))
                .overflow_hidden()
                .bg(banner_background)
                .children(data.banner_url.clone().map(|url| {
                    img(url)
                        .size_full()
                        .rounded(px(BANNER_RADIUS))
                        .object_fit(ObjectFit::Cover)
                })),
        )
        .child(
            div()
                .relative()
                .flex()
                .flex_row()
                .items_end()
                .gap(theme_spacing(3.0))
                .px(theme_spacing(4.0))
                .mt(px(-ICON_SIZE / 2.0))
                .child(
                    div()
                        .flex()
                        .rounded(px(ICON_FRAME_RADIUS))
                        .p(theme_spacing(1.0))
                        .bg(surface)
                        .child(icon),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .pb(theme_spacing(1.0))
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::H4)
                                .font_weight(FontWeight::BOLD)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(data.space.name.clone()),
                        ),
                ),
        );
    space_page_shell(
        "space-guide-scroll",
        IconName::Signpost,
        t("space:guide.title"),
        None,
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(gpui::rems(CONTENT_MAX_WIDTH_REMS))
            .mx_auto()
            .px(theme_spacing(5.0))
            .py(theme_spacing(5.0))
            .gap(theme_spacing(6.0))
            .child(header)
            .child(welcome)
            .children(todos)
            .children(resources)
            .into_any_element(),
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_columns_follow_the_css_auto_fill_rule() {
        let gap = px(12.0);
        assert_eq!(resource_columns(px(0.0), gap), 1);
        assert_eq!(resource_columns(px(452.0), gap), 2);
        assert_eq!(resource_columns(px(451.0), gap), 1);
        assert_eq!(resource_columns(px(920.0), gap), 4);
        assert_eq!(resource_columns(px(915.0), gap), 3);
    }
}
