use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, Context, CursorStyle, FontWeight, Hsla, ObjectFit, SharedString,
    Window, div, img, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::{DefaultAvatarVersion, RestClient};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, IconButton, IconButtonProps,
    InputColor, InputColorProps, Modal, ModalCloseHandler, PaperProps, PaperVariant, Radio,
    RadioProps, StyledTypography, paper as ui_paper, radio_group,
};
use mutualzz_ui_core::{
    Breakpoint, Color, ColorValue, Responsive, Size, SizeValue, ThemeKind, TypographyLevel,
    breakpoint_for_width, dynamic_elevation, is_light, parse_css_color, random_hex_color,
    theme_spacing,
};

use crate::components::icon_button;
use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};

const DEFAULT_AVATAR_TYPES: [u8; 6] = [0, 1, 2, 3, 4, 5];
const AVATAR_SIZE: f32 = 128.0;
const AVATAR_CDN_SIZE: u32 = 128;
const MODAL_ELEVATION: u8 = 4;
const MODAL_RADIUS: f32 = 40.0;
const MODAL_MAX_WIDTH: f32 = 600.0;
const MODAL_MIN_HEIGHT: f32 = 300.0;
const MODAL_HEIGHT: f32 = 560.0;
const AREA_PADDING_X: f32 = 80.0;
const BAR_GAP: f32 = 16.0;
const RING_WIDTH: f32 = 2.0;
const DEFAULT_SWATCH_ELEVATION: u8 = 10;
const MIN_WIDTH: Responsive<f32> = Responsive {
    xs: 0.0,
    sm: Some(340.0),
    md: Some(420.0),
    lg: Some(500.0),
    xl: None,
};
const AREA_PADDING_Y: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(64.0),
    md: Some(72.0),
    lg: None,
    xl: None,
};
const BAR_PADDING_X: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(32.0),
    md: Some(64.0),
    lg: None,
    xl: None,
};
const BAR_PADDING_BOTTOM: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(32.0),
    md: None,
    lg: None,
    xl: None,
};
const EXTRA_SMALL_MIN_WIDTH_FRACTION: f32 = 0.9;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AvatarPage {
    Default,
    Previous,
}

#[derive(Clone, PartialEq, Eq)]
enum AvatarChoice {
    Default(u8),
    Previous(String),
}

pub type PreviousAvatarRemoved = Rc<dyn Fn(String, &mut App)>;

pub struct AvatarsProps {
    pub rest: RestClient,
    pub account: User,
    pub on_close: Option<ModalCloseHandler>,
    pub on_saved: FormDone,
    pub on_previous_removed: PreviousAvatarRemoved,
}

pub struct AvatarsState {
    page: AvatarPage,
    custom_color: Option<String>,
    selected: Option<AvatarChoice>,
    selected_color: Option<String>,
    focused: Option<String>,
    pending: bool,
    deleting: bool,
}

impl AvatarsState {
    fn busy(&self) -> bool {
        self.pending || self.deleting
    }

    fn select(&mut self, choice: AvatarChoice, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.selected_color = match choice {
            AvatarChoice::Default(_) => self.custom_color.clone(),
            AvatarChoice::Previous(_) => None,
        };
        self.selected = Some(choice);
        cx.notify();
    }

    fn change_page(&mut self, page: AvatarPage, cx: &mut Context<Self>) {
        self.selected = None;
        self.selected_color = None;
        self.page = page;
        cx.notify();
    }

    fn set_custom_color(&mut self, color: Option<String>, cx: &mut Context<Self>) {
        self.custom_color = color.clone();
        self.selected_color = color;
        cx.notify();
    }

