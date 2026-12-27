use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, Hsla, MouseButton, Pixels, Point, SharedString, Window, div, point,
    prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::app_url::ParsedAppUrl;
use mutualzz_client::navigation::AppRoute;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::channel::channel_icon::channel_entity_icon;
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::open_link::open_path;
use crate::components::space::space_icon::small_space_icon;
use crate::components::user::user_avatar::{AvatarCosmetics, user_avatar_with_cosmetics};
use crate::routes::authenticated::{
    MenuSpaceMember, SpaceMenuAnchor, UserMenuTarget, open_channel_menu, open_channel_message,
    open_space_menu, open_user_menu,
};
use crate::stores::query_client;
use crate::stores::{client_state_store, link_resolver_store, post_store, space_event_queries};

const PILL_RADIUS: f32 = 4.0;
const PILL_ALPHA: f32 = 0x22 as f32 / 255.0;
const PILL_HOVER_ALPHA: f32 = 0x66 as f32 / 255.0;
const PILL_ICON_SIZE: f32 = 14.0;
const PILL_CARET_SIZE: f32 = 10.0;
const PILL_IMAGE_SIZE: f32 = 16.0;
const FOCUS_RING_WIDTH: f32 = 2.0;

type OpenPill = Rc<dyn Fn(&mut Window, &mut App)>;
type PillContextMenu = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

struct LinkPill {
    content: Vec<AnyElement>,
    on_open: Option<OpenPill>,
    on_context_menu: Option<PillContextMenu>,
}

fn pill_text(text: impl Into<SharedString>, color: Hsla) -> AnyElement {
    div()
        .min_w_0()
        .line_height(relative(1.0))
        .text_color(color)
        .child(text.into())
        .into_any_element()
}

fn pill_icon(icon: Icon, size: f32) -> AnyElement {
    div()
        .flex_none()
        .child(icon.size(px(size)))
        .into_any_element()
}

fn link_pill(
    id: SharedString,
    pill: LinkPill,
    interactive: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = cx.theme().colors;
    let info = colors.info;
    let focus_ring = colors.primary;
    let on_open = pill.on_open.filter(|_on_open| interactive);
    let on_context_menu = pill
        .on_context_menu
        .filter(|_on_context_menu| on_open.is_some());
    let focus_handle = on_open.is_some().then(|| {
        window
            .use_keyed_state(
                SharedString::from(format!("{id}-focus")),
                cx,
                |_window, cx| cx.focus_handle().tab_stop(true),
            )
            .read(cx)
            .clone()
    });
    let is_focused = window.last_input_was_keyboard()
        && focus_handle
            .as_ref()
            .is_some_and(|focus_handle| focus_handle.is_focused(window));
    div()
        .id(id)
        .user_select_none()
        .when(!interactive, |element| {
            element.whitespace_nowrap().text_ellipsis()
        })
        .when_some(focus_handle, |element, focus_handle| {
            element.track_focus(&focus_handle)
        })
        .when(is_focused, |element| {
            element.shadow(vec![BoxShadow {
                color: focus_ring,
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(FOCUS_RING_WIDTH),
                inset: false,
            }])
        })
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.5))
        .px(theme_spacing(0.75))
        .max_w_full()
        .min_w_0()
        .rounded(px(PILL_RADIUS))
        .overflow_hidden()
        .bg(Hsla {
            a: PILL_ALPHA,
            ..info
        })
        .when_some(on_open, |element, on_open| {
            let key_open = on_open.clone();
            element
                .on_key_down(move |event, window, cx| {
                    if event.keystroke.key == "enter" {
                        cx.stop_propagation();
                        key_open(window, cx);
                    }
                })
                .cursor_pointer()
                .hover(move |element| {
                    element.bg(Hsla {
                        a: PILL_HOVER_ALPHA,
                        ..info
                    })
                })
                .on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    on_open(window, cx);
                })
        })
        .when_some(on_context_menu, |element, on_context_menu| {
            element.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                on_context_menu(event.position, window, cx);
            })
        })
        .children(pill.content)
        .into_any_element()
}

const HASHTAG_LINE_HEIGHT: f32 = 1.6;

