use std::collections::HashSet;
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, Hsla, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::ClientState;
use mutualzz_client::onboarding_draft::{
    OnboardingChannelGroup, RoleBlock, onboarding_role_block, toggle_group, toggle_id,
};
use mutualzz_client::roles::roles_by_hierarchy;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{Channel, Space};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, DividerColor, DividerProps,
    StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyColor, TypographyLevel, Variant, theme_spacing,
};

use super::onboarding_chip_picker::{ChipElementBuilder, ChipPickerItem, ChipSelectionHandler};
use crate::components::button;
use crate::components::channel::channel_icon::channel_entity_icon;
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::channel::channel_topic::channel_topic_preview;
use crate::components::role::role_icon::{RoleIconProps, role_icon};
use crate::components::role::role_name::{RoleNameProps, role_name};
use crate::components::settings::settings_card::settings_card;
use crate::components::user_settings::settings_field::settings_section;

const ROW_ICON_SIZE: f32 = 20.0;
const SUMMARY_ICON_SIZE: f32 = 16.0;
const SUMMARY_ICON_OPACITY: f32 = 0.7;
const ITEM_ICON_SIZE: f32 = 16.0;
const BLOCKED_OPACITY: f32 = 0.5;
const DIVIDER_OPACITY: f32 = 0.25;
const ROLE_DOT_SIZE: f32 = 10.0;
const ROLE_DOT_EMPTY_OPACITY: f32 = 0.4;
const ROLE_ICON_SIZE: f32 = 15.4;

pub type PageAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn requirement_line(met: bool, label: String, cx: &App) -> AnyElement {
    let colors = cx.theme().colors;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .flex()
                .text_color(if met { colors.success } else { colors.warning })
                .child(
                    Icon::new(if met {
                        IconName::CheckCircle
                    } else {
                        IconName::WarningCircle
                    })
                    .weight(Weight::Fill),
                ),
        )
        .child(div().typography(TypographyLevel::BodySm).child(label))
        .into_any_element()
}

pub fn page_header(
    title: Option<String>,
    description: String,
    links: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .children(title.map(|title| {
            div()
                .typography(TypographyLevel::H6)
                .font_weight(FontWeight::BOLD)
                .child(title)
        }))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .child(description),
        )
        .children(links)
        .into_any_element()
}

pub fn preview_link(on_click: PageAction) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .pt(theme_spacing(0.5))
        .child(
            Button::new(
                "onboarding-settings-preview",
                t("space:onboarding.settings.preview"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Plain,
                    color: Color::Primary.into(),
                    ..button::default_props()
                },
            )
            .on_click(move |_event, window, cx| on_click(window, cx)),
        )
        .into_any_element()
}

pub fn back_button(on_click: PageAction) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .child(
            Button::new(
                "onboarding-settings-back",
                t("common:back"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Outlined,
                    color: Color::Neutral.into(),
                    ..button::default_props()
                },
            )
            .start_decorator(Icon::new(IconName::ArrowLeft).weight(Weight::Bold))
            .on_click(move |_event, window, cx| on_click(window, cx)),
        )
        .into_any_element()
}

pub fn muted_divider(cx: &App) -> AnyElement {
    mutualzz_ui::divider(
        DividerProps {
            line_color: DividerColor::Typography(TypographyColor::Muted),
            ..DividerProps::default()
        },
        cx,
    )
    .opacity(DIVIDER_OPACITY)
    .into_any_element()
}

fn named_channel(
    key: &str,
    channel: &Channel,
    level: Option<TypographyLevel>,
    text_color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    channel_name(
        key,
        channel.name.as_deref().unwrap_or_default(),
        ChannelNameLook {
            level,
            text_color,
            hash: false,
        },
        window,
        cx,
    )
}

fn icon_slot(icon: Option<AnyElement>, size: f32) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .children(icon)
        .into_any_element()
}

fn ellipsis(child: AnyElement) -> gpui::Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(child)
}

pub struct DefaultChannelsProps {
    pub groups: Vec<OnboardingChannelGroup>,
    pub viewable: HashSet<String>,
    pub selected: Vec<String>,
    pub on_change: ChipSelectionHandler,
}

