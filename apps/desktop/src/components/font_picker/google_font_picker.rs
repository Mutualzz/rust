use mutualzz_i18n::{t, t_args};
use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    AnyElement, App, CursorStyle, Entity, FontWeight, Hsla, PathPromptOptions, SharedString,
    Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::fonts::library::{ApiFont, format_custom_font_id_ref};
use mutualzz_client::fonts::{
    DEFAULT_FONT_FAMILY, font_by_family, is_custom_font_ref, is_valid_web_font_family_name,
    parse_custom_font_id, provider_label, search_fonts,
};
use mutualzz_ui::{
    ActiveTheme, DividerProps, IconButton, IconButtonProps, InputProps, StyledTypography,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing, with_alpha};

use super::custom_font_row::{CustomFontRow, CustomFontRowAction, FontRowHandler, custom_font_row};
use super::font_modals;
use super::use_fonts::{
    FONTS_QUERY_PREFIX, custom_font_name, ensure_my_fonts, my_fonts, run_font_action,
};
use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::list_section::list_section_header;
use crate::components::{icon_button, tooltip};
use crate::stores::{font_store, query_client};

const LIST_MAX_HEIGHT: f32 = 320.0;
const ROW_RADIUS: f32 = 8.0;
const PANEL_RADIUS: f32 = 10.0;
const NEUTRAL_SOFT_ALPHA: u8 = 10;
const PRIMARY_SOFT_ALPHA: u8 = 10;
const OUTLINED_BORDER_ALPHA: u8 = 30;
const DIVIDER_OPACITY: f32 = 0.5;
const DIVIDER_MARGIN: f32 = 8.0;
const UPLOAD_TOOLTIP_MAX_WIDTH: f32 = 260.0;
const PREVIEW_LABEL_MAX_WIDTH: f32 = 0.45;

pub type FontChange = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;