    fn save(&mut self, rest: RestClient, on_saved: FormDone, cx: &mut Context<Self>) {
        let Some(choice) = self.selected.clone() else {
            return;
        };
        let patch = match choice {
            AvatarChoice::Default(avatar_type) => serde_json::json!({
                "defaultAvatar": { "type": avatar_type, "color": self.selected_color },
                "avatar": null,
            }),
            AvatarChoice::Previous(hash) => serde_json::json!({ "avatar": hash }),
        };
        self.pending = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move { rest.update_me(patch).await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.pending = false;
                if result.is_ok() {
                    on_saved(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete_previous(
        &mut self,
        hash: String,
        rest: RestClient,
        on_removed: PreviousAvatarRemoved,
        cx: &mut Context<Self>,
    ) {
        self.deleting = true;
        cx.notify();
        let request =
            Tokio::spawn_result(cx, async move { rest.delete_previous_avatar(&hash).await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.deleting = false;
                if let Ok(removed) = result {
                    on_removed(removed, cx);
                    state.selected = None;
                    state.selected_color = None;
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn selection_ring(color: Hsla) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(RING_WIDTH),
        inset: false,
    }]
}

fn avatar_image(url: String) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .size(px(AVATAR_SIZE))
        .rounded_full()
        .overflow_hidden()
        .child(
            img(url)
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover),
        )
}

pub fn avatars(props: AvatarsProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("avatars-modal-state", cx, |_window, _cx| AvatarsState {
        page: AvatarPage::Default,
        custom_color: None,
        selected: None,
        selected_color: None,
        focused: None,
        pending: false,
        deleting: false,
    });
    let theme = cx.theme().clone();
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let embedded = props.on_close.is_none();
    let snapshot = state.read(cx);
    let page = snapshot.page;
    let custom_color = snapshot.custom_color.clone();
    let selected = snapshot.selected.clone();
    let focused = snapshot.focused.clone();
    let busy = snapshot.busy();
    let choice_cursor = if snapshot.pending {
        CursorStyle::OperationNotAllowed
    } else {
        CursorStyle::PointingHand
    };
    let ring_color = if theme.kind == ThemeKind::Dark {
        theme.colors.common.white
    } else {
        theme.colors.common.black
    };
    let custom_hsla = custom_color.as_deref().and_then(parse_css_color);
    let version = match custom_hsla {
        Some(color) if is_light(color) => DefaultAvatarVersion::Dark,
        Some(_) => DefaultAvatarVersion::Light,
        None if theme.kind == ThemeKind::Light => DefaultAvatarVersion::Dark,
        None => DefaultAvatarVersion::Light,
    };
    let swatch = custom_hsla.unwrap_or_else(|| {
        dynamic_elevation(theme.colors.surface.solid(), DEFAULT_SWATCH_ELEVATION)
    });

    let page_content = match page {
        AvatarPage::Default => {
            let swatches = DEFAULT_AVATAR_TYPES.iter().map(|avatar_type| {
                let avatar_type = *avatar_type;
                let is_selected = selected == Some(AvatarChoice::Default(avatar_type));
                let select_state = state.clone();
                ui_paper(
                    PaperProps {
                        variant: PaperVariant::Solid,
                        color: ColorValue::Custom(swatch),
                        ..PaperProps::default()
                    },
                    cx,
                )
                .id(SharedString::from(format!("default-avatar-{avatar_type}")))
                .transition_properties(
                    &[gpui::TransitionProperty::Background],
                    mutualzz_ui::QUICK_TRANSITION,
                    gpui::css_ease,
                )
                .rounded_full()
                .when(is_selected, |swatch| {
                    swatch.shadow(selection_ring(ring_color))
                })
                .cursor(choice_cursor)
                .on_click(move |_event, _window, cx| {
                    select_state.update(cx, |state, cx| {
                        state.select(AvatarChoice::Default(avatar_type), cx)
                    });
                })
                .child(avatar_image(props.rest.default_avatar_url(
                    avatar_type,
                    version,
                    AVATAR_CDN_SIZE,
                )))
            });
            let toggle_state = state.clone();
            let color_state = state.clone();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(theme_spacing(2.5))
                        .items_center()
                        .justify_center()
                        .children(swatches),
                )
                .child(
                    Checkbox::new(
                        "avatars-custom-color",
                        CheckboxProps {
                            checked: custom_color.is_some(),
                            ..CheckboxProps::default()
                        },
                    )
                    .label(t("settings:profile.avatar.presets.customColor"))
                    .on_change(move |_checked, _window, cx| {
                        toggle_state.update(cx, |state, cx| {
                            let next = match state.custom_color {
                                Some(_) => None,
                                None => Some(random_hex_color()),
                            };
                            state.set_custom_color(next, cx);
                        });
                    }),
                )
                .children(custom_color.clone().map(|color| {
                    InputColor::new("avatars-color", color, InputColorProps::default()).on_change(
                        move |value, _window, cx| {
                            color_state.update(cx, |state, cx| {
                                state.set_custom_color(Some(value.to_string()), cx)
                            });
                        },
                    )
                }))
                .into_any_element()
        }
        AvatarPage::Previous => {
            let previous = props.account.previous_avatars.clone().unwrap_or_default();
            if previous.is_empty() {
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.5))
                    .items_center()
                    .child(
                        div()
                            .typography(TypographyLevel::H6)
                            .font_weight(FontWeight::BOLD)
                            .child(t("settings:profile.avatar.presets.noPreviousFound")),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .child(t("settings:profile.avatar.presets.previousAutoSaveHint")),
                    )
                    .into_any_element()
            } else {
                let items = previous.into_iter().map(|hash| {
                    let is_selected = selected == Some(AvatarChoice::Previous(hash.clone()));
                    let show_delete = is_selected || focused.as_deref() == Some(hash.as_str());
                    let hover_state = state.clone();
                    let hover_hash = hash.clone();
                    let select_state = state.clone();
                    let select_hash = hash.clone();
                    let delete_state = state.clone();
                    let delete_hash = hash.clone();
                    let delete_rest = props.rest.clone();
                    let on_removed = props.on_previous_removed.clone();
                    div()
                        .id(SharedString::from(format!("previous-avatar-{hash}")))
                        .relative()
                        .on_hover(move |hovered, _window, cx| {
                            let hovered = *hovered;
                            let hash = hover_hash.clone();
                            hover_state.update(cx, |state, cx| {
                                state.focused = hovered.then_some(hash);
                                cx.notify();
                            });
                        })
                        .child(
                            avatar_image(props.rest.previous_avatar_url(&props.account.id, &hash))
                                .id(SharedString::from(format!("previous-avatar-image-{hash}")))
                                .when(is_selected, |avatar| {
                                    avatar.shadow(selection_ring(ring_color))
                                })
                                .cursor(choice_cursor)
                                .on_click(move |_event, _window, cx| {
                                    let hash = select_hash.clone();
                                    select_state.update(cx, |state, cx| {
                                        state.select(AvatarChoice::Previous(hash), cx)
                                    });
                                }),
                        )
                        .when(show_delete, |item| {
                            item.child(
                                div().absolute().top_0().right_0().child(
                                    IconButton::new(
                                        SharedString::from(format!("delete-previous-{hash}")),
                                        Icon::new(IconName::Trash).weight(Weight::Fill),
                                        IconButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            color: mutualzz_ui::ButtonColor::from(Color::Danger),
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .on_click(
                                        move |_event, _window, cx| {
                                            let hash = delete_hash.clone();
                                            let rest = delete_rest.clone();
                                            let on_removed = on_removed.clone();
                                            delete_state.update(cx, |state, cx| {
                                                state.delete_previous(hash, rest, on_removed, cx)
                                            });
                                        },
                                    ),
                                ),
                            )
                        })
                });
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(2.5))
                    .justify_center()
                    .items_center()
                    .children(items)
                    .into_any_element()
            }
        }
    };

    let radio = |id: &'static str, label: &str, target: AvatarPage| {
        let page_state = state.clone();
        Radio::new(
            id,
            RadioProps {
                checked: page == target,
                disabled: busy,
                ..RadioProps::default()
            },
        )
        .label(label)
        .on_select(move |_window, cx| {
            page_state.update(cx, |state, cx| state.change_page(target, cx));
        })
        .into_any_element()
    };
    let save_state = state.clone();
    let save_rest = props.rest.clone();
    let on_saved = props.on_saved.clone();
    let cancel = props.on_close.clone();
    let bar = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(BAR_GAP))
        .when(embedded, |bar| {
            bar.pb(theme_spacing(1.5)).px(theme_spacing(2.0))
        })
        .when(!embedded, |bar| {
            bar.pb(px(BAR_PADDING_BOTTOM.resolve(breakpoint)))
                .px(px(BAR_PADDING_X.resolve(breakpoint)))
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap(theme_spacing(1.75))
                .child(radio_group(
                    true,
                    busy,
                    vec![
                        radio(
                            "avatars-page-default",
                            &t("settings:profile.avatar.presets.default"),
                            AvatarPage::Default,
                        ),
                        radio(
                            "avatars-page-previous",
                            &t("settings:profile.avatar.presets.previous"),
                            AvatarPage::Previous,
                        ),
                    ],
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(2.5))
                .when(selected.is_some(), |buttons| {
                    buttons.child(
                        Button::new(
                            "avatars-save",
                            t("common:save"),
                            ButtonProps {
                                color: Color::Success.into(),
                                disabled: busy,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            let rest = save_rest.clone();
                            let on_saved = on_saved.clone();
                            save_state.update(cx, |state, cx| state.save(rest, on_saved, cx));
                        }),
                    )
                })
                .when_some(cancel, |buttons, cancel| {
                    buttons.child(
                        Button::new(
                            "avatars-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Danger.into(),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| cancel(window, cx)),
                    )
                }),
        );

    let viewport_width = f32::from(window.viewport_size().width);
    let min_width = if breakpoint == Breakpoint::Xs {
        viewport_width * EXTRA_SMALL_MIN_WIDTH_FRACTION
    } else {
        MIN_WIDTH.resolve(breakpoint)
    };
    let area = div()
        .id("avatars-area")
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .h_full()
        .min_h_0()
        .overflow_y_scroll()
        .items_center()
        .justify_center()
        .when(embedded, |area| {
            area.flex_1().px(theme_spacing(2.0)).py(theme_spacing(2.0))
        })
        .when(!embedded, |area| {
            area.px(px(AREA_PADDING_X))
                .py(px(AREA_PADDING_Y.resolve(breakpoint)))
        })
        .child(page_content);
    let Some(on_close) = props.on_close else {
        return div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(area)
            .child(bar)
            .into_any_element();
    };
    Modal::new(
        "avatars",
        on_close,
        paper(
            PaperProps {
                elevation: MODAL_ELEVATION,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_center()
        .items_center()
        .min_w(px(min_width))
        .max_w(px(MODAL_MAX_WIDTH))
        .min_h(px(MODAL_MIN_HEIGHT))
        .h(px(MODAL_HEIGHT))
        .rounded(px(MODAL_RADIUS))
        .child(area)
        .child(bar),
    )
    .into_any_element()
}
