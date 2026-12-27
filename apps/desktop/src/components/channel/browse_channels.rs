use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, ScrollHandle, SharedString, Window, div, prelude::*};
use gpui_phosphor::IconName;
use mutualzz_client::channel_follows::CategoryFollowState;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{ActiveTheme, Checkbox, CheckboxProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::channel::channel_icon::{
    ChannelCustomIcon, channel_custom_icon, channel_icon, channel_icon_or_glyph,
};
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::channel::channel_topic::channel_topic_preview;
use crate::components::channel::space_page_shell::space_page_shell;
use crate::components::user_settings::settings_field::{
    settings_section_described, settings_toggle_row,
};

const ROW_ICON_SIZE: f32 = 20.0;
const CONTENT_MAX_WIDTH_REMS: f32 = 46.0;
const TABS_MAX_WIDTH_REMS: f32 = 80.0;

pub type ShowAllHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
pub type FollowHandler = Rc<dyn Fn(&str, bool, &mut Window, &mut App)>;
pub type OpenChannelHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

pub struct BrowseChannelsHandlers {
    pub on_show_all: ShowAllHandler,
    pub on_follow: FollowHandler,
    pub on_open: OpenChannelHandler,
}

pub struct BrowseChannelRow {
    pub id: String,
    pub name: String,
    pub topic: Option<String>,
    pub channel_type: ChannelType,
    pub custom_icon: Option<ChannelCustomIcon>,
    pub followed: bool,
}

pub struct BrowseCategory {
    pub id: String,
    pub name: String,
    pub follow_state: CategoryFollowState,
}

pub struct BrowseGroup {
    pub category: Option<BrowseCategory>,
    pub rows: Vec<BrowseChannelRow>,
}

pub struct ChannelsRolesPage {
    pub tabs: AnyElement,
    pub customize: Option<AnyElement>,
}

pub struct BrowseChannelsData {
    pub space_id: String,
    pub show_all: bool,
    pub groups: Vec<BrowseGroup>,
}

impl BrowseChannelsData {
    pub fn channel_count(&self) -> usize {
        self.groups.iter().map(|group| group.rows.len()).sum()
    }
}

pub fn browse_channels_data(
    state: &ClientState,
    rest: &RestClient,
    space_id: &str,
) -> Option<BrowseChannelsData> {
    if !state.spaces.iter().any(|space| space.id == space_id) {
        return None;
    }
    let show_all = !state.hides_unfollowed_channels(space_id);
    let groups = state
        .browse_channel_groups(space_id)
        .into_iter()
        .map(|group| BrowseGroup {
            category: group.category_id.as_ref().and_then(|category_id| {
                let category = state.channels.get(category_id)?;
                Some(BrowseCategory {
                    id: category_id.clone(),
                    name: category.name.clone().unwrap_or_default(),
                    follow_state: state.category_follow_state(
                        space_id,
                        category_id,
                        &group.channel_ids,
                    ),
                })
            }),
            rows: group
                .channel_ids
                .iter()
                .filter_map(|channel_id| {
                    let channel = state.channels.get(channel_id)?;
                    Some(BrowseChannelRow {
                        id: channel_id.clone(),
                        name: channel.name.clone().unwrap_or_default(),
                        topic: channel.topic.clone().filter(|topic| !topic.is_empty()),
                        channel_type: channel.channel_type,
                        custom_icon: channel_custom_icon(channel, state, rest),
                        followed: show_all || state.is_channel_followed(space_id, channel_id),
                    })
                })
                .collect(),
        })
        .collect();
    Some(BrowseChannelsData {
        space_id: space_id.to_owned(),
        show_all,
        groups,
    })
}

fn uppercase_label_source(source: &str) -> String {
    let characters: Vec<char> = source.chars().collect();
    let mut output = String::with_capacity(source.len());
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        let closing = match character {
            '<' => characters[index + 1..]
                .iter()
                .position(|candidate| *candidate == '>'),
            ':' => characters[index + 1..]
                .iter()
                .position(|candidate| !(candidate.is_alphanumeric() || "_+-".contains(*candidate)))
                .filter(|offset| characters[index + 1 + offset] == ':' && *offset > 0),
            _ => None,
        };
        match closing {
            Some(offset) => {
                let end = index + 1 + offset;
                output.extend(&characters[index..=end]);
                index = end + 1;
            }
            None => {
                output.extend(character.to_uppercase());
                index += 1;
            }
        }
    }
    output
}

