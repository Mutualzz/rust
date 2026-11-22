mod pages;
mod theme_creator_sidebar_left;
mod theme_creator_sidebar_right;

use gpui::{AnyElement, Context, Entity, EventEmitter, Subscription, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::theme_creator::{ThemeCreatorCategory, ThemeCreatorPage};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    IconButton, IconButtonProps, InputState, InputStateEvent, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    OverlaySurfaceRole, PaperVariant, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing,
};

use crate::components::icon_button;
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};
use crate::stores::theme_creator_store;

const MODAL_WIDTH_FRACTION: f32 = 0.65;
const MODAL_HEIGHT_FRACTION: f32 = 0.725;
const MODAL_RADIUS: f32 = 24.0;
const HEADER_SPACING: f32 = 40.0;
const HEADER_CLOSE_MARGIN: f32 = 8.0;
const RIGHT_SIDEBAR_WIDTH: f32 = 250.0;

pub enum ThemeCreatorEvent {
    Close,
    SelectUserTheme(String),
    StartPreview,
}

pub struct ThemeCreatorModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    name_input: Entity<InputState>,
    description_input: Entity<InputState>,
    saving: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ThemeCreatorEvent> for ThemeCreatorModal {}

impl ThemeCreatorModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        cx: &mut Context<Self>,
    ) -> Self {
        let name_input = cx.new(InputState::new);
        let description_input = cx.new(InputState::new);
        let subscriptions = vec![
            cx.subscribe(
                &name_input,
                |_modal, input, _event: &InputStateEvent, cx| {
                    let name = input.read(cx).text().to_owned();
                    theme_creator_store::update(cx, |state| {
                        state.update_values(|values| values.name = name)
                    });
                },
            ),
            cx.subscribe(
                &description_input,
                |_modal, input, _event: &InputStateEvent, cx| {
                    let description = input.read(cx).text().to_owned();
                    theme_creator_store::update(cx, |state| {
                        state.update_values(|values| values.description = Some(description))
                    });
                },
            ),
        ];
        Self {
            rest,
            client_state,
            name_input,
            description_input,
            saving: false,
            _subscriptions: subscriptions,
        }
    }

    fn account_id(&self, cx: &gpui::App) -> Option<String> {
        self.client_state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone())
    }

    fn sync_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = &theme_creator_store::read(cx).values;
        let name = values.name.clone();
        let description = values.description.clone().unwrap_or_default();
        for (input, value) in [
            (self.name_input.clone(), name),
            (self.description_input.clone(), description),
        ] {
            let differs = input.read(cx).text() != value;
            if differs && !input.read(cx).is_focused(window) {
                input.update(cx, |input, cx| input.set_content(value, window, cx));
            }
        }
    }

    fn header(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = theme_creator_store::read(cx);
        let page = t(state.current_page.label_key());
        let title = match state.current_category {
            ThemeCreatorCategory::General => t_args(
                "settings:themeCreator.headers.pageGeneral",
                &[("page", &page)],
            ),
            ThemeCreatorCategory::Colors => t_args(
                "settings:themeCreator.headers.pageColors",
                &[
                    ("page", &page),
                    ("category", &t(state.current_category.label_key())),
                ],
            ),
        };
        let values = &state.values;
        let summary = t_args(
            "settings:themeCreator.headers.themeSummary",
            &[
                (
                    "type",
                    &t(&format!("settings:themeCreator.themeTypes.{}", values.kind)),
                ),
                (
                    "style",
                    &t(&format!(
                        "settings:themeCreator.themeStyles.{}",
                        values.style
                    )),
                ),
                (
                    "adaptive",
                    &if values.adaptive {
                        t("settings:themeCreator.headers.adaptiveSuffix")
                    } else {
                        String::new()
                    },
                ),
            ],
        );
        let heading = |text: String| {
            div()
                .typography(TypographyLevel::BodyLg)
                .font_family(MONOSPACE_FONT)
                .text_center()
                .child(text)
        };
        paper(
            PaperProps {
                elevation: paper::embossed(3, 1),
                ..paper::default_props()
            },
            cx,
        )
        .border_l_0()
        .border_t_0()
        .rounded_tr(px(MODAL_RADIUS))
        .flex_row()
        .flex_none()
        .justify_between()
        .items_center()
        .px(theme_spacing(3.0))
        .py(theme_spacing(4.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(theme_spacing(HEADER_SPACING))
                .child(heading(title))
                .child(heading(summary)),
        )
        .child(
            div().mr(px(HEADER_CLOSE_MARGIN)).child(
                IconButton::new(
                    "theme-creator-close",
                    Icon::new(IconName::X),
                    IconButtonProps {
                        variant: Variant::Plain,
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(
                    cx.listener(|_modal, _event, _window, cx| cx.emit(ThemeCreatorEvent::Close)),
                ),
            ),
        )
        .into_any_element()
    }

    fn page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = theme_creator_store::read(cx);
        let adaptive = state.values.adaptive;
        match state.current_page {
            ThemeCreatorPage::Details => Some(self.details_page(window, cx)),
            ThemeCreatorPage::Base if !adaptive => Some(self.colors_base_page(window, cx)),
            ThemeCreatorPage::Feedback if !adaptive => Some(self.colors_feedback_page(window, cx)),
            ThemeCreatorPage::Typography if !adaptive => {
                Some(self.colors_typography_page(window, cx))
            }
            ThemeCreatorPage::Adaptive if adaptive => Some(self.colors_adaptive_page(window, cx)),
            _ => None,
        }
    }

    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let header = self.header(cx);
        let page = self.page(window, cx);
        let sidebar_right = self.sidebar_right(window, cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .w_full()
            .min_w_0()
            .relative()
            .overflow_hidden()
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(
                        paper(
                            PaperProps {
                                variant: PaperVariant::Plain,
                                elevation: paper::embossed(2, 1),
                                ..paper::default_props()
                            },
                            cx,
                        )
                        .id("theme-creator-page")
                        .border_t_0()
                        .border_l_0()
                        .border_b_0()
                        .flex_col()
                        .flex_1()
                        .h_full()
                        .w_full()
                        .min_w_0()
                        .px(theme_spacing(3.0))
                        .py(theme_spacing(1.0))
                        .overflow_y_scroll()
                        .children(page),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .w(px(RIGHT_SIDEBAR_WIDTH))
                            .h_full()
                            .child(sidebar_right),
                    ),
            )
            .into_any_element()
    }
}

impl gpui::Render for ThemeCreatorModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_inputs(window, cx);
        let viewport = window.viewport_size();
        let sidebar_left = self.sidebar_left(cx);
        let content = self.content(window, cx);
        paper(
            PaperProps {
                elevation: paper::embossed(3, 1),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_row()
        .justify_center()
        .items_center()
        .w(viewport.width * MODAL_WIDTH_FRACTION)
        .h(viewport.height * MODAL_HEIGHT_FRACTION)
        .rounded(px(MODAL_RADIUS))
        .overflow_hidden()
        .child(sidebar_left)
        .child(content)
    }
}
