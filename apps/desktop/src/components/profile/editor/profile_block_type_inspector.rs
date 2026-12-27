use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_client::datetime_local::from_datetime_local;
use mutualzz_client::profile::link::{
    format_profile_url_label, resolve_profile_url, should_auto_update_link_label,
};
use mutualzz_protocol::{ProfileBlock, ProfileBlockContent, ProfileLinkItem};
use mutualzz_ui::{
    Button, ButtonProps, DateTimeInputState, Input, InputProps, Select, SelectOption, SelectProps,
    Slider, SliderProps, SliderValueLabelDisplay, StyledTypography, Switch, SwitchProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorField, inspector_field_label, profile_inspector_field,
};
use crate::components::profile::editor::profile_markdown_field::{
    MarkdownFieldProps, profile_markdown_field,
};

const HINT_OPACITY: f32 = 0.55;
const DETECTED_OPACITY: f32 = 0.6;
const MAX_LINKS: usize = 8;
const COUNTDOWN_TITLE_MAX: usize = 80;
const QUOTE_MAX_LENGTH: usize = 1000;

fn update_content(
    state: &Entity<ProfileEditorState>,
    cx: &mut App,
    change: impl FnOnce(&mut ProfileBlockContent),
) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| change(&mut block.content));
    });
}

fn field_hint(text: &str) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .opacity(HINT_OPACITY)
        .child(text.to_owned())
        .into_any_element()
}

fn column(gap: f32, children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(gap))
        .children(children)
        .into_any_element()
}

fn select(
    id: &'static str,
    options: &[(&'static str, &str)],
    value: &str,
    on_change: impl Fn(&str, &mut App) + 'static,
) -> AnyElement {
    Select::new(
        id,
        SelectProps {
            size: SizeValue::Size(Size::Sm),
            ..SelectProps::default()
        },
        options
            .iter()
            .map(|(value, label)| SelectOption {
                value: (*value).into(),
                label: (*label).to_owned().into(),
                variant: None,
                content: None,
            })
            .collect(),
        Some(SharedString::from(value.to_owned())),
    )
    .on_change(move |value, _window, cx| on_change(&value, cx))
    .into_any_element()
}

fn count_slider(
    id: &'static str,
    value: u32,
    on_change: impl Fn(u32, &mut App) + 'static,
) -> AnyElement {
    Slider::new(
        id,
        SliderProps {
            min: 1.0,
            max: 12.0,
            step: 1.0,
            value_label_display: SliderValueLabelDisplay::Auto,
            ..SliderProps::default()
        },
        value as f32,
    )
    .on_change(move |value, _window, cx| on_change(value.round() as u32, cx))
    .into_any_element()
}

fn single_input(id: SharedString, value: String, placeholder: &str) -> ControlledInput {
    ControlledInput::new(id, ControlledInputKind::Single(InputProps::default()))
        .value(value)
        .placeholder(placeholder)
}

fn small_input(id: &'static str, value: String, placeholder: &str) -> ControlledInput {
    ControlledInput::new(
        id,
        ControlledInputKind::Single(InputProps {
            size: SizeValue::Size(Size::Sm),
            ..InputProps::default()
        }),
    )
    .value(value)
    .placeholder(placeholder)
}

const DATETIME_LOCAL_FORMAT: &str = "%Y-%m-%dT%H:%M";

#[derive(IntoElement)]
struct CountdownDateInput {
    target_at: String,
    editor: Entity<ProfileEditorState>,
}

impl RenderOnce for CountdownDateInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let picker =
            window.use_keyed_state("inspector-countdown-date-picker", cx, |_window, cx| {
                DateTimeInputState::new("inspector-countdown-date-input", cx)
            });
        let target = chrono::DateTime::parse_from_rfc3339(&self.target_at)
            .ok()
            .map(|date| date.with_timezone(&chrono::Local).naive_local());
        let editing = picker.read(cx).is_editing(window);
        let editor = self.editor;
        picker.update(cx, |picker, cx| {
            let shown = picker
                .value()
                .map(|value| value.format(DATETIME_LOCAL_FORMAT).to_string());
            let wanted = target.map(|value| value.format(DATETIME_LOCAL_FORMAT).to_string());
            if !editing && shown != wanted {
                picker.set_value(target, cx);
            }
            picker.set_on_change(Some(Rc::new(move |value, cx| {
                let Some(next) = value.and_then(|value| {
                    from_datetime_local(&value.format(DATETIME_LOCAL_FORMAT).to_string())
                }) else {
                    return;
                };
                update_content(&editor, cx, |content| {
                    if let ProfileBlockContent::Countdown { target_at, .. } = content {
                        *target_at = next;
                    }
                });
            })));
        });
        Input::date_time(
            "inspector-countdown-date",
            &picker,
            InputProps {
                size: SizeValue::Size(Size::Sm),
                ..InputProps::default()
            },
        )
    }
}