#[derive(Default)]
struct GoogleFontPickerState {
    query: String,
    uploading: bool,
    closed_sections: HashSet<&'static str>,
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

struct RowColors {
    selected: Hsla,
    hover: Hsla,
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
        let request = cx.update(|cx| {
            picker.update(cx, |picker, cx| {
                picker.uploading = true;
                cx.notify();
            });
            Tokio::spawn_result(cx, async move { rest.upload_font_path(path).await })
        });
        let result = request.await;
        cx.update(|cx| {
            picker.update(cx, |picker, cx| {
                picker.uploading = false;
                cx.notify();
            });
            match result {
                Ok(font) => {
                    query_client::invalidate(&[FONTS_QUERY_PREFIX], cx);
                    if let Some(window) = cx.active_window() {
                        let _ = window.update(cx, |_, window, cx| {
                            on_change(Some(format_custom_font_id_ref(&font.id)), window, cx)
                        });
                    }
                    crate::components::toast::show_success(t("settings:fonts.uploadedSuccess"), cx);
                }
                Err(error) => {
                    let message = error.to_string();
                    crate::components::toast::show_error(
                        if message.is_empty() {
                            t("settings:fonts.uploadFailed")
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

fn option_row(
    id: SharedString,
    selected: bool,
    colors: &RowColors,
    content: Vec<AnyElement>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover = colors.hover;
    div()
        .id(id)
        .px(theme_spacing(1.25))
        .py(theme_spacing(1.0))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .when(selected, |row| row.bg(colors.selected))
        .hover(move |style| style.bg(hover))
        .on_click(move |_event, window, cx| on_click(window, cx))
        .children(content)
        .into_any_element()
}

fn own_font_actions(font: &ApiFont, rest: &RestClient) -> Vec<CustomFontRowAction> {
    let mut actions = Vec::new();
    let active = font.is_active();
    if active && font.can_publish() {
        let publish_font = font.clone();
        let publish_rest = rest.clone();
        actions.push(CustomFontRowAction {
            key: "publish",
            label: t("settings:fonts.publishAction").into(),
            icon: IconName::Globe,
            icon_weight: Weight::Fill,
            danger: false,
            disabled: false,
            always_visible: true,
            on_click: Rc::new(move |_window, cx| {
                font_modals::open_publish(publish_font.clone(), publish_rest.clone(), cx);
            }),
        });
    } else if font.is_public() {
        let font_id = font.id.clone();
        let unpublish_rest = rest.clone();
        actions.push(CustomFontRowAction {
            key: "unpublish",
            label: t("settings:fonts.unpublish").into(),
            icon: IconName::GlobeX,
            icon_weight: Weight::Fill,
            danger: false,
            disabled: false,
            always_visible: true,
            on_click: Rc::new(move |_window, cx| {
                let rest = unpublish_rest.clone();
                let font_id = font_id.clone();
                run_font_action(
                    async move { rest.unpublish_font(&font_id).await },
                    None,
                    |_succeeded, _cx| {},
                    cx,
                );
            }),
        });
    } else if active && font.restricted {
        actions.push(CustomFontRowAction {
            key: "restricted",
            label: t("settings:fonts.restricted").into(),
            icon: IconName::Globe,
            icon_weight: Weight::Fill,
            danger: false,
            disabled: true,
            always_visible: false,
            on_click: Rc::new(|_window, _cx| {}),
        });
    }
    let delete_font = font.clone();
    let delete_rest = rest.clone();
    actions.push(CustomFontRowAction {
        key: "delete",
        label: t("settings:fonts.delete").into(),
        icon: IconName::Trash,
        icon_weight: Weight::Fill,
        danger: true,
        disabled: false,
        always_visible: true,
        on_click: Rc::new(move |_window, cx| {
            font_modals::open_delete(delete_font.clone(), delete_rest.clone(), cx);
        }),
    });
    actions
}

fn saved_font_actions(font: &ApiFont, rest: &RestClient) -> Vec<CustomFontRowAction> {
    let font_id = font.id.clone();
    let unsave_rest = rest.clone();
    vec![CustomFontRowAction {
        key: "unsave",
        label: t("settings:fonts.unsave").into(),
        icon: IconName::BookmarkSimple,
        icon_weight: Weight::Fill,
        danger: false,
        disabled: false,
        always_visible: false,
        on_click: Rc::new(move |_window, cx| {
            let rest = unsave_rest.clone();
            let font_id = font_id.clone();
            run_font_action(
                async move { rest.unsave_font(&font_id).await },
                None,
                |_succeeded, _cx| {},
                cx,
            );
        }),
    }]
}

struct PickerSection {
    key: &'static str,
    name: String,
    rows: Vec<AnyElement>,
}

fn render_section(
    picker_id: &SharedString,
    section: PickerSection,
    with_divider: bool,
    state: &Entity<GoogleFontPickerState>,
    cx: &App,
) -> AnyElement {
    let open = !state.read(cx).closed_sections.contains(section.key);
    let toggle_state = state.clone();
    let key = section.key;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .when(with_divider, |content| {
            content.child(
                mutualzz_ui::divider(DividerProps::default(), cx)
                    .opacity(DIVIDER_OPACITY)
                    .my(px(DIVIDER_MARGIN)),
            )
        })
        .child(
            div()
                .px(theme_spacing(1.25))
                .when(!with_divider, |header| header.pt(theme_spacing(1.0)))
                .child(list_section_header(
                    format!("{picker_id}-section-{key}"),
                    section.name,
                    open,
                    move |_window, cx| {
                        toggle_state.update(cx, |state, cx| {
                            if !state.closed_sections.remove(key) {
                                state.closed_sections.insert(key);
                            }
                            cx.notify();
                        });
                    },
                )),
        )
        .when(open, |content| content.children(section.rows))
        .into_any_element()
}

fn upload_tooltip_content() -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.25))
        .max_w(px(UPLOAD_TOOLTIP_MAX_WIDTH))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("common:uploadCustomFont")),
        )
        .child(faded(
            t("settings:fonts.uploadHint"),
            TypographyLevel::BodyXs,
            0.75,
        ))
        .into_any_element()
}

fn google_font_picker_body(
    picker: &GoogleFontPicker,
    state: &Entity<GoogleFontPickerState>,
    preview_family: Option<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let select = picker.on_change.clone();
    let snapshot = state.read(cx);
    let query = snapshot.query.clone();
    let uploading = snapshot.uploading;
    let resolved_value = picker
        .value
        .clone()
        .unwrap_or_else(|| DEFAULT_FONT_FAMILY.to_owned());
    let filtered = search_fonts(&query);
    let selected_font = font_by_family(&resolved_value);
    let trimmed = query.trim().to_owned();
    let lower_query = trimmed.to_lowercase();
    let show_custom = !trimmed.is_empty()
        && selected_font.is_none()
        && is_valid_web_font_family_name(&trimmed)
        && !filtered
            .iter()
            .any(|font| font.family.to_lowercase() == lower_query);
    let preview_label = if parse_custom_font_id(&resolved_value).is_some() {
        match custom_font_name(Some(&resolved_value), cx) {
            Some(name) => t_args("settings:fonts.uploadedNamed", &[("name", &name)]),
            None => t("settings:fonts.uploaded"),
        }
    } else if is_custom_font_ref(&resolved_value) {
        t("settings:fonts.uploaded")
    } else if let Some(font) = selected_font {
        format!("{} · {}", provider_label(font.provider), font.category)
    } else {
        resolved_value.clone()
    };
    let theme_colors = &cx.theme().colors;
    let outlined_border = with_alpha(theme_colors.neutral, OUTLINED_BORDER_ALPHA);
    let colors = RowColors {
        selected: with_alpha(theme_colors.primary, PRIMARY_SOFT_ALPHA),
        hover: with_alpha(theme_colors.neutral, NEUTRAL_SOFT_ALPHA),
    };
    let id = picker.id.clone();
    let rest = picker.rest.clone();

    let mut rows: Vec<AnyElement> = Vec::new();
    if picker.allow_clear && trimmed.is_empty() {
        let select = select.clone();
        rows.push(option_row(
            SharedString::from(format!("{id}-default")),
            resolved_value == DEFAULT_FONT_FAMILY,
            &colors,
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
            move |window, cx| select(None, window, cx),
        ));
    }
    if show_custom {
        let select = select.clone();
        let family = trimmed.clone();
        rows.push(option_row(
            SharedString::from(format!("{id}-custom")),
            resolved_value.to_lowercase() == lower_query,
            &colors,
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
        ));
    }

    let custom_row = |font: &ApiFont,
                      detail: Option<String>,
                      actions: Vec<CustomFontRowAction>,
                      title_note: Option<String>,
                      window: &mut Window,
                      cx: &mut App| {
        let font_ref = format_custom_font_id_ref(&font.id);
        let select = select.clone();
        let select_ref = font_ref.clone();
        let selectable = font.is_active();
        custom_font_row(
            CustomFontRow {
                id: SharedString::from(format!("{id}-own-{}", font.id)).into(),
                title: font.display_name.clone().into(),
                title_font_family: None,
                title_note: title_note.map(Into::into),
                detail: detail.map(Into::into),
                selected: resolved_value == font_ref,
                selected_background: colors.selected,
                hover_background: colors.hover,
                actions,
                on_select: selectable.then(|| -> FontRowHandler {
                    Rc::new(move |window, cx| select(Some(select_ref.clone()), window, cx))
                }),
            },
            window,
            cx,
        )
    };

    let mut custom_sections: Vec<PickerSection> = Vec::new();
    if let Some(fonts) = my_fonts(cx).cloned() {
        let own_rows: Vec<AnyElement> = fonts
            .fonts
            .iter()
            .filter(|font| font.matches(&lower_query))
            .map(|font| {
                custom_row(
                    font,
                    None,
                    own_font_actions(font, &rest),
                    Some(if !font.is_active() {
                        t("settings:fonts.removed")
                    } else if font.is_public() {
                        t("settings:fonts.public")
                    } else {
                        t("settings:fonts.private")
                    }),
                    window,
                    cx,
                )
            })
            .collect();
        if !own_rows.is_empty() {
            custom_sections.push(PickerSection {
                key: "own",
                name: t("settings:fonts.sections.own"),
                rows: own_rows,
            });
        }
        let saved_rows: Vec<AnyElement> = fonts
            .saved
            .iter()
            .filter(|font| font.matches(&lower_query))
            .map(|font| {
                custom_row(
                    font,
                    Some(t("settings:fonts.savedLabel")),
                    saved_font_actions(font, &rest),
                    None,
                    window,
                    cx,
                )
            })
            .collect();
        if !saved_rows.is_empty() {
            custom_sections.push(PickerSection {
                key: "saved",
                name: t("settings:fonts.sections.saved"),
                rows: saved_rows,
            });
        }
    }

    let catalog_rows: Vec<AnyElement> = if filtered.is_empty() && !show_custom {
        vec![
            faded(
                if trimmed.is_empty() {
                    t("settings:fonts.noFonts")
                } else {
                    t_args("settings:fonts.noMatch", &[("query", &trimmed)])
                },
                TypographyLevel::BodyXs,
                0.65,
            )
            .px(theme_spacing(0.75))
            .py(theme_spacing(0.5))
            .into_any_element(),
        ]
    } else {
        filtered
            .into_iter()
            .map(|font| {
                let select = select.clone();
                custom_font_row(
                    CustomFontRow {
                        id: SharedString::from(format!("{id}-font-{}", font.id)).into(),
                        title: font.family.into(),
                        title_font_family: None,
                        title_note: None,
                        detail: Some(provider_label(font.provider).into()),
                        selected: font.family == resolved_value,
                        selected_background: colors.selected,
                        hover_background: colors.hover,
                        actions: Vec::new(),
                        on_select: Some(Rc::new(move |window, cx| {
                            select(Some(font.family.to_owned()), window, cx)
                        })),
                    },
                    window,
                    cx,
                )
            })
            .collect()
    };

    let has_custom_sections = !custom_sections.is_empty();
    for (index, section) in custom_sections.into_iter().enumerate() {
        rows.push(render_section(&id, section, index > 0, state, cx));
    }
    if has_custom_sections {
        rows.push(render_section(
            &id,
            PickerSection {
                key: "catalog",
                name: t("settings:fonts.sections.catalog"),
                rows: catalog_rows,
            },
            true,
            state,
            cx,
        ));
    } else {
        rows.extend(catalog_rows);
    }

    let query_state = state.clone();
    let clear_state = state.clone();
    let upload_state = state.clone();
    let upload_rest = picker.rest.clone();
    let upload_change = picker.on_change.clone();
    let browse_rest = picker.rest.clone();
    let has_owner = picker.owner_id.is_some();
    let upload_button = mutualzz_ui::Tooltip::new(
        SharedString::from(format!("{id}-upload-tooltip")),
        tooltip::props(t("common:uploadCustomFont")),
    )
    .content(upload_tooltip_content())
    .child(
        IconButton::new(
            SharedString::from(format!("{id}-upload")),
            Icon::new(IconName::UploadSimple),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                loading: uploading,
                disabled: !has_owner,
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(t("common:uploadCustomFont"))
        .on_click(move |_event, _window, cx| {
            upload_font(
                upload_state.clone(),
                upload_rest.clone(),
                upload_change.clone(),
                cx,
            );
        }),
    );
    let browse_button = mutualzz_ui::Tooltip::new(
        SharedString::from(format!("{id}-browse-tooltip")),
        tooltip::props(t("settings:fonts.browse")),
    )
    .child(
        IconButton::new(
            SharedString::from(format!("{id}-browse")),
            Icon::new(IconName::Compass).weight(Weight::Fill),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(t("settings:fonts.browse"))
        .on_click(move |_event, _window, cx| font_modals::open_browse(browse_rest.clone(), cx)),
    );
    let end_decorator = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.5))
        .when(!query.is_empty(), |decorators| {
            decorators.child(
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
        .child(upload_button)
        .child(browse_button);

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .min_w_0()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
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
            .end_decorator(end_decorator)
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
                .gap(theme_spacing(0.5))
                .p(theme_spacing(1.0))
                .rounded(px(PANEL_RADIUS))
                .max_h(px(LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .overflow_x_hidden()
                .border_1()
                .border_color(outlined_border)
                .children(rows),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap(theme_spacing(1.0))
                .px(theme_spacing(1.25))
                .py(theme_spacing(1.0))
                .rounded(px(PANEL_RADIUS))
                .border_1()
                .border_color(outlined_border)
                .bg(colors.hover)
                .child(
                    div()
                        .typography(TypographyLevel::TitleSm)
                        .when_some(preview_family, |text, family| text.font_family(family))
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(t("settings:fonts.pangram")),
                )
                .child(
                    faded(preview_label, TypographyLevel::BodyXs, 0.6)
                        .flex_none()
                        .max_w(gpui::relative(PREVIEW_LABEL_MAX_WIDTH))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap(),
                ),
        )
        .into_any_element()
}

impl RenderOnce for GoogleFontPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, _cx| {
            GoogleFontPickerState::default()
        });
        ensure_my_fonts(&self.rest, cx);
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
        google_font_picker_body(&self, &state, preview_family, window, cx)
    }
}