fn default_channel_row(
    channel: &Channel,
    checked: bool,
    disabled_reason: Option<String>,
    on_toggle: PageAction,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let blocked = disabled_reason.is_some() && !checked;
    let name = named_channel(
        &format!("onboarding-default-{}", channel.id),
        channel,
        Some(TypographyLevel::BodyMd),
        text_colors.primary,
        window,
        cx,
    );
    let topic = channel
        .topic
        .as_deref()
        .filter(|topic| !topic.is_empty())
        .and_then(|topic| {
            channel_topic_preview(
                &format!("onboarding-default-topic-{}", channel.id),
                &channel.id,
                topic,
                text_colors.muted,
                window,
                cx,
            )
        });
    let checkbox_toggle = on_toggle.clone();
    let row = div()
        .id(SharedString::from(format!(
            "onboarding-default-row-{}",
            channel.id
        )))
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.0))
        .when(blocked, |row| {
            row.opacity(BLOCKED_OPACITY)
                .cursor(gpui::CursorStyle::OperationNotAllowed)
        })
        .when(!blocked, |row| {
            row.cursor_pointer()
                .on_click(move |_event, window, cx| on_toggle(window, cx))
        })
        .child(icon_slot(
            channel_entity_icon(channel, ROW_ICON_SIZE, cx),
            ROW_ICON_SIZE,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(ellipsis(name).font_weight(FontWeight::BOLD))
                .children(topic.map(|topic| div().min_w_0().overflow_hidden().child(topic))),
        )
        .child(
            Checkbox::new(
                SharedString::from(format!("onboarding-default-check-{}", channel.id)),
                CheckboxProps {
                    checked,
                    disabled: blocked,
                    ..CheckboxProps::default()
                },
            )
            .on_change(move |_checked, window, cx| {
                if !blocked {
                    checkbox_toggle(window, cx);
                }
            }),
        );
    match disabled_reason {
        Some(reason) => Tooltip::new(
            SharedString::from(format!("onboarding-default-tip-{}", channel.id)),
            TooltipProps {
                placement: TooltipPlacement::Left,
                ..crate::components::tooltip::props(reason)
            },
        )
        .child(row)
        .into_any_element(),
        None => row.into_any_element(),
    }
}

fn group_header(
    key: &str,
    label: AnyElement,
    eligible_ids: Vec<String>,
    selected: &[String],
    on_change: ChipSelectionHandler,
    cx: &App,
) -> AnyElement {
    let picked = eligible_ids
        .iter()
        .filter(|id| selected.contains(id))
        .count();
    let all_picked = !eligible_ids.is_empty() && picked == eligible_ids.len();
    let selected = selected.to_vec();
    let checkbox = (!eligible_ids.is_empty()).then(|| {
        Checkbox::new(
            SharedString::from(format!("onboarding-group-check-{key}")),
            CheckboxProps {
                checked: all_picked,
                indeterminate: picked > 0 && !all_picked,
                ..CheckboxProps::default()
            },
        )
        .on_change(move |_checked, window, cx| {
            on_change(toggle_group(&selected, &eligible_ids), window, cx)
        })
    });
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.0))
        .pr(theme_spacing(2.5))
        .child(
            ellipsis(label)
                .flex_1()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().typography.colors.secondary),
        )
        .children(checkbox)
        .into_any_element()
}

