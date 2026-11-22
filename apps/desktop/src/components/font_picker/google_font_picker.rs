use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{
    AnyElement, App, CursorStyle, ElementId, Entity, FontWeight, PathPromptOptions, SharedString,
    Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::fonts::{
    DEFAULT_FONT_FAMILY, font_by_family, is_custom_font_ref, is_valid_web_font_family_name,
    provider_label, search_fonts,
};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, InputProps, StyledTypography};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha,
};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::stores::font_store;

const LIST_MAX_HEIGHT: f32 = 240.0;
const ROW_RADIUS: f32 = 8.0;
const PANEL_RADIUS: f32 = 10.0;
const NEUTRAL_SOFT_ALPHA: u8 = 10;
const PRIMARY_SOFT_ALPHA: u8 = 10;
const OUTLINED_BORDER_ALPHA: u8 = 30;

pub type FontChange = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;

#[derive(Default)]
struct GoogleFontPickerState {
    query: String,
    uploading: bool,
    custom_label: Option<String>,
}

#[derive(IntoElement)]
pub struct GoogleFontPicker {
    pub id: SharedString,
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub owner_id: Option<String>,
    pub value: Option<String>,
    pub allow_clear: bool,
    pub rest: RestClient,
    pub on_change: FontChange,
}

fn faded(text: impl Into<SharedString>, level: TypographyLevel, opacity: f32) -> gpui::Div {
    div().typography(level).opacity(opacity).child(text.into())
}

fn upload_font(
    picker: Entity<GoogleFontPickerState>,
    rest: RestClient,
    on_change: FontChange,
    cx: &mut App,
) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let fallback_label = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_owned();
        let request = cx.update(|cx| {
            picker.update(cx, |picker, cx| {
                picker.uploading = true;
                cx.notify();
            });
            Tokio::spawn_result(cx, async move { rest.upload_profile_font_path(path).await })
        });
        let result = request.await;
        cx.update(|cx| {
            picker.update(cx, |picker, cx| {
                picker.uploading = false;
                cx.notify();
            });
            match result {
                Ok(uploaded) => {
                    picker.update(cx, |picker, _cx| {
                        picker.custom_label = Some(uploaded.display_name.unwrap_or(fallback_label));
                    });
                    if let Some(window) = cx.active_window() {
                        let _ = window.update(cx, |_, window, cx| {
                            on_change(Some(uploaded.font_family.clone()), window, cx)
                        });
                    }
                    crate::components::toast::show_success(t("settings:fonts.uploadedSuccess"), cx);
                }
                Err(error) => {
                    let message = error.to_string();
                    crate::components::toast::show_error(
                        if message.is_empty() {
                            t("settings:fonts.uploadFailed").to_owned()
                        } else {
                            message
                        },
                        cx,
                    );
                }
            }
        });
    })
    .detach();
}

fn font_row(
    id: ElementId,
    selected: bool,
    content: Vec<AnyElement>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let neutral_soft = with_alpha(theme.colors.neutral, NEUTRAL_SOFT_ALPHA);
    let primary_soft = with_alpha(theme.colors.primary, PRIMARY_SOFT_ALPHA);
    div()
        .id(id)
        .flex()
        .flex_col()
        .px(theme_spacing(1.0))
        .py(theme_spacing(0.75))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .when(selected, |row| row.bg(primary_soft))
        .hover(move |style| style.bg(if selected { primary_soft } else { neutral_soft }))
        .on_click(move |_event, window, cx| on_click(window, cx))
        .children(content)
        .into_any_element()
}

