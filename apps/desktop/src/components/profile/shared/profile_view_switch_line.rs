use std::rc::Rc;

use gpui::{AnyElement, App, FocusHandle, SharedString, Window, div, prelude::*};
use mutualzz_i18n::t;
use mutualzz_protocol::Space;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::space::space_icon::space_icon;

const SPACE_ICON_SIZE: f32 = 14.0;

pub type ToggleView = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ProfileViewSwitchProps<'props> {
    pub id: SharedString,
    pub space: &'props Space,
    pub showing_space: bool,
    pub focus_handle: &'props FocusHandle,
    pub on_toggle: ToggleView,
}

pub fn profile_view_switch_line(
    props: ProfileViewSwitchProps,
    rest: &mutualzz_client::RestClient,
    cx: &App,
) -> AnyElement {
    let ProfileViewSwitchProps {
        id,
        space,
        showing_space,
        focus_handle,
        on_toggle,
    } = props;
    let muted = cx.theme().typography.colors.muted;
    let accent = cx.theme().typography.colors.accent;
    let label = if showing_space {
        t("settings:profile.spaceProfile.title")
    } else {
        t("settings:profile.spaceProfile.mainProfile")
    };
    let action = if showing_space {
        t("settings:profile.spaceProfile.showMain")
    } else {
        t("settings:profile.spaceProfile.showSpace")
    };
    let click_toggle = on_toggle.clone();
    let key_toggle = on_toggle;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.5))
        .min_w_0()
        .when(showing_space, |line| {
            line.child(space_icon(
                format!("{id}-space-icon"),
                &space.name,
                rest.space_icon_url(space),
                false,
                SPACE_ICON_SIZE,
                cx,
            ))
        })
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(label),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child("\u{b7}"),
        )
        .child(
            div()
                .id(id)
                .role(gpui::accesskit::Role::Button)
                .aria_label(action.clone())
                .track_focus(focus_handle)
                .typography(TypographyLevel::BodyXs)
                .text_color(accent)
                .cursor_pointer()
                .hover(|link| link.underline())
                .on_click(move |_event, window, cx| click_toggle(window, cx))
                .on_key_down(move |event, window, cx| {
                    if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        return;
                    }
                    cx.stop_propagation();
                    key_toggle(window, cx);
                })
                .child(action),
        )
        .into_any_element()
}
