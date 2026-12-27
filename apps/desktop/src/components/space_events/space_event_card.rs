use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, KeyDownEvent, ObjectFit, Resource, SharedString, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_events::{
    SPACE_EVENT_ENTITY_VOICE, SpaceEvent, format_event_time, is_live, repeat_label,
};
use mutualzz_i18n::{t, t_count};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{ActiveTheme, PaperProps, StyledTypography};
use mutualzz_ui_core::{SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing};

use crate::components::channel::channel_icon::channel_icon;
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::paper::{self, paper};

const CARD_RADIUS: f32 = 12.0;
const COVER_HEIGHT: f32 = 160.0;
const ICON_SIZE: f32 = 16.0;
const DESCRIPTION_LINE_CLAMP: usize = 2;

pub type OpenEvent = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct SpaceEventCardProps {
    pub id: SharedString,
    pub event: SpaceEvent,
    pub channel_name: Option<AnyElement>,
    pub cover: Option<Resource>,
    pub full_description: bool,
    pub show_interested: bool,
    pub actions: Vec<AnyElement>,
    pub on_open: Option<OpenEvent>,
}

fn info_row(icon: Icon, content: AnyElement, cx: &App) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.5))
        .min_w_0()
        .child(
            div()
                .flex_none()
                .text_color(text_colors.primary)
                .child(icon.size(px(ICON_SIZE))),
        )
        .child(
            div()
                .min_w_0()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.secondary)
                .truncate()
                .child(content),
        )
        .into_any_element()
}

pub fn event_channel_name(key: &str, name: &str, window: &mut Window, cx: &mut App) -> AnyElement {
    let text_color = cx.theme().typography.colors.secondary;
    channel_name(
        key,
        name,
        ChannelNameLook {
            level: Some(TypographyLevel::BodySm),
            text_color,
            hash: false,
        },
        window,
        cx,
    )
}

pub fn space_event_card(props: SpaceEventCardProps, cx: &App) -> AnyElement {
    let SpaceEventCardProps {
        id,
        event,
        channel_name,
        cover,
        full_description,
        show_interested,
        actions,
        on_open,
    } = props;
    let theme = cx.theme().clone();
    let text_colors = theme.typography.colors;
    let live = is_live(&event);
    let mut time_label = if live {
        t("space:events.liveNow")
    } else {
        format_event_time(&event.starts_at)
    };
    if !live && let Some(ends_at) = event.ends_at.as_deref() {
        time_label.push_str(&format!(" – {}", format_event_time(ends_at)));
    }
    let location = if event.entity_type == SPACE_EVENT_ENTITY_VOICE {
        info_row(
            channel_icon(ChannelType::Voice).unwrap_or_else(|| Icon::new(IconName::SpeakerHigh)),
            channel_name.unwrap_or_else(|| t("space:events.unknownChannel").into_any_element()),
            cx,
        )
    } else {
        info_row(
            Icon::new(IconName::MapPin).weight(Weight::Fill),
            event
                .location
                .clone()
                .unwrap_or_default()
                .into_any_element(),
            cx,
        )
    };
    let repeat = event.recurrence.as_ref().map(|recurrence| {
        info_row(
            Icon::new(IconName::ArrowsClockwise).weight(Weight::Bold),
            repeat_label(Some(recurrence)).into_any_element(),
            cx,
        )
    });
    let interested = show_interested.then(|| {
        info_row(
            Icon::new(IconName::Users).weight(Weight::Fill),
            t_count("space:events.interestedCount", event.interested_count, &[]).into_any_element(),
            cx,
        )
    });
    let description = event.description.clone().map(|description| {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(text_colors.secondary)
            .when(!full_description, |text| {
                text.line_clamp(DESCRIPTION_LINE_CLAMP)
            })
            .child(description)
    });
    let time_color = if live {
        theme.colors.success
    } else {
        text_colors.secondary
    };
    let body = div()
        .id(SharedString::from(format!("{id}-body")))
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .p(theme_spacing(3.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(
                    div()
                        .flex_none()
                        .text_color(if live {
                            theme.colors.success
                        } else {
                            text_colors.primary
                        })
                        .child(
                            Icon::new(IconName::CalendarBlank)
                                .weight(Weight::Fill)
                                .size(px(ICON_SIZE)),
                        ),
                )
                .child(
                    div()
                        .typography(TypographyLevel::LabelSm)
                        .font_weight(FontWeight::BOLD)
                        .text_color(time_color)
                        .child(time_label),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .typography(TypographyLevel::H6)
                        .font_weight(FontWeight::BOLD)
                        .child(event.name.clone()),
                )
                .children(description),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(location)
                .children(repeat)
                .children(interested),
        )
        .when_some(on_open, |body, on_open| {
            let key_open = on_open.clone();
            body.role(gpui::accesskit::Role::Button)
                .aria_label(SharedString::from(event.name.clone()))
                .cursor_pointer()
                .tab_index(0)
                .on_click(move |_event, window, cx| on_open(window, cx))
                .on_key_down(move |key: &KeyDownEvent, window, cx| {
                    let key_name = key.keystroke.key.as_str();
                    if key_name == "enter" || key_name == "space" {
                        cx.stop_propagation();
                        key_open(window, cx);
                    }
                })
        });
    let actions_row = (!actions.is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(theme_spacing(1.25))
            .px(theme_spacing(3.0))
            .pb(theme_spacing(3.0))
            .children(actions)
    });
    paper(
        PaperProps {
            elevation: paper::embossed(3, 0),
            surface_role: mutualzz_ui::has_wallpaper()
                .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_none()
    .rounded(px(CARD_RADIUS))
    .overflow_hidden()
    .children(cover.map(|cover| {
        div().flex().w_full().h(px(COVER_HEIGHT)).child(
            crate::utils::local_image::resource_img(cover)
                .size_full()
                .rounded_t(px(CARD_RADIUS))
                .object_fit(ObjectFit::Cover),
        )
    }))
    .child(body)
    .children(actions_row)
    .into_any_element()
}