fn links_inspector(
    state: &Entity<ProfileEditorState>,
    stored_links: &[ProfileLinkItem],
) -> AnyElement {
    let links: Vec<ProfileLinkItem> = if stored_links.is_empty() {
        vec![ProfileLinkItem {
            label: String::new(),
            url: String::new(),
        }]
    } else {
        stored_links.to_vec()
    };
    let set_links =
        |state: &Entity<ProfileEditorState>, next: Vec<ProfileLinkItem>, cx: &mut App| {
            update_content(state, cx, |content| {
                if let ProfileBlockContent::Links { links } = content {
                    *links = next;
                }
            });
        };
    let mut children = vec![inspector_field_label(t("settings:profile.blocks.links"))];
    for (index, link) in links.iter().enumerate() {
        let resolved = resolve_profile_url(&link.url);
        let label_state = state.clone();
        let label_links = links.clone();
        let url_state = state.clone();
        let url_links = links.clone();
        let delete_state = state.clone();
        let delete_links = links.clone();
        children.push(column(
            0.75,
            vec![
                single_input(
                    SharedString::from(format!("inspector-link-label-{index}")),
                    link.label.clone(),
                    &t("settings:profile.inspector.linkLabel"),
                )
                .on_change(move |label, _window, cx| {
                    let mut next = label_links.clone();
                    next[index].label = label.to_string();
                    set_links(&label_state, next, cx);
                })
                .into_any_element(),
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(0.75))
                    .child(
                        div().flex_1().min_w_0().child(
                            single_input(
                                SharedString::from(format!("inspector-link-url-{index}")),
                                link.url.clone(),
                                &t("settings:profile.editor.urlPlaceholder"),
                            )
                            .on_change(move |url, _window, cx| {
                                let detected = resolve_profile_url(&url);
                                let mut next = url_links.clone();
                                let previous_url = next[index].url.clone();
                                if let Some(detected) = detected.filter(|_| {
                                    should_auto_update_link_label(
                                        &next[index].label,
                                        Some(&previous_url),
                                    )
                                }) {
                                    next[index].label = format_profile_url_label(&detected);
                                }
                                next[index].url = url.to_string();
                                set_links(&url_state, next, cx);
                            }),
                        ),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("inspector-link-delete-{index}")),
                            "",
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Danger.into(),
                                ..ButtonProps::default()
                            },
                        )
                        .content(Icon::new(IconName::Trash))
                        .on_click(move |_event, _window, cx| {
                            let mut next: Vec<ProfileLinkItem> = delete_links
                                .iter()
                                .enumerate()
                                .filter(|(link_index, _)| *link_index != index)
                                .map(|(_, link)| link.clone())
                                .collect();
                            if next.is_empty() {
                                next.push(ProfileLinkItem {
                                    label: String::new(),
                                    url: String::new(),
                                });
                            }
                            set_links(&delete_state, next, cx);
                        }),
                    )
                    .into_any_element(),
            ]
            .into_iter()
            .chain(resolved.map(|resolved| {
                div()
                    .typography(TypographyLevel::BodyXs)
                    .opacity(DETECTED_OPACITY)
                    .child(t_args(
                        "settings:profile.inspector.detected",
                        &[("label", &(format_profile_url_label(&resolved)))],
                    ))
                    .into_any_element()
            }))
            .collect(),
        ));
    }
    if links.len() < MAX_LINKS {
        let add_state = state.clone();
        let add_links = links.clone();
        children.push(
            Button::new(
                "inspector-link-add",
                t("settings:profile.blocks.addLink"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    ..ButtonProps::default()
                },
            )
            .start_decorator(Icon::new(IconName::Plus))
            .on_click(move |_event, _window, cx| {
                let mut next = add_links.clone();
                next.push(ProfileLinkItem {
                    label: t("settings:profile.blocks.newLink").to_owned(),
                    url: "https://example.com".to_owned(),
                });
                set_links(&add_state, next, cx);
            })
            .into_any_element(),
        );
    }
    column(1.0, children)
}