pub fn hashtag_pill(id: SharedString, tag: &str, window: &mut Window, cx: &mut App) -> AnyElement {
    link_pill(
        id,
        LinkPill {
            content: vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .line_height(relative(HASHTAG_LINE_HEIGHT))
                    .child(format!("#{tag}"))
                    .into_any_element(),
            ],
            on_open: None,
            on_context_menu: None,
        },
        false,
        window,
        cx,
    )
}

pub fn unknown_mention(
    id: SharedString,
    label: String,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let secondary = cx.theme().typography.colors.secondary;
    link_pill(
        id,
        LinkPill {
            content: vec![pill_text(format!("@{label}"), secondary)],
            on_open: None,
            on_context_menu: None,
        },
        false,
        window,
        cx,
    )
}

pub fn channel_link(
    id: SharedString,
    channel_id: &str,
    message_id: Option<&str>,
    is_dm: bool,
    interactive: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = cx.theme().typography.colors;
    let state = client_state_store::get(cx);
    let state = state.as_ref().map(|state| state.read(cx));
    let channel = state.and_then(|state| state.channels.get(channel_id));
    let is_direct_message = channel.is_some_and(|channel| channel.is_direct_message());
    let can_view = match (state, channel) {
        (Some(_state), Some(channel)) if is_direct_message => {
            message_id.is_some() && channel.space_id.is_none()
        }
        (Some(state), Some(channel)) => {
            channel.channel_type != mutualzz_protocol::ChannelType::Category
                && state.own_channel_permissions(channel_id).is_some()
                && state.can_view_channel(channel_id)
        }
        _ => false,
    };
    let visible_channel = channel.filter(|_channel| can_view);
    let is_available = visible_channel.is_some() || (is_dm && channel.is_none());

    let space_channel_name = visible_channel
        .filter(|channel| channel.space_id.is_some())
        .and_then(|channel| channel.name.clone());
    let name = visible_channel
        .zip(state)
        .and_then(|(channel, state)| state.searchable_channel_name(channel));
    let label = match name {
        Some(name) => name,
        None if is_dm => t("common:notifications.directMessage"),
        None => t("chat:mentions.channelNoAccess"),
    };
    let text_color = if is_available {
        colors.primary
    } else {
        colors.secondary
    };
    let mut content = Vec::new();
    if let Some(icon) =
        visible_channel.and_then(|channel| channel_entity_icon(channel, PILL_ICON_SIZE, cx))
    {
        content.push(icon);
    }
    let name_index = content.len();
    if space_channel_name.is_none() {
        content.push(pill_text(label, text_color));
    }
    if is_available && message_id.is_some() {
        content.push(pill_icon(Icon::new(IconName::CaretRight), PILL_CARET_SIZE));
        content.push(pill_icon(
            Icon::new(IconName::ChatCircle).weight(Weight::Fill),
            PILL_ICON_SIZE,
        ));
    }

    let on_open = is_available.then(|| {
        let channel_id = channel_id.to_owned();
        let message_id = message_id.map(str::to_owned);
        Rc::new(move |window: &mut Window, cx: &mut App| {
            open_channel_message(channel_id.clone(), message_id.clone(), is_dm, window, cx)
        }) as OpenPill
    });
    let on_context_menu = visible_channel
        .and_then(|channel| channel.space_id.clone())
        .map(|space_id| {
            let channel_id = channel_id.to_owned();
            Rc::new(
                move |position: Point<Pixels>, window: &mut Window, cx: &mut App| {
                    open_channel_menu(space_id.clone(), channel_id.clone(), position, window, cx)
                },
            ) as PillContextMenu
        });
    if let Some(space_channel_name) = space_channel_name {
        content.insert(
            name_index,
            div()
                .min_w_0()
                .line_height(relative(1.0))
                .child(channel_name(
                    &format!("{id}-name"),
                    &space_channel_name,
                    ChannelNameLook {
                        level: None,
                        text_color,
                        hash: false,
                    },
                    window,
                    cx,
                ))
                .into_any_element(),
        );
    }
    link_pill(
        id,
        LinkPill {
            content,
            on_open,
            on_context_menu,
        },
        interactive,
        window,
        cx,
    )
}