fn google_font_picker_body(
    picker: &GoogleFontPicker,
    state: &Entity<GoogleFontPickerState>,
    preview_family: Option<SharedString>,
    cx: &App,
) -> AnyElement {
    let select = picker.on_change.clone();
    let theme = cx.theme();
    let snapshot = state.read(cx);
    let query = snapshot.query.clone();
    let uploading = snapshot.uploading;
    let custom_label = snapshot.custom_label.clone();
    let resolved_value = picker
        .value
        .clone()
        .unwrap_or_else(|| DEFAULT_FONT_FAMILY.to_owned());
    let filtered = search_fonts(&query);
    let selected_font = font_by_family(&resolved_value);
    let trimmed = query.trim().to_owned();
    let show_custom = !trimmed.is_empty()
        && selected_font.is_none()
        && is_valid_web_font_family_name(&trimmed)
        && !filtered
            .iter()
            .any(|font| font.family.to_lowercase() == trimmed.to_lowercase());
    let preview_label = if is_custom_font_ref(&resolved_value) {
        match custom_label {
            Some(name) => t_args("settings:fonts.uploadedNamed", &[("name", &name)]),
            None => t("settings:fonts.uploaded").to_owned(),
        }
    } else if let Some(font) = selected_font {
        format!("{} · {}", provider_label(font.provider), font.category)
    } else {
        resolved_value.clone()
    };
    let outlined_border = with_alpha(theme.colors.neutral, OUTLINED_BORDER_ALPHA);
    let neutral_soft = with_alpha(theme.colors.neutral, NEUTRAL_SOFT_ALPHA);
    let id = picker.id.clone();

    let mut rows: Vec<AnyElement> = Vec::new();
    if picker.allow_clear && trimmed.is_empty() {
        let select = select.clone();
        rows.push(font_row(
            SharedString::from(format!("{id}-default")).into(),
            resolved_value == DEFAULT_FONT_FAMILY,
            vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t_args(
                        "settings:fonts.defaultOption",
                        &[("family", &DEFAULT_FONT_FAMILY)],
                    ))
                    .into_any_element(),
            ],
            move |window, cx| select(Some(DEFAULT_FONT_FAMILY.to_owned()), window, cx),
            cx,
        ));
    }
    if show_custom {
        let select = select.clone();
        let family = trimmed.clone();
        rows.push(font_row(
            SharedString::from(format!("{id}-custom")).into(),
            resolved_value.to_lowercase() == trimmed.to_lowercase(),
            vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t_args("settings:fonts.useQuoted", &[("name", &trimmed)]))
                    .into_any_element(),
                faded(
                    t("settings:fonts.loadFromProvider"),
                    TypographyLevel::BodyXs,
                    0.55,
                )
                .into_any_element(),
            ],
            move |window, cx| select(Some(family.clone()), window, cx),
            cx,
        ));
    }
    if filtered.is_empty() && !show_custom {
        rows.push(
            faded(
                if trimmed.is_empty() {
                    t("settings:fonts.noFonts").to_owned()
                } else {
                    t_args("settings:fonts.noMatch", &[("query", &trimmed)])
                },
                TypographyLevel::BodyXs,
                0.65,
            )
            .px(theme_spacing(0.75))
            .py(theme_spacing(0.5))
            .into_any_element(),
        );
    } else {
        for font in filtered {
            let selected = font.family == resolved_value;
            let select = select.clone();
            rows.push(font_row(
                SharedString::from(format!("{id}-font-{}", font.id)).into(),
                selected,
                vec![
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(if selected {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .child(font.family),
                        )
                        .child(
                            faded(provider_label(font.provider), TypographyLevel::BodyXs, 0.55)
                                .flex_none(),
                        )
                        .into_any_element(),
                    faded(font.category, TypographyLevel::BodyXs, 0.5).into_any_element(),
                ],
                move |window, cx| select(Some(font.family.to_owned()), window, cx),
                cx,
            ));
        }
    }

    let query_state = state.clone();
    let clear_state = state.clone();
    let upload_state = state.clone();
    let upload_rest = picker.rest.clone();
    let upload_change = picker.on_change.clone();
    let reset_change = select.clone();
    let has_owner = picker.owner_id.is_some();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.35))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::SEMIBOLD)
                        .opacity(0.85)
                        .child(picker.label.clone()),
                )
                .children(picker.description.clone().map(|description| {
                    faded(description, TypographyLevel::BodyXs, 0.55)
                        .line_height(gpui::relative(1.4))
                })),
        )
        .child(
            ControlledInput::new(
                SharedString::from(format!("{id}-search")),
                ControlledInputKind::Single(InputProps::default()),
            )
            .value(query.clone())
            .placeholder(t("settings:fonts.searchPlaceholder"))
            .start_decorator(Icon::new(IconName::MagnifyingGlass))
            .when(!query.is_empty(), |input| {
                input.end_decorator(
                    div()
                        .id(SharedString::from(format!("{id}-search-clear")))
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |_event, _window, cx| {
                            clear_state.update(cx, |state, cx| {
                                state.query.clear();
                                cx.notify();
                            });
                        })
                        .child(Icon::new(IconName::X)),
                )
            })
            .on_change(move |value, _window, cx| {
                query_state.update(cx, |state, cx| {
                    state.query = value.to_string();
                    cx.notify();
                });
            }),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id}-list")))
                .flex()
                .flex_col()
                .gap(theme_spacing(0.35))
                .p(theme_spacing(0.75))
                .rounded(px(PANEL_RADIUS))
                .max_h(px(LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .border_1()
                .border_color(outlined_border)
                .children(rows),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(
                    Button::new(
                        SharedString::from(format!("{id}-upload")),
                        t("common:uploadCustomFont"),
                        ButtonProps {
                            variant: Variant::Outlined,
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(Size::Sm),
                            loading: uploading,
                            disabled: !has_owner,
                            ..ButtonProps::default()
                        },
                    )
                    .start_decorator(Icon::new(IconName::UploadSimple))
                    .on_click(move |_event, _window, cx| {
                        upload_font(
                            upload_state.clone(),
                            upload_rest.clone(),
                            upload_change.clone(),
                            cx,
                        );
                    }),
                )
                .child(
                    faded(
                        t("settings:fonts.uploadHint"),
                        TypographyLevel::BodyXs,
                        0.55,
                    )
                    .line_height(gpui::relative(1.4)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .p(theme_spacing(1.25))
                .rounded(px(PANEL_RADIUS))
                .border_1()
                .border_color(outlined_border)
                .bg(neutral_soft)
                .child(faded(
                    t("settings:fonts.preview"),
                    TypographyLevel::BodyXs,
                    0.6,
                ))
                .child(
                    div()
                        .typography(TypographyLevel::TitleMd)
                        .when_some(preview_family.clone(), |text, family| {
                            text.font_family(family)
                        })
                        .child(t("settings:fonts.pangram")),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .opacity(0.8)
                        .when_some(preview_family, |text, family| text.font_family(family))
                        .child(preview_label),
                ),
        )
        .when(
            picker.allow_clear
                && picker
                    .value
                    .as_deref()
                    .is_some_and(|value| value != DEFAULT_FONT_FAMILY),
            |content| {
                content.child(
                    div()
                        .id(SharedString::from(format!("{id}-reset")))
                        .typography(TypographyLevel::BodyXs)
                        .opacity(0.7)
                        .hover(|style| style.opacity(1.0))
                        .cursor_pointer()
                        .on_click(move |_event, window, cx| reset_change(None, window, cx))
                        .child(t("settings:fonts.resetToDefault")),
                )
            },
        )
        .into_any_element()
}

impl RenderOnce for GoogleFontPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, _cx| {
            GoogleFontPickerState::default()
        });
        let resolved_value = self
            .value
            .clone()
            .unwrap_or_else(|| DEFAULT_FONT_FAMILY.to_owned());
        font_store::ensure_font(
            Some(&resolved_value),
            self.owner_id.as_deref(),
            &self.rest,
            cx,
        );
        let preview_family =
            font_store::resolved_family(Some(&resolved_value), self.owner_id.as_deref(), cx);
        google_font_picker_body(&self, &state, preview_family, cx)
    }
}
