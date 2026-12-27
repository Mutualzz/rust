use gpui::{AnyElement, App, Entity, SharedString, div, prelude::*};
use mutualzz_client::profile::embed::{embed_kind_for_url, embed_kind_label_key, iframe_embed_url};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{ProfileBlock, ProfileBlockContent};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, InputProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorField, profile_inspector_field,
};

const IFRAME_KINDS: [&str; 4] = ["youtube", "spotify", "appleMusic", "soundcloud"];
const GRID_COLUMNS: usize = 2;
const GRID_GAP: f32 = 1.5;

fn set_embed(
    state: &Entity<ProfileEditorState>,
    cx: &mut App,
    change: impl FnOnce(&mut String, &mut Option<String>),
) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| {
            if let ProfileBlockContent::Embed { kind, url } = &mut block.content {
                change(kind, url);
            }
        });
    });
}

pub fn profile_embed_inspector(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    cx: &App,
) -> Option<AnyElement> {
    let ProfileBlockContent::Embed { kind, url } = &block.content else {
        return None;
    };
    let url = url.clone().unwrap_or_default();
    let show_mismatch = !url.trim().is_empty() && iframe_embed_url(kind, Some(&url)).is_none();
    let rows = IFRAME_KINDS.chunks(GRID_COLUMNS).map(|row| {
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(GRID_GAP))
            .children(row.iter().map(|option| {
                let option = *option;
                let selected = kind == option;
                let kind_state = state.clone();
                div().flex_1().min_w_0().child(
                    Button::new(
                        SharedString::from(format!("inspector-embed-kind-{option}")),
                        t(embed_kind_label_key(option)),
                        ButtonProps {
                            color: if selected {
                                Color::Primary.into()
                            } else {
                                Color::Neutral.into()
                            },
                            size: SizeValue::Size(Size::Sm),
                            full_width: true,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        set_embed(&kind_state, cx, |kind, _url| *kind = option.to_owned());
                    }),
                )
            }))
    });
    let url_state = state.clone();
    Some(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(profile_inspector_field(
                InspectorField::new(
                    "inspector-embed-kind",
                    t("settings:profile.inspector.embed.kind"),
                ),
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(GRID_GAP))
                        .children(rows)
                        .into_any_element(),
                ),
                cx,
            ))
            .child(profile_inspector_field(
                InspectorField::new(
                    "inspector-embed-url",
                    t("settings:profile.inspector.embed.url"),
                )
                .hint(t("settings:profile.inspector.embed.urlHint")),
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.75))
                        .child(
                            ControlledInput::new(
                                "inspector-embed-url-input",
                                ControlledInputKind::Single(InputProps {
                                    size: SizeValue::Size(Size::Sm),
                                    ..InputProps::default()
                                }),
                            )
                            .value(url.clone())
                            .placeholder("https://")
                            .on_change(move |next, _window, cx| {
                                let detected = embed_kind_for_url(next.trim());
                                set_embed(&url_state, cx, |kind, url| {
                                    *url = (!next.is_empty()).then(|| next.to_string());
                                    if let Some(detected) = detected {
                                        *kind = detected.to_owned();
                                    }
                                });
                            }),
                        )
                        .when(show_mismatch, |field| {
                            field.child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(cx.theme().colors.danger)
                                    .child(t_args(
                                        "settings:profile.inspector.embed.mismatch",
                                        &[("kind", &t(embed_kind_label_key(kind)))],
                                    )),
                            )
                        })
                        .into_any_element(),
                ),
                cx,
            ))
            .into_any_element(),
    )
}