fn space_link(
    id: SharedString,
    space_id: &str,
    interactive: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = cx.theme().typography.colors;
    let state = client_state_store::get(cx);
    let space = state.as_ref().and_then(|state| {
        state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == space_id)
    });
    let mut content = Vec::new();
    if let Some(space) = space {
        content.push(small_space_icon(
            &space.name,
            rest.space_icon_url(space),
            PILL_IMAGE_SIZE,
            PILL_RADIUS,
            cx,
        ));
        content.push(pill_text(space.name.clone(), colors.primary));
    } else {
        content.push(pill_text(
            t("chat:mentions.channelNoAccess"),
            colors.secondary,
        ));
    }
    let on_open = space.map(|space| {
        let space_id = space.id.clone();
        Rc::new(move |window: &mut Window, cx: &mut App| {
            open_path(AppRoute::SpaceHome(space_id.clone()).to_path(), window, cx)
        }) as OpenPill
    });
    let on_context_menu = space.map(|space| {
        let space_id = space.id.clone();
        Rc::new(
            move |position: Point<Pixels>, window: &mut Window, cx: &mut App| {
                open_space_menu(
                    space_id.clone(),
                    false,
                    SpaceMenuAnchor::Mouse(position),
                    window,
                    cx,
                )
            },
        ) as PillContextMenu
    });
    link_pill(
        id,
        LinkPill {
            content,
            on_open,
            on_context_menu,
        },
        interactive,
        window,
        cx,
    )
}

fn post_link(
    id: SharedString,
    post_id: &str,
    interactive: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let author = post_store::post(post_id, cx)
        .and_then(|post| post.author)
        .or_else(|| {
            let author_id = link_resolver_store::post_author_id(post_id, cx)?;
            let state = client_state_store::get(cx)?;
            state.read(cx).users.get(&author_id).cloned()
        });
    if author.is_none() {
        link_resolver_store::request_post(post_id, rest, cx);
    }
    let label = match &author {
        Some(author) => t_args("chat:mentions.postBy", &[("name", &author.display_name())]),
        None => t("chat:mentions.post"),
    };
    let post_id = post_id.to_owned();
    link_pill(
        id,
        LinkPill {
            content: vec![
                pill_icon(
                    Icon::new(IconName::Article).weight(Weight::Fill),
                    PILL_ICON_SIZE,
                ),
                pill_text(label, cx.theme().typography.colors.primary),
            ],
            on_open: Some(Rc::new(move |window, cx| {
                open_path(AppRoute::FeedPost(post_id.clone()).to_path(), window, cx)
            })),
            on_context_menu: None,
        },
        interactive,
        window,
        cx,
    )
}

fn changelog_link(
    id: SharedString,
    changelog_id: &str,
    interactive: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    crate::components::changelog::ensure_changelog(rest, changelog_id, cx);
    let label = query_client::data::<mutualzz_client::Changelog>(
        &crate::components::changelog::changelog_key(changelog_id),
        cx,
    )
    .map(|changelog| changelog.title.clone())
    .unwrap_or_else(|| t("chat:mentions.changelog"));
    let changelog_id = changelog_id.to_owned();
    link_pill(
        id,
        LinkPill {
            content: vec![
                pill_icon(
                    Icon::new(IconName::Sparkle).weight(Weight::Fill),
                    PILL_ICON_SIZE,
                ),
                pill_text(label, cx.theme().typography.colors.primary),
            ],
            on_open: Some(Rc::new(move |window, cx| {
                open_path(
                    AppRoute::Changelog(changelog_id.clone()).to_path(),
                    window,
                    cx,
                )
            })),
            on_context_menu: None,
        },
        interactive,
        window,
        cx,
    )
}

fn event_link(
    id: SharedString,
    space_id: &str,
    event_id: &str,
    interactive: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let is_member = client_state_store::get(cx).is_some_and(|state| {
        state
            .read(cx)
            .spaces
            .iter()
            .any(|space| space.id == space_id)
    });
    if is_member {
        space_event_queries::ensure_space_events(rest, space_id, cx);
    }
    let event = is_member
        .then(|| space_event_queries::space_events(space_id, cx))
        .flatten()
        .and_then(|events| events.into_iter().find(|event| event.id == event_id));
    let text_colors = cx.theme().typography.colors;
    let (label, color) = match event.as_ref() {
        Some(event) => (event.name.clone(), text_colors.primary),
        None => (t("space:events.unknownEvent"), text_colors.secondary),
    };
    let space_id = space_id.to_owned();
    let event_id = event_id.to_owned();
    let on_open = event.is_some().then(|| {
        Rc::new(move |window: &mut Window, cx: &mut App| {
            crate::routes::authenticated::open_space_events(&space_id, Some(&event_id), window, cx)
        }) as OpenPill
    });
    link_pill(
        id,
        LinkPill {
            content: vec![
                pill_icon(
                    Icon::new(IconName::CalendarBlank).weight(Weight::Bold),
                    PILL_ICON_SIZE,
                ),
                pill_text(label, color),
            ],
            on_open,
            on_context_menu: None,
        },
        interactive,
        window,
        cx,
    )
}

