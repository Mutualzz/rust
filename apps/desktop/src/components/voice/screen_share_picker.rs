use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, FontWeight, ImageSource, ObjectFit, RenderImage, SharedString, Window, div,
    img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, Modal, PaperProps, PaperVariant, Select,
    SelectOption, SelectProps, StyledTypography, Switch, SwitchProps,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::paper::{self, paper};
use crate::stores::app_store::SCREEN_SHARE_QUALITY_OPTIONS;

const PICKER_WIDTH: f32 = 860.0;
const PICKER_MAX_WIDTH_FRACTION: f32 = 0.95;
const PICKER_MAX_HEIGHT_FRACTION: f32 = 0.9;
const PICKER_RADIUS: f32 = 12.0;
const GRID_MAX_HEIGHT: f32 = 420.0;
const GRID_GAP: f32 = 12.0;
const TILE_MIN_WIDTH: f32 = 180.0;
const TILE_RADIUS: f32 = 12.0;
const THUMBNAIL_RADIUS: f32 = 8.0;
const THUMBNAIL_BACKGROUND: u32 = 0x111111;
const SIDEBAR_WIDTH: f32 = 260.0;
const SIDEBAR_MIN_WIDTH: f32 = 240.0;
const EMPTY_ICON_SIZE: f32 = 40.0;
const APP_NAME: &str = "Mutualzz";
const SYSTEM_SETTINGS_URL: &str = "ms-settings:privacy";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerTab {
    Screen,
    Window,
}

pub struct PickerSource {
    pub id: String,
    pub name: String,
    pub is_screen: bool,
    pub thumbnail: Option<Arc<RenderImage>>,
}

pub struct ScreenPickerState {
    pub sources: Vec<PickerSource>,
    pub selected: Option<String>,
    pub include_audio: bool,
    pub quality: String,
    pub tab: PickerTab,
}

impl Drop for ScreenPickerState {
    fn drop(&mut self) {
        for source in self.sources.drain(..) {
            if let Some(thumbnail) = source.thumbnail {
                crate::components::voice::video_view::queue_dropped_image(thumbnail);
            }
        }
    }
}

pub enum PickerAction {
    SetTab(PickerTab),
    Select(String),
    SetQuality(String),
    SetIncludeAudio(bool),
    GoLive,
    Cancel,
}

pub type PickerHandler = Rc<dyn Fn(PickerAction, &mut App)>;

fn thumbnail(image: Option<Arc<RenderImage>>) -> gpui::Div {
    div()
        .w_full()
        .aspect_ratio(16.0 / 9.0)
        .rounded(px(THUMBNAIL_RADIUS))
        .overflow_hidden()
        .bg(gpui::rgb(THUMBNAIL_BACKGROUND))
        .children(image.map(|image| {
            img(ImageSource::Render(image))
                .size_full()
                .object_fit(ObjectFit::Cover)
        }))
}