pub fn profile_block_type_inspector(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    rest: &RestClient,
    cx: &App,
) -> Option<AnyElement> {
    let state = state.clone();
    match &block.content {
        ProfileBlockContent::Links { links } => Some(links_inspector(&state, links)),
        ProfileBlockContent::Activity {
            show_custom_status,
            show_playing,
            show_listening,
        } => {
            let status_state = state.clone();
            let playing_state = state.clone();
            let listening_state = state.clone();
            Some(column(
                1.0,
                vec![
                    inspector_field_label(t("settings:profile.blocks.activity")),
                    field_hint(&t("settings:profile.inspector.activityHint")),
                    select(
                        "inspector-activity-status",
                        &[
                            ("show", &t("settings:profile.blocks.showCustomStatus")),
                            ("hide", &t("settings:profile.blocks.hideCustomStatus")),
                        ],
                        if *show_custom_status == Some(false) {
                            "hide"
                        } else {
                            "show"
                        },
                        move |value, cx| {
                            let show = value != "hide";
                            update_content(&status_state, cx, |content| {
                                if let ProfileBlockContent::Activity {
                                    show_custom_status, ..
                                } = content
                                {
                                    *show_custom_status = Some(show);
                                }
                            });
                        },
                    ),
                    Switch::new(
                        "inspector-activity-playing",
                        SwitchProps {
                            checked: *show_playing != Some(false),
                            ..SwitchProps::default()
                        },
                    )
                    .label(t("settings:profile.inspector.activityTypes.playing"))
                    .on_change(move |checked, _window, cx| {
                        update_content(&playing_state, cx, |content| {
                            if let ProfileBlockContent::Activity { show_playing, .. } = content {
                                *show_playing = (!checked).then_some(false);
                            }
                        });
                    })
                    .into_any_element(),
                    Switch::new(
                        "inspector-activity-listening",
                        SwitchProps {
                            checked: *show_listening != Some(false),
                            ..SwitchProps::default()
                        },
                    )
                    .label(t("settings:profile.inspector.activityTypes.listening"))
                    .on_change(move |checked, _window, cx| {
                        update_content(&listening_state, cx, |content| {
                            if let ProfileBlockContent::Activity { show_listening, .. } = content {
                                *show_listening = (!checked).then_some(false);
                            }
                        });
                    })
                    .into_any_element(),
                ],
            ))
        }
        ProfileBlockContent::Roles { max_roles } => Some(column(
            1.0,
            vec![
                inspector_field_label(t("settings:profile.inspector.maxRoles")),
                count_slider(
                    "inspector-max-roles",
                    max_roles.unwrap_or(6),
                    move |value, cx| {
                        update_content(&state, cx, |content| {
                            if let ProfileBlockContent::Roles { max_roles } = content {
                                *max_roles = Some(value);
                            }
                        });
                    },
                ),
                field_hint(&t("settings:profile.inspector.rolesHint")),
            ],
        )),
        ProfileBlockContent::Connections {} => Some(column(
            1.0,
            vec![
                inspector_field_label(t("settings:profile.blocks.connections")),
                field_hint(&t("settings:profile.inspector.connectionsHint")),
            ],
        )),
        ProfileBlockContent::Mutual { mode, max_items } => {
            let mode_state = state.clone();
            Some(column(
                1.0,
                vec![
                    inspector_field_label(t("settings:profile.inspector.mutualCardType")),
                    select(
                        "inspector-mutual-mode",
                        &[
                            ("spaces", &t("settings:profile.blocks.mutualSpaces")),
                            ("friends", &t("settings:profile.blocks.friendsStatus")),
                        ],
                        mode,
                        move |value, cx| {
                            let next = value.to_owned();
                            update_content(&mode_state, cx, |content| {
                                if let ProfileBlockContent::Mutual { mode, .. } = content {
                                    *mode = next;
                                }
                            });
                        },
                    ),
                    inspector_field_label(t("settings:profile.inspector.maxItems")),
                    count_slider(
                        "inspector-max-items",
                        max_items.unwrap_or(6),
                        move |value, cx| {
                            update_content(&state, cx, |content| {
                                if let ProfileBlockContent::Mutual { max_items, .. } = content {
                                    *max_items = Some(value);
                                }
                            });
                        },
                    ),
                ],
            ))
        }
        ProfileBlockContent::NowPlaying { hide_when_idle } => Some(profile_inspector_field(
            InspectorField::new(
                "inspector-now-playing-idle",
                t("settings:profile.inspector.nowPlayingHideWhenIdle"),
            )
            .hint(t("settings:profile.inspector.nowPlayingHint"))
            .value(
                Switch::new(
                    "inspector-now-playing-idle-switch",
                    SwitchProps {
                        size: SizeValue::Size(Size::Sm),
                        checked: *hide_when_idle == Some(true),
                        ..SwitchProps::default()
                    },
                )
                .on_change(move |checked, _window, cx| {
                    update_content(&state, cx, |content| {
                        if let ProfileBlockContent::NowPlaying { hide_when_idle } = content {
                            *hide_when_idle = checked.then_some(true);
                        }
                    });
                }),
            ),
            None,
            cx,
        )),
        ProfileBlockContent::Countdown { target_at, title } => {
            let title_state = state.clone();
            Some(column(
                2.0,
                vec![
                    profile_inspector_field(
                        InspectorField::new(
                            "inspector-countdown-title",
                            t("settings:profile.inspector.countdown.title"),
                        ),
                        Some(
                            small_input(
                                "inspector-countdown-title-input",
                                title.clone().unwrap_or_default(),
                                &t("settings:profile.blocks.countdown"),
                            )
                            .on_change(move |value, _window, cx| {
                                if value.encode_utf16().count() > COUNTDOWN_TITLE_MAX {
                                    return;
                                }
                                update_content(&title_state, cx, |content| {
                                    if let ProfileBlockContent::Countdown { title, .. } = content {
                                        *title = (!value.is_empty()).then(|| value.to_string());
                                    }
                                });
                            })
                            .into_any_element(),
                        ),
                        cx,
                    ),
                    profile_inspector_field(
                        InspectorField::new(
                            "inspector-countdown-date",
                            t("settings:profile.inspector.countdown.date"),
                        )
                        .hint(t("settings:profile.inspector.countdown.dateHint")),
                        Some(
                            CountdownDateInput {
                                target_at: target_at.clone(),
                                editor: state,
                            }
                            .into_any_element(),
                        ),
                        cx,
                    ),
                ],
            ))
        }
        ProfileBlockContent::Divider { style } => Some(column(
            1.0,
            vec![
                inspector_field_label(t("settings:profile.inspector.dividerStyle")),
                select(
                    "inspector-divider-style",
                    &[
                        ("line", &t("settings:profile.blocks.dividerLine")),
                        ("dotted", &t("settings:profile.blocks.dividerDotted")),
                        ("space", &t("settings:profile.blocks.dividerSpacer")),
                    ],
                    style.as_deref().unwrap_or("line"),
                    move |value, cx| {
                        let next = value.to_owned();
                        update_content(&state, cx, |content| {
                            if let ProfileBlockContent::Divider { style } = content {
                                *style = Some(next);
                            }
                        });
                    },
                ),
            ],
        )),
        ProfileBlockContent::Quote {
            content,
            variant,
            attribution,
        } => {
            let content_state = state.clone();
            let variant_state = state.clone();
            Some(column(
                1.0,
                vec![
                    inspector_field_label(t("settings:profile.blocks.quote")),
                    profile_markdown_field(
                        MarkdownFieldProps {
                            id: "inspector-quote-content".into(),
                            value: content.clone(),
                            placeholder: t("settings:profile.widgets.defaults.quoteContent").into(),
                            max_length: Some(QUOTE_MAX_LENGTH),
                            focus_request: None,
                            min_height: 25.0,
                        },
                        rest,
                        move |next, _window, cx| {
                            update_content(&content_state, cx, |content| {
                                if let ProfileBlockContent::Quote { content, .. } = content {
                                    *content = next;
                                }
                            });
                        },
                    ),
                    inspector_field_label(t("settings:profile.inspector.style")),
                    select(
                        "inspector-quote-variant",
                        &[
                            ("default", &t("settings:profile.blocks.quoteDefault")),
                            ("accent", &t("settings:profile.blocks.quoteAccent")),
                            ("warning", &t("settings:profile.blocks.quoteWarning")),
                        ],
                        variant.as_deref().unwrap_or("default"),
                        move |value, cx| {
                            let next = value.to_owned();
                            update_content(&variant_state, cx, |content| {
                                if let ProfileBlockContent::Quote { variant, .. } = content {
                                    *variant = Some(next);
                                }
                            });
                        },
                    ),
                    inspector_field_label(t("settings:profile.inspector.attribution")),
                    single_input(
                        "inspector-quote-attribution".into(),
                        attribution.clone().unwrap_or_default(),
                        &t("settings:profile.inspector.attributionPlaceholder"),
                    )
                    .on_change(move |value, _window, cx| {
                        update_content(&state, cx, |content| {
                            if let ProfileBlockContent::Quote { attribution, .. } = content {
                                *attribution = (!value.is_empty()).then(|| value.to_string());
                            }
                        });
                    })
                    .into_any_element(),
                ],
            ))
        }
        _ => None,
    }
}
