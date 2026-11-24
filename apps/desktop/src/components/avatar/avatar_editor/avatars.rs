use mutualzz_i18n::t;

use gpui::{AnyElement, App, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{
    Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, Radio, RadioProps, radio_group,
};
use mutualzz_ui_core::{Breakpoint, Color, Responsive, breakpoint_for_width, theme_spacing};

use crate::components::avatar::avatar_editor::avatar_default_color_controls::avatar_default_color_controls;
use crate::components::avatar::avatar_editor::avatar_default_grid::avatar_default_grid;
use crate::components::avatar::avatar_editor::avatar_previous_grid::avatar_previous_grid;
use crate::components::avatar::use_default_avatar::use_default_avatar;
use crate::components::avatar::use_previous_avatar::{PreviousAvatarRemoved, use_previous_avatar};
use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};

const MODAL_ELEVATION: u8 = 4;
const MODAL_RADIUS: f32 = 40.0;
const MODAL_MAX_WIDTH: f32 = 600.0;
const MODAL_MIN_HEIGHT: f32 = 300.0;
const MODAL_HEIGHT: f32 = 560.0;
const AREA_PADDING_X: f32 = 80.0;
const BAR_GAP: f32 = 16.0;
const EXTRA_SMALL_MIN_WIDTH_FRACTION: f32 = 0.9;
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum AvatarsPage {
    Default,
    Previous,
}

pub struct AvatarsProps {
    pub rest: RestClient,
    pub account: User,
    pub on_close: ModalCloseHandler,
    pub on_saved: FormDone,
    pub on_previous_removed: PreviousAvatarRemoved,
}

pub fn avatars(props: AvatarsProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let defaults = use_default_avatar("avatars-modal-defaults", window, cx);
    let previous = use_previous_avatar("avatars-modal-previous", window, cx);
    let page_state = window.use_keyed_state("avatars-modal-page", cx, |_window, _cx| {
        AvatarsPage::Default
    });
    let page = *page_state.read(cx);
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let (default_selected, default_saving) = {
        let snapshot = defaults.read(cx);
        (snapshot.selected_type.is_some(), snapshot.saving)
    };
    let (previous_selected, previous_saving, deleting) = {
        let snapshot = previous.read(cx);
        (
            snapshot.selected.is_some(),
            snapshot.saving,
            snapshot.deleting,
        )
    };
    let busy = default_saving || previous_saving || deleting;
    let show_save = match page {
        AvatarsPage::Default => default_selected,
        AvatarsPage::Previous => previous_selected,
    };

    let page_content = match page {
        AvatarsPage::Default => div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .items_center()
            .justify_center()
            .child(avatar_default_grid(&defaults, &props.rest, cx))
            .child(avatar_default_color_controls(&defaults, false, cx))
            .into_any_element(),
        AvatarsPage::Previous => avatar_previous_grid(
            &previous,
            &props.account,
            &props.rest,
            &props.on_previous_removed,
            cx,
        ),
    };

    let radio = |id: &'static str, label: String, target: AvatarsPage| {
        let page_state = page_state.clone();
        let defaults = defaults.clone();
        let previous = previous.clone();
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
            defaults.update(cx, |state, cx| state.clear_selection(cx));
            previous.update(cx, |state, cx| state.clear_selection(cx));
            page_state.update(cx, |page, cx| {
                *page = target;
                cx.notify();
            });
        })
        .into_any_element()
    };
    let save_defaults = defaults.clone();
    let save_previous = previous.clone();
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
        .pb(px(BAR_PADDING_BOTTOM.resolve(breakpoint)))
        .px(px(BAR_PADDING_X.resolve(breakpoint)))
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
                            t("settings:profile.avatar.presets.default"),
                            AvatarsPage::Default,
                        ),
                        radio(
                            "avatars-page-previous",
                            t("settings:profile.avatar.presets.previous"),
                            AvatarsPage::Previous,
                        ),
                    ],
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(2.5))
                .when(show_save, |buttons| {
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
                            match page {
                                AvatarsPage::Default => save_defaults
                                    .update(cx, |state, cx| state.save(rest, on_saved, cx)),
                                AvatarsPage::Previous => save_previous
                                    .update(cx, |state, cx| state.save(rest, on_saved, cx)),
                            }
                        }),
                    )
                })
                .child(
                    Button::new(
                        "avatars-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Danger.into(),
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                ),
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
        .px(px(AREA_PADDING_X))
        .py(px(AREA_PADDING_Y.resolve(breakpoint)))
        .child(page_content);
    Modal::new(
        "avatars",
        props.on_close,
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