fn profile_link(
    id: SharedString,
    username: &str,
    space_id: Option<&str>,
    interactive: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (user, member) = match client_state_store::get(cx) {
        Some(state) => {
            let state = state.read(cx);
            let user = state.find_user_by_username(username).cloned();
            let member = user.as_ref().zip(space_id).and_then(|(user, space_id)| {
                state
                    .known_space_members(space_id)
                    .into_iter()
                    .find(|member| member.user_id == user.id)
            });
            (user, member)
        }
        None => (None, None),
    };
    if user.is_none() {
        link_resolver_store::request_user(username, rest, cx);
    }
    let name = member
        .as_ref()
        .and_then(|member| member.nickname.clone())
        .filter(|nickname| !nickname.is_empty())
        .or_else(|| user.as_ref().map(|user| user.display_name().to_owned()))
        .unwrap_or_else(|| username.to_owned());
    let mut content = Vec::new();
    if user.is_some() {
        content.push(
            user_avatar_with_cosmetics(
                user.as_ref(),
                rest,
                PILL_IMAGE_SIZE,
                false,
                AvatarCosmetics {
                    member: member
                        .as_ref()
                        .and_then(|member| member.equipped_cosmetics.as_ref()),
                    ..AvatarCosmetics::default()
                },
                cx,
            )
            .into_any_element(),
        );
    }
    content.push(pill_text(name, cx.theme().typography.colors.primary));
    content.push(pill_icon(Icon::new(IconName::CaretRight), PILL_CARET_SIZE));
    content.push(pill_icon(
        Icon::new(IconName::IdentificationCard).weight(Weight::Fill),
        PILL_ICON_SIZE,
    ));
    let path = AppRoute::UserProfile(username.to_owned(), space_id.map(str::to_owned)).to_path();
    let menu_space_id = space_id.map(str::to_owned);
    let on_context_menu = user.map(|user| {
        let target = UserMenuTarget {
            user,
            inside_dms: false,
            space_member: member
                .zip(menu_space_id)
                .map(|(member, space_id)| MenuSpaceMember {
                    space_id,
                    nickname: member.nickname,
                    role_ids: member.role_ids,
                }),
        };
        Rc::new(
            move |position: Point<Pixels>, window: &mut Window, cx: &mut App| {
                open_user_menu(target.clone(), position, window, cx)
            },
        ) as PillContextMenu
    });
    link_pill(
        id,
        LinkPill {
            content,
            on_open: Some(Rc::new(move |window, cx| {
                open_path(path.clone(), window, cx)
            })),
            on_context_menu,
        },
        interactive,
        window,
        cx,
    )
}

pub fn app_link(
    id: SharedString,
    link: &ParsedAppUrl,
    interactive: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match link {
        ParsedAppUrl::Channel {
            channel_id,
            message_id,
            is_dm,
        } => channel_link(
            id,
            channel_id,
            message_id.as_deref(),
            *is_dm,
            interactive,
            window,
            cx,
        ),
        ParsedAppUrl::Space { space_id } => space_link(id, space_id, interactive, rest, window, cx),
        ParsedAppUrl::Post { post_id } => post_link(id, post_id, interactive, rest, window, cx),
        ParsedAppUrl::Changelog { changelog_id } => {
            changelog_link(id, changelog_id, interactive, rest, window, cx)
        }
        ParsedAppUrl::Event { space_id, event_id } => {
            event_link(id, space_id, event_id, interactive, rest, window, cx)
        }
        ParsedAppUrl::Profile { username, space_id } => profile_link(
            id,
            username,
            space_id.as_deref(),
            interactive,
            rest,
            window,
            cx,
        ),
    }
}