fn channel_row(
    space_id: &str,
    row: BrowseChannelRow,
    show_all: bool,
    handlers: &BrowseChannelsHandlers,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let focus_handle = window
        .use_keyed_state(
            SharedString::from(format!("browse-channel-{}-focus", row.id)),
            cx,
            |_window, cx| cx.focus_handle().tab_stop(true),
        )
        .read(cx)
        .clone();
    let name = channel_name(
        &format!("browse-channel-name-{}-{space_id}", row.id),
        &row.name,
        ChannelNameLook {
            level: Some(TypographyLevel::BodyMd),
            text_color: text_colors.primary,
            hash: false,
        },
        window,
        cx,
    );
    let topic = row.topic.as_deref().and_then(|topic| {
        channel_topic_preview(
            &format!("browse-channel-topic-{}", row.id),
            &row.id,
            topic,
            text_colors.muted,
            window,
            cx,
        )
    });
    let click_open = handlers.on_open.clone();
    let key_open = handlers.on_open.clone();
    let click_channel = row.id.clone();
    let key_channel = row.id.clone();
    let follow = handlers.on_follow.clone();
    let follow_channel = row.id.clone();
    let followed = row.followed;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .id(SharedString::from(format!("browse-channel-{}", row.id)))
                .role(gpui::accesskit::Role::Button)
                .track_focus(&focus_handle)
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.0))
                .flex_1()
                .min_w_0()
                .cursor_pointer()
                .on_click(move |_event, window, cx| click_open(&click_channel, window, cx))
                .on_key_down(move |event, window, cx| {
                    if event.keystroke.key != "enter" {
                        return;
                    }
                    cx.stop_propagation();
                    key_open(&key_channel, window, cx);
                })
                .children(channel_icon_or_glyph(
                    row.custom_icon.as_ref(),
                    channel_icon(row.channel_type),
                    ROW_ICON_SIZE,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::BOLD)
                                .min_w_0()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(name),
                        )
                        .children(
                            topic.map(|topic| div().min_w_0().overflow_hidden().child(topic)),
                        ),
                ),
        )
        .child(
            Checkbox::new(
                SharedString::from(format!("browse-channel-{}-follow", row.id)),
                CheckboxProps {
                    checked: followed,
                    disabled: show_all,
                    ..CheckboxProps::default()
                },
            )
            .on_change(move |_checked, window, cx| follow(&follow_channel, !followed, window, cx)),
        )
        .into_any_element()
}

fn category_header(
    space_id: &str,
    category: BrowseCategory,
    show_all: bool,
    handlers: &BrowseChannelsHandlers,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let secondary = cx.theme().typography.colors.secondary;
    let name = channel_name(
        &format!("browse-category-name-{}-{space_id}", category.id),
        &uppercase_label_source(&category.name),
        ChannelNameLook {
            level: Some(TypographyLevel::LabelSm),
            text_color: secondary,
            hash: false,
        },
        window,
        cx,
    );
    let follow = handlers.on_follow.clone();
    let category_id = category.id.clone();
    let followed = category.follow_state.followed;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .typography(TypographyLevel::LabelSm)
                .font_weight(FontWeight::BOLD)
                .text_color(secondary)
                .flex_1()
                .min_w_0()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(name),
        )
        .child(
            Checkbox::new(
                SharedString::from(format!("browse-category-{}-follow", category.id)),
                CheckboxProps {
                    checked: followed,
                    indeterminate: category.follow_state.indeterminate,
                    disabled: show_all,
                    ..CheckboxProps::default()
                },
            )
            .label(t("space:browseChannels.followCategory"))
            .on_change(move |_checked, window, cx| follow(&category_id, !followed, window, cx)),
        )
        .into_any_element()
}

pub fn browse_channels(
    data: BrowseChannelsData,
    handlers: BrowseChannelsHandlers,
    channels_roles: Option<ChannelsRolesPage>,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let BrowseChannelsData {
        space_id,
        show_all,
        groups,
    } = data;
    let show_all_handler = handlers.on_show_all.clone();
    let show_all_section = settings_section_described(
        "",
        Some(&t("space:browseChannels.description")),
        vec![
            settings_toggle_row(
                "browse-channels-show-all",
                &t("space:browseChannels.showAll"),
                Some(&t("space:browseChannels.showAllDescription")),
                show_all,
                move |value, window, cx| show_all_handler(value, window, cx),
                cx,
            )
            .into_any_element(),
        ],
        cx,
    )
    .into_any_element();
    let group_elements: Vec<AnyElement> = groups
        .into_iter()
        .map(|group| {
            let key = group.category.as_ref().map_or_else(
                || "uncategorized".to_owned(),
                |category| category.id.clone(),
            );
            let header = group.category.map(|category| {
                category_header(&space_id, category, show_all, &handlers, window, cx)
            });
            let rows: Vec<AnyElement> = group
                .rows
                .into_iter()
                .map(|row| channel_row(&space_id, row, show_all, &handlers, window, cx))
                .collect();
            let rows_section =
                (!rows.is_empty()).then(|| settings_section_described("", None, rows, cx));
            div()
                .id(SharedString::from(format!("browse-group-{key}")))
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .children(header)
                .children(rows_section)
                .into_any_element()
        })
        .collect();

    let title = if channels_roles.is_some() {
        t("space:channelsRoles.title")
    } else {
        t("space:browseChannels.title")
    };
    let (tabs, customize) = match channels_roles {
        Some(page) => (Some(page.tabs), page.customize),
        None => (None, None),
    };
    let content = match customize {
        Some(customize) => customize,
        None => div()
            .flex()
            .flex_col()
            .gap(theme_spacing(5.0))
            .w_full()
            .max_w(gpui::rems(CONTENT_MAX_WIDTH_REMS))
            .mx_auto()
            .px(theme_spacing(5.0))
            .py(theme_spacing(5.0))
            .child(show_all_section)
            .children(group_elements)
            .into_any_element(),
    };
    space_page_shell(
        "browse-channels-scroll",
        IconName::ListMagnifyingGlass,
        title,
        Some(scroll),
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(tabs.map(|tabs| {
                div()
                    .w_full()
                    .max_w(gpui::rems(TABS_MAX_WIDTH_REMS))
                    .mx_auto()
                    .px(theme_spacing(5.0))
                    .pt(theme_spacing(5.0))
                    .child(tabs)
            }))
            .child(content)
            .into_any_element(),
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::uppercase_label_source;

    #[test]
    fn uppercase_keeps_emoji_shortcodes_and_tags() {
        assert_eq!(
            uppercase_label_source("game :smile: chat <:pog:12> é"),
            "GAME :smile: CHAT <:pog:12> É"
        );
        assert_eq!(uppercase_label_source("a: b"), "A: B");
    }
}