pub fn onboarding_default_channels(
    props: DefaultChannelsProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let DefaultChannelsProps {
        groups,
        viewable,
        selected,
        on_change,
    } = props;
    let text_colors = cx.theme().typography.colors;
    if groups.is_empty() {
        return div()
            .typography(TypographyLevel::BodySm)
            .text_color(text_colors.muted)
            .child(t("space:onboarding.settings.noChannels"))
            .into_any_element();
    }
    let mut sections = Vec::new();
    for group in &groups {
        let key = group.category.as_ref().map_or_else(
            || "uncategorized".to_owned(),
            |category| category.id.clone(),
        );
        let label = match &group.category {
            Some(category) => named_channel(
                &format!("onboarding-group-{key}"),
                category,
                None,
                text_colors.secondary,
                window,
                cx,
            ),
            None => div()
                .child(t("space:onboarding.settings.uncategorized"))
                .into_any_element(),
        };
        let eligible_ids: Vec<String> = group
            .channels
            .iter()
            .filter(|channel| viewable.contains(&channel.id))
            .map(|channel| channel.id.clone())
            .collect();
        let header = group_header(&key, label, eligible_ids, &selected, on_change.clone(), cx);
        let rows: Vec<AnyElement> = group
            .channels
            .iter()
            .map(|channel| {
                let checked = selected.contains(&channel.id);
                let disabled_reason = (!viewable.contains(&channel.id))
                    .then(|| t("space:onboarding.settings.notVisibleToEveryone"));
                let toggled = toggle_id(&selected, &channel.id);
                let change = on_change.clone();
                default_channel_row(
                    channel,
                    checked,
                    disabled_reason,
                    Rc::new(move |window, cx| change(toggled.clone(), window, cx)),
                    window,
                    cx,
                )
            })
            .collect();
        sections.push(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.0))
                .child(header)
                .child(settings_section("", rows, cx))
                .into_any_element(),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(4.0))
        .children(sections)
        .into_any_element()
}

pub fn onboarding_channel_summary(
    groups: &[OnboardingChannelGroup],
    selected: &[String],
    sendable: usize,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let text_colors = theme.typography.colors;
    let picked: Vec<(Option<&Channel>, Vec<&Channel>)> = groups
        .iter()
        .map(|group| {
            (
                group.category.as_ref(),
                group
                    .channels
                    .iter()
                    .filter(|channel| selected.contains(&channel.id))
                    .collect::<Vec<_>>(),
            )
        })
        .filter(|(_category, channels)| !channels.is_empty())
        .collect();
    let total: usize = picked
        .iter()
        .map(|(_category, channels)| channels.len())
        .sum();
    let body = if picked.is_empty() {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(text_colors.muted)
            .child(t("space:onboarding.settings.summaryEmpty"))
            .into_any_element()
    } else {
        let mut group_elements = Vec::new();
        for (category, channels) in &picked {
            let category_label = category.map(|category| {
                ellipsis(named_channel(
                    &format!("onboarding-summary-category-{}", category.id),
                    category,
                    Some(TypographyLevel::BodyXs),
                    text_colors.secondary,
                    window,
                    cx,
                ))
                .font_weight(FontWeight::BOLD)
            });
            let rows: Vec<AnyElement> = channels
                .iter()
                .map(|channel| {
                    let name = named_channel(
                        &format!("onboarding-summary-{}", channel.id),
                        channel,
                        Some(TypographyLevel::BodySm),
                        text_colors.primary,
                        window,
                        cx,
                    );
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .min_w_0()
                        .child(div().opacity(SUMMARY_ICON_OPACITY).child(icon_slot(
                            channel_entity_icon(channel, SUMMARY_ICON_SIZE, cx),
                            SUMMARY_ICON_SIZE,
                        )))
                        .child(ellipsis(name).font_weight(FontWeight::SEMIBOLD))
                        .into_any_element()
                })
                .collect();
            group_elements.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .children(category_label)
                    .children(rows)
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .children(group_elements)
            .into_any_element()
    };
    settings_card(cx)
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::BOLD)
                        .text_color(primary)
                        .child(t_args(
                            "space:onboarding.settings.summaryChattable",
                            &[("number", &sendable)],
                        )),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::BOLD)
                        .child(t_args(
                            "space:onboarding.settings.summaryTotal",
                            &[("number", &total)],
                        )),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(text_colors.muted)
                .child(t("space:onboarding.settings.summaryHint")),
        )
        .child(muted_divider(cx))
        .child(body)
        .into_any_element()
}

fn channel_label_builder(key: String, channel: Channel, muted: bool) -> ChipElementBuilder {
    Rc::new(move |window, cx| {
        let text_colors = cx.theme().typography.colors;
        let color = if muted {
            text_colors.muted
        } else {
            text_colors.primary
        };
        named_channel(&key, &channel, None, color, window, cx)
    })
}

