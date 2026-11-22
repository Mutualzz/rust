use gpui::{AnyElement, App, Entity, SharedString, div, prelude::*};
use gpui_phosphor::{Icon, IconName};
use mutualzz_i18n::t;
use mutualzz_ui::StyledTypography;
use mutualzz_ui::{Button, ButtonProps, IconButton, IconButtonProps, PaperProps, PaperVariant};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::profile::editor::profile_block_context_menu::{
    ALIGNMENT_OPTIONS, DISTRIBUTION_OPTIONS,
};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;

const PANEL_RADIUS: f32 = 10.0;
const HINT_OPACITY: f32 = 0.6;
const MIN_DISTRIBUTE_COUNT: usize = 3;

pub struct MultiSelectProps {
    pub selected_count: usize,
    pub can_group: bool,
    pub can_ungroup: bool,
    pub style_section: AnyElement,
}

fn arrange_button(
    id: SharedString,
    label: &str,
    icon: IconName,
    disabled: bool,
    on_click: impl Fn(&mut App) + 'static,
    cx: &App,
) -> AnyElement {
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        crate::components::tooltip::props(t(label)),
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Plain,
                disabled,
                ..icon_button::default_props(cx)
            },
        )
        .on_click(move |_event, _window, cx| on_click(cx)),
    )
    .into_any_element()
}

fn hint(text: &str, line_height: Option<f32>) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .opacity(HINT_OPACITY)
        .when_some(line_height, |hint, line_height| {
            hint.line_height(gpui::relative(line_height))
        })
        .child(text.to_owned())
        .into_any_element()
}

pub fn profile_multi_select_panel(
    state: &Entity<ProfileEditorState>,
    props: MultiSelectProps,
    cx: &App,
) -> AnyElement {
    let MultiSelectProps {
        selected_count,
        can_group,
        can_ungroup,
        style_section,
    } = props;
    let can_distribute = selected_count >= MIN_DISTRIBUTE_COUNT;
    let group_state = state.clone();
    let ungroup_state = state.clone();
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .gap(theme_spacing(1.25))
    .p(theme_spacing(1.5))
    .rounded(gpui::px(PANEL_RADIUS))
    .child(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(0.5))
            .children(ALIGNMENT_OPTIONS.iter().map(|(alignment, icon, label)| {
                let alignment = *alignment;
                let align_state = state.clone();
                arrange_button(
                    SharedString::from(format!("inspector-align-{label}")),
                    label,
                    *icon,
                    false,
                    move |cx| {
                        align_state.update(cx, |state, cx| state.align_selection(alignment, cx));
                    },
                    cx,
                )
            })),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(0.5))
            .children(
                DISTRIBUTION_OPTIONS
                    .iter()
                    .map(|(distribution, icon, label)| {
                        let distribution = *distribution;
                        let distribute_state = state.clone();
                        arrange_button(
                            SharedString::from(format!("inspector-distribute-{label}")),
                            label,
                            *icon,
                            !can_distribute,
                            move |cx| {
                                distribute_state.update(cx, |state, cx| {
                                    state.distribute_selection(distribution, cx)
                                });
                            },
                            cx,
                        )
                    }),
            ),
    )
    .when(!can_distribute, |panel| {
        panel.child(hint(
            &t("settings:profile.inspector.arrange.distributeHint"),
            None,
        ))
    })
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(0.5))
                    .child(
                        Button::new(
                            "inspector-group",
                            t("settings:profile.blocks.group"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Neutral.into(),
                                disabled: !can_group,
                                ..ButtonProps::default()
                            },
                        )
                        .start_decorator(Icon::new(IconName::BoundingBox))
                        .on_click(move |_event, _window, cx| {
                            group_state.update(cx, |state, cx| state.group_selection(cx));
                        }),
                    )
                    .child(
                        Button::new(
                            "inspector-ungroup",
                            t("settings:profile.blocks.ungroup"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Neutral.into(),
                                disabled: !can_ungroup,
                                ..ButtonProps::default()
                            },
                        )
                        .start_decorator(Icon::new(IconName::SelectionSlash))
                        .on_click(move |_event, _window, cx| {
                            ungroup_state.update(cx, |state, cx| state.ungroup_selection(cx));
                        }),
                    ),
            )
            .child(hint(&t("settings:profile.blocks.groupHint"), Some(1.4))),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .pt(theme_spacing(0.5))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(t("settings:profile.inspector.blockStyle.title")),
            )
            .child(hint(
                &t("settings:profile.inspector.blockStyle.multipleHint"),
                Some(1.4),
            ))
            .child(style_section),
    )
    .into_any_element()
}