pub fn screen_share_picker(
    state: &ScreenPickerState,
    on_action: PickerHandler,
    window: &mut Window,
    cx: &mut App,
) -> Modal {
    let theme = cx.theme().clone();
    let muted = theme.typography.colors.muted;
    let screens: Vec<&PickerSource> = state
        .sources
        .iter()
        .filter(|source| source.is_screen)
        .collect();
    let windows: Vec<&PickerSource> = state
        .sources
        .iter()
        .filter(|source| !source.is_screen)
        .collect();
    let visible = if state.tab == PickerTab::Screen {
        &screens
    } else {
        &windows
    };
    let selected = state
        .sources
        .iter()
        .find(|source| state.selected.as_deref() == Some(source.id.as_str()));

    let tab_button = |id: &'static str, label: String, tab: PickerTab| {
        let action = on_action.clone();
        Button::new(
            id,
            label,
            ButtonProps {
                variant: if state.tab == tab {
                    Variant::Solid
                } else {
                    Variant::Soft
                },
                color: ButtonColor::from(Color::Neutral),
                ..button::default_props()
            },
        )
        .on_click(move |_event, _window, cx| action(PickerAction::SetTab(tab), cx))
    };

    let body: AnyElement =
        if visible.is_empty() {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(theme_spacing(1.5))
                .py(theme_spacing(4.0))
                .child(
                    Icon::new(IconName::Monitor)
                        .weight(Weight::Fill)
                        .size(px(EMPTY_ICON_SIZE)),
                )
                .child(div().text_color(muted).text_center().child(
                    if state.tab == PickerTab::Screen {
                        t("chat:voice.screenShare.noScreens")
                    } else {
                        t("chat:voice.screenShare.noWindows")
                    },
                ))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .text_center()
                        .child(t_args(
                            "chat:voice.screenShare.permissionHint",
                            &[("appName", &APP_NAME)],
                        )),
                )
                .child(
                    Button::new(
                        "screen-share-open-settings",
                        t("chat:voice.screenShare.openSystemSettings"),
                        ButtonProps {
                            variant: Variant::Soft,
                            color: ButtonColor::from(Color::Neutral),
                            ..button::default_props()
                        },
                    )
                    .on_click(|_event, _window, cx| cx.open_url(SYSTEM_SETTINGS_URL)),
                )
                .into_any_element()
        } else {
            let tiles: Vec<AnyElement> = visible
                .iter()
                .map(|source| {
                    let is_selected = state.selected.as_deref() == Some(source.id.as_str());
                    let action = on_action.clone();
                    let source_id = source.id.clone();
                    paper(
                        PaperProps {
                            variant: if is_selected {
                                PaperVariant::Solid
                            } else {
                                PaperVariant::Soft
                            },
                            color: if is_selected {
                                Color::Success.into()
                            } else {
                                Color::Neutral.into()
                            },
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .id(SharedString::from(format!("screen-source-{}", source.id)))
                    .flex_col()
                    .flex_grow(1.0)
                    .flex_basis(px(TILE_MIN_WIDTH))
                    .min_w(px(TILE_MIN_WIDTH))
                    .rounded(px(TILE_RADIUS))
                    .p(theme_spacing(1.5))
                    .gap(theme_spacing(1.25))
                    .cursor_pointer()
                    .on_click(move |_event, _window, cx| {
                        action(PickerAction::Select(source_id.clone()), cx)
                    })
                    .child(thumbnail(source.thumbnail.clone()))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .truncate()
                            .child(source.name.clone()),
                    )
                    .into_any_element()
                })
                .collect();
            div()
                .id("screen-share-sources")
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(GRID_GAP))
                .max_h(px(GRID_MAX_HEIGHT))
                .overflow_y_scroll()
                .children(tiles)
                .into_any_element()
        };

    let quality_action = on_action.clone();
    let audio_action = on_action.clone();
    let live_action = on_action.clone();
    let cancel_action = on_action.clone();
    let viewport = window.viewport_size();
    let sidebar = paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .justify_between()
    .w(px(SIDEBAR_WIDTH))
    .min_w(px(SIDEBAR_MIN_WIDTH))
    .gap(theme_spacing(2.5))
    .p(theme_spacing(2.5))
    .rounded(px(PICKER_RADIUS))
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::BOLD)
                    .child(t("chat:voice.screenShare.streamSettings")),
            )
            .children(selected.map(|source| thumbnail(source.thumbnail.clone())))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(t("chat:voice.screenShare.streamQuality")),
                    )
                    .child(
                        Select::new(
                            "screen-share-quality",
                            SelectProps {
                                color: Color::Neutral.into(),
                                ..SelectProps::default()
                            },
                            SCREEN_SHARE_QUALITY_OPTIONS
                                .iter()
                                .map(|(value, _label)| SelectOption {
                                    value: (*value).into(),
                                    label: t(&format!("chat:voice.screenShare.quality.{value}"))
                                        .into(),
                                    variant: None,
                                    content: None,
                                })
                                .collect(),
                            Some(state.quality.clone().into()),
                        )
                        .on_change(move |value, _window, cx| {
                            quality_action(PickerAction::SetQuality(value.to_string()), cx)
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(2.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(theme_spacing(0.5))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t("chat:voice.screenShare.shareAudio")),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .child(t("chat:voice.screenShare.shareAudioDescription")),
                            ),
                    )
                    .child(
                        Switch::new(
                            "screen-share-audio",
                            SwitchProps {
                                checked: state.include_audio,
                                ..SwitchProps::default()
                            },
                        )
                        .on_change(move |checked, _window, cx| {
                            audio_action(PickerAction::SetIncludeAudio(checked), cx)
                        }),
                    ),
            ),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                Button::new(
                    "screen-share-go-live",
                    t("chat:voice.screenShare.goLive"),
                    ButtonProps {
                        color: ButtonColor::from(Color::Success),
                        disabled: state.selected.is_none(),
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, _window, cx| live_action(PickerAction::GoLive, cx)),
            )
            .child(
                Button::new(
                    "screen-share-cancel",
                    t("common:cancel"),
                    ButtonProps {
                        variant: Variant::Soft,
                        color: ButtonColor::from(Color::Neutral),
                        ..button::default_props()
                    },
                )
                .on_click(move |_event, _window, cx| cancel_action(PickerAction::Cancel, cx)),
            ),
    );

    let content = paper(
        PaperProps {
            elevation: paper::embossed(5, 1),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .gap(theme_spacing(3.0))
    .p(theme_spacing(3.0))
    .rounded(px(PICKER_RADIUS))
    .w(px(PICKER_WIDTH))
    .max_w(viewport.width * PICKER_MAX_WIDTH_FRACTION)
    .max_h(viewport.height * PICKER_MAX_HEIGHT_FRACTION)
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(theme_spacing(2.5))
            .child(
                div()
                    .typography(TypographyLevel::H5)
                    .font_weight(FontWeight::BOLD)
                    .child(t("chat:voice.screenShare.title")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.25))
                    .child(tab_button(
                        "screen-share-tab-screen",
                        t_count(
                            "chat:voice.screenShare.entireScreen",
                            screens.len() as i64,
                            &[],
                        ),
                        PickerTab::Screen,
                    ))
                    .child(tab_button(
                        "screen-share-tab-window",
                        t_count(
                            "chat:voice.screenShare.applicationWindow",
                            windows.len() as i64,
                            &[],
                        ),
                        PickerTab::Window,
                    )),
            )
            .child(body),
    )
    .child(sidebar);
    let close_action = on_action;
    Modal::new(
        "screen-share-picker",
        Rc::new(move |_window, cx| close_action(PickerAction::Cancel, cx)),
        content,
    )
}