fn channel_icon_builder(channel: Channel) -> ChipElementBuilder {
    Rc::new(move |_window, cx| {
        icon_slot(
            channel_entity_icon(&channel, ITEM_ICON_SIZE, cx),
            ITEM_ICON_SIZE,
        )
    })
}

pub fn onboarding_channel_items(
    groups: &[OnboardingChannelGroup],
    category_hint: &str,
) -> Vec<ChipPickerItem> {
    let mut items = Vec::new();
    for group in groups {
        if let Some(category) = &group.category {
            items.push(ChipPickerItem {
                id: category.id.clone(),
                label: channel_label_builder(
                    format!("onboarding-item-{}", category.id),
                    category.clone(),
                    true,
                ),
                search_text: category.name.clone().unwrap_or_default(),
                icon: Some(channel_icon_builder(category.clone())),
                hint: Some(category_hint.to_owned()),
                header: true,
                group_key: Some(category.id.clone()),
                group_label: Some(channel_label_builder(
                    format!("onboarding-item-group-{}", category.id),
                    category.clone(),
                    true,
                )),
                disabled_reason: None,
            });
        }
        for channel in &group.channels {
            items.push(ChipPickerItem {
                id: channel.id.clone(),
                label: channel_label_builder(
                    format!("onboarding-item-{}", channel.id),
                    channel.clone(),
                    false,
                ),
                search_text: channel.name.clone().unwrap_or_default(),
                icon: Some(channel_icon_builder(channel.clone())),
                hint: None,
                header: false,
                group_key: group.category.as_ref().map(|category| category.id.clone()),
                group_label: group.category.as_ref().map(|category| {
                    channel_label_builder(
                        format!("onboarding-item-group-{}-{}", category.id, channel.id),
                        category.clone(),
                        true,
                    )
                }),
                disabled_reason: None,
            });
        }
    }
    items
}

fn parse_role_color(color: Option<&str>) -> Option<Hsla> {
    color
        .filter(|color| !color.is_empty())
        .and_then(|color| gpui::Rgba::try_from(color).ok())
        .map(Hsla::from)
}

pub fn onboarding_role_items(state: &ClientState, space: &Space) -> Vec<ChipPickerItem> {
    roles_by_hierarchy(space)
        .into_iter()
        .map(|role| {
            let disabled_reason =
                onboarding_role_block(state, space, role).map(|block| match block {
                    RoleBlock::Unsafe => t("space:onboarding.settings.roleUnsafe"),
                    RoleBlock::AboveYou => t("space:onboarding.settings.roleAboveYou"),
                });
            let label_role = role.clone();
            let icon_role = role.clone();
            ChipPickerItem {
                id: role.id.clone(),
                label: Rc::new(move |window, cx| {
                    let color = parse_role_color(label_role.color.as_deref())
                        .unwrap_or(cx.theme().typography.colors.primary);
                    role_name(
                        RoleNameProps {
                            id: SharedString::from(format!("onboarding-role-{}", label_role.id)),
                            name: &label_role.name,
                            text_color: color,
                            level: None,
                            name_style: None,
                            prefix: None,
                            font_scale: 1.0,
                            font_weight: None,
                        },
                        window,
                        cx,
                    )
                }),
                search_text: role.name.clone(),
                icon: Some(Rc::new(move |_window, cx| {
                    let color = parse_role_color(icon_role.color.as_deref());
                    let dot_color = color.unwrap_or(cx.theme().typography.colors.primary);
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .size(px(ROLE_DOT_SIZE))
                                .flex_none()
                                .rounded_full()
                                .bg(dot_color)
                                .when(color.is_none(), |dot| dot.opacity(ROLE_DOT_EMPTY_OPACITY)),
                        )
                        .children(role_icon(
                            Some(&icon_role),
                            RoleIconProps {
                                respect_setting: false,
                                with_tooltip: false,
                                ..RoleIconProps::new(
                                    format!("onboarding-role-icon-{}", icon_role.id),
                                    px(ROLE_ICON_SIZE),
                                )
                            },
                            cx,
                        ))
                        .into_any_element()
                })),
                hint: None,
                header: false,
                group_key: None,
                group_label: None,
                disabled_reason,
            }
        })
        .collect()
}
