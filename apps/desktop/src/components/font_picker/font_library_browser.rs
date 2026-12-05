use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, Context, SharedString, Task, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::library::{ApiFont, LibrarySort, format_custom_font_id_ref};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, InputProps, StyledTypography};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha,
};

use super::custom_font_row::{CustomFontRow, CustomFontRowAction, custom_font_row};
use super::font_modals;
use super::use_fonts::{
    ensure_library_pages, ensure_my_fonts, library_pages, my_fonts, run_font_action,
};
use crate::components::button;
use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::stores::{client_state_store, font_store};

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(400);
const HOVER_ALPHA: u8 = 10;
const BROWSER_ID: &str = "font-library";

pub struct FontLibraryBrowser {
    rest: RestClient,
    search: SharedString,
    query: String,
    sort: LibrarySort,
    page_count: usize,
    _debounce: Task<()>,
}

impl FontLibraryBrowser {
    pub fn new(rest: RestClient) -> Self {
        Self {
            rest,
            search: SharedString::default(),
            query: String::new(),
            sort: LibrarySort::default(),
            page_count: 1,
            _debounce: Task::ready(()),
        }
    }

    fn search_changed(&mut self, value: SharedString, cx: &mut Context<Self>) {
        self.search = value.clone();
        cx.notify();
        self._debounce = cx.spawn(async move |browser, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let _ = browser.update(cx, |browser, cx| {
                let query = value.trim().to_owned();
                if browser.query != query {
                    browser.query = query;
                    browser.page_count = 1;
                    cx.notify();
                }
            });
        });
    }

    fn set_sort(&mut self, sort: LibrarySort, cx: &mut Context<Self>) {
        if self.sort != sort {
            self.sort = sort;
            self.page_count = 1;
            cx.notify();
        }
    }
}

fn library_font_row(
    font: &ApiFont,
    saved: bool,
    own: bool,
    hover_background: gpui::Hsla,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let font_ref = format_custom_font_id_ref(&font.id);
    font_store::ensure_font(Some(&font_ref), None, rest, cx);
    let title_font_family = font_store::resolved_family(Some(&font_ref), None, cx);
    let mut detail_parts: Vec<String> = Vec::new();
    if let Some(owner) = &font.owner {
        detail_parts.push(owner.display_name().to_owned());
    }
    detail_parts.push(t_args(
        "settings:fonts.uses",
        &[("count", &font.use_count.to_string())],
    ));
    if font.license_kind.is_known() {
        detail_parts.push(t(font.license_kind.label_key()));
    }
    let mut actions = Vec::new();
    if !own {
        let font_id = font.id.clone();
        let save_rest = rest.clone();
        actions.push(CustomFontRowAction {
            key: "save",
            label: if saved {
                t("settings:fonts.unsave")
            } else {
                t("settings:fonts.save")
            }
            .into(),
            icon: IconName::BookmarkSimple,
            icon_weight: if saved { Weight::Fill } else { Weight::Regular },
            danger: false,
            disabled: false,
            always_visible: true,
            on_click: Rc::new(move |_window, cx| {
                let rest = save_rest.clone();
                let font_id = font_id.clone();
                run_font_action(
                    async move {
                        if saved {
                            rest.unsave_font(&font_id).await
                        } else {
                            rest.save_font(&font_id).await
                        }
                    },
                    None,
                    |_succeeded, _cx| {},
                    cx,
                );
            }),
        });
    }
    let report_id = font.id.clone();
    let report_label = font.display_name.clone();
    let report_rest = rest.clone();
    actions.push(CustomFontRowAction {
        key: "report",
        label: t("common:report.action").into(),
        icon: IconName::Flag,
        icon_weight: Weight::Fill,
        danger: false,
        disabled: false,
        always_visible: false,
        on_click: Rc::new(move |_window, cx| {
            font_modals::open_report(
                "font",
                report_id.clone(),
                report_label.clone(),
                report_rest.clone(),
                cx,
            );
        }),
    });
    custom_font_row(
        CustomFontRow {
            id: SharedString::from(format!("{BROWSER_ID}-font-{}", font.id)).into(),
            title: font.display_name.clone().into(),
            title_font_family,
            title_note: None,
            detail: Some(detail_parts.join(" · ").into()),
            selected: false,
            selected_background: hover_background,
            hover_background,
            actions,
            on_select: None,
        },
        window,
        cx,
    )
}

impl Render for FontLibraryBrowser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rest = self.rest.clone();
        ensure_my_fonts(&rest, cx);
        ensure_library_pages(&rest, &self.query, self.sort, self.page_count, cx);
        let hover_background = with_alpha(cx.theme().colors.neutral, HOVER_ALPHA);
        let muted = cx.theme().typography.colors.muted;
        let account_id = client_state_store::get(cx).and_then(|state| {
            state
                .read(cx)
                .current_user
                .as_ref()
                .map(|user| user.id.clone())
        });
        let saved_ids: Vec<String> = my_fonts(cx)
            .map(|fonts| fonts.saved.iter().map(|font| font.id.clone()).collect())
            .unwrap_or_default();
        let pages = library_pages(&self.query, self.sort, self.page_count, cx);
        let fonts: Vec<ApiFont> = pages
            .pages
            .iter()
            .flat_map(|page| page.fonts.iter().cloned())
            .collect();
        let is_loading = pages.is_loading;
        let has_next_page = pages.has_next_page();
        let is_fetching_next_page = pages.is_fetching_next_page;

        let rows: Vec<AnyElement> = fonts
            .iter()
            .map(|font| {
                library_font_row(
                    font,
                    saved_ids.contains(&font.id),
                    account_id.as_deref() == Some(font.owner_id.as_str()),
                    hover_background,
                    &rest,
                    window,
                    cx,
                )
            })
            .collect();

        let browser = cx.weak_entity();
        let search = ControlledInput::new(
            SharedString::from(format!("{BROWSER_ID}-search")),
            ControlledInputKind::Single(InputProps {
                size: SizeValue::Size(Size::Sm),
                full_width: true,
                ..InputProps::default()
            }),
        )
        .value(self.search.clone())
        .placeholder(t("settings:fonts.searchCommunity"))
        .start_decorator(Icon::new(IconName::MagnifyingGlass))
        .on_change(move |value, _window, cx| {
            let _ = browser.update(cx, |browser, cx| browser.search_changed(value, cx));
        });

        let sort_buttons = LibrarySort::ALL.map(|option| {
            let browser = cx.weak_entity();
            Button::new(
                SharedString::from(format!("{BROWSER_ID}-sort-{}", option.value())),
                t(option.label_key()),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: if option == self.sort {
                        Variant::Soft
                    } else {
                        Variant::Plain
                    },
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                let _ = browser.update(cx, |browser, cx| browser.set_sort(option, cx));
            })
        });

        let load_more = has_next_page.then(|| {
            let browser = cx.weak_entity();
            Button::new(
                SharedString::from(format!("{BROWSER_ID}-load-more")),
                t("settings:themeCreator.library.loadMore"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    loading: is_fetching_next_page,
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                let _ = browser.update(cx, |browser, cx| {
                    browser.page_count += 1;
                    cx.notify();
                });
            })
        });

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .min_w_0()
            .overflow_x_hidden()
            .child(search)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(0.5))
                    .children(sort_buttons),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .children(rows),
            )
            .when(!is_loading && fonts.is_empty(), |content| {
                content.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("settings:fonts.noFonts")),
                )
            })
            .children(load_more)
    }
}
