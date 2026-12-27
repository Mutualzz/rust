use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_client::expressions::own_expressions;
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::{EXPRESSION_TYPE_STICKER, Expression};
use mutualzz_ui::FocusOnMouseDown;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, InputState, StyledTypography, surface,
};
use mutualzz_ui_core::{SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::expression::top_expressions::{ensure_top_expressions, top_expressions};
use crate::components::icon_button;
use crate::components::space::space_icon::space_icon;
use crate::stores::account_settings_store;

const STICKER_SIZE: f32 = 72.0;
const STICKER_PADDING: f32 = 4.0;
const STICKER_RADIUS: f32 = 8.0;
const STICKER_IMAGE_RADIUS: f32 = 4.0;
const GRID_GAP: f32 = 1.5;
const SEARCH_FONT_SIZE: f32 = 13.0;
const SEARCH_RADIUS: f32 = 8.0;
const SEARCH_ICON_SIZE: f32 = 14.0;
const CLEAR_ICON_SIZE: f32 = 12.0;
const LABEL_FONT_SIZE: f32 = 11.0;
const SPACE_ICON_SIZE: f32 = 16.0;
const EMPTY_PADDING: f32 = 6.0;
const TOP_STICKERS_SHOWN: usize = 10;

pub enum StickerPickerEvent {
    Selected(Expression),
}

struct StickerGroup {
    space_id: String,
    name: String,
    icon_url: Option<String>,
    stickers: Vec<Expression>,
}

pub struct StickerPicker {
    focus_handle: FocusHandle,
    search_input: Entity<InputState>,
    client_state: Entity<mutualzz_client::ClientState>,
    rest: RestClient,
    current_channel: Option<String>,
}

impl EventEmitter<StickerPickerEvent> for StickerPicker {}

impl Focusable for StickerPicker {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl StickerPicker {
    pub fn new(
        client_state: Entity<mutualzz_client::ClientState>,
        rest: RestClient,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("chat:picker.searchStickers")));
        cx.observe(&search_input, |_picker, _input, cx| cx.notify())
            .detach();
        Self {
            focus_handle: cx.focus_handle(),
            search_input,
            client_state,
            rest,
            current_channel: None,
        }
    }

    pub fn set_current_channel(&mut self, channel_id: Option<String>, cx: &mut Context<Self>) {
        let top_space_id = channel_id
            .as_ref()
            .and_then(|channel_id| self.client_state.read(cx).channels.get(channel_id))
            .and_then(|channel| channel.space_id.clone());
        if let Some(space_id) = top_space_id.as_deref() {
            ensure_top_expressions(&self.rest, space_id, cx);
        }
        self.current_channel = channel_id;
        cx.notify();
    }

    fn sticker_button(
        &self,
        sticker: &Expression,
        section: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover_background = cx.theme().colors.surface.solid();
        let url = self.rest.expression_url(sticker);
        let selected = sticker.clone();
        mutualzz_ui::Tooltip::new(
            SharedString::from(format!("sticker-tooltip-{section}-{}", sticker.id)),
            crate::components::tooltip::props(sticker.name.clone()),
        )
        .child(
            div()
                .id(SharedString::from(format!(
                    "sticker-{section}-{}",
                    sticker.id
                )))
                .transition_properties(
                    &[gpui::TransitionProperty::Background],
                    std::time::Duration::from_millis(100),
                    gpui::css_ease,
                )
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(STICKER_SIZE + STICKER_PADDING * 2.0))
                .p(px(STICKER_PADDING))
                .rounded(px(STICKER_RADIUS))
                .cursor_pointer()
                .hover(move |style| style.bg(hover_background))
                .on_click(cx.listener(move |_picker, _event, _window, cx| {
                    cx.emit(StickerPickerEvent::Selected(selected.clone()));
                }))
                .on_mouse_down(gpui::MouseButton::Right, {
                    let menu_sticker = sticker.clone();
                    let menu_url = url.clone();
                    move |event, window, cx| {
                        cx.stop_propagation();
                        open_sticker_menu(
                            &menu_sticker,
                            menu_url.clone(),
                            event.position,
                            window,
                            cx,
                        );
                    }
                })
                .child(
                    img(url)
                        .size(px(STICKER_SIZE))
                        .object_fit(ObjectFit::Contain)
                        .rounded(px(STICKER_IMAGE_RADIUS)),
                ),
        )
        .into_any_element()
    }

    fn grid(&self, stickers: &[Expression], section: &str, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(GRID_GAP))
            .children(
                stickers
                    .iter()
                    .map(|sticker| self.sticker_button(sticker, section, cx))
                    .collect::<Vec<_>>(),
            )
            .into_any_element()
    }
}

const MENU_PREVIEW_SIZE: f32 = 48.0;
const MENU_PREVIEW_RADIUS: f32 = 4.0;

fn open_sticker_menu(
    sticker: &Expression,
    url: String,
    position: gpui::Point<gpui::Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    use crate::components::context_item::ContextItem;
    use crate::components::context_menu::ContextMenuEntry;
    let favorites = account_settings_store::messages(cx)
        .favorite_stickers
        .clone();
    let is_favorited = favorites.contains(&sticker.id);
    let name = sticker.name.clone();
    let detail = format!(
        "{} · {}",
        if sticker.animated {
            t("chat:stickers.animated")
        } else {
            t("chat:stickers.sticker")
        },
        sticker.id
    );
    let header: crate::components::context_menu::ContextMenuElement =
        std::rc::Rc::new(move |_menu, cx| {
            let muted = cx.theme().typography.colors.muted;
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .pt(px(6.0))
                .px(px(8.0))
                .pb(px(4.0))
                .child(
                    img(url.clone())
                        .size(px(MENU_PREVIEW_SIZE))
                        .object_fit(ObjectFit::Contain)
                        .rounded(px(MENU_PREVIEW_RADIUS)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .typography(TypographyLevel::LabelSm)
                                .font_weight(FontWeight::BOLD)
                                .child(name.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::LabelXs)
                                .text_color(muted)
                                .child(detail.clone()),
                        ),
                )
                .into_any_element()
        });
    let sticker_id = sticker.id.clone();
    let mut item = ContextItem::new(
        if is_favorited {
            t("chat:favorites.remove")
        } else {
            t("chat:favorites.add")
        },
        move |_window, cx| {
            let next = mutualzz_client::toggle_favorite(&favorites, &sticker_id);
            crate::routes::authenticated::patch_message_preferences(
                mutualzz_protocol::MessagePreferencesPatch {
                    favorite_stickers: Some(next),
                    ..mutualzz_protocol::MessagePreferencesPatch::default()
                },
                cx,
            );
        },
    )
    .end_icon(
        IconName::Star,
        if is_favorited {
            gpui_phosphor::Weight::Fill
        } else {
            gpui_phosphor::Weight::Regular
        },
    );
    if is_favorited {
        item = item.color(mutualzz_ui_core::Color::Warning);
    }
    crate::routes::authenticated::open_context_entries(
        position,
        vec![
            ContextMenuEntry::Element(header),
            ContextMenuEntry::Divider,
            ContextMenuEntry::Item(item),
        ],
        window,
        cx,
    );
}

fn section_label(content: impl IntoElement, cx: &App) -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .px(theme_spacing(0.5))
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(1.0))
        .text_size(px(LABEL_FONT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().typography.colors.muted)
        .letter_spacing(gpui::LetterSpacing::Em(0.05))
        .child(content)
}

impl Render for StickerPicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = self.search_input.read(cx).text().to_owned();
        let state = self.client_state.read(cx);
        let me_id = state.current_user.as_ref().map(|user| user.id.clone());
        let current_space = self.current_channel.as_deref().and_then(|channel_id| {
            let space_id = state.channels.get(channel_id)?.space_id.as_deref()?;
            Some((space_id, state.own_channel_permissions(channel_id)?))
        });
        let usable = |sticker: &Expression| {
            current_space.is_none()
                || mutualzz_client::expressions::can_use_sticker(
                    me_id.as_deref().unwrap_or_default(),
                    sticker,
                    current_space,
                )
        };
        let my_stickers: Vec<Expression> = own_expressions(
            &state.expressions,
            me_id.as_deref(),
            EXPRESSION_TYPE_STICKER,
        )
        .filter(|sticker| usable(sticker))
        .cloned()
        .collect();
        let space_groups: Vec<StickerGroup> = state
            .spaces
            .iter()
            .map(|space| StickerGroup {
                space_id: space.id.clone(),
                name: space.name.clone(),
                icon_url: self.rest.space_icon_url(space),
                stickers: space
                    .expressions
                    .iter()
                    .flatten()
                    .filter(|expression| expression.expression_type == EXPRESSION_TYPE_STICKER)
                    .filter(|expression| usable(expression))
                    .cloned()
                    .collect(),
            })
            .filter(|group| !group.stickers.is_empty())
            .collect();
        let all_stickers: Vec<Expression> = my_stickers
            .iter()
            .cloned()
            .chain(space_groups.iter().flat_map(|group| group.stickers.clone()))
            .collect();
        let favorite_ids = account_settings_store::messages(cx)
            .favorite_stickers
            .clone();
        let favorites: Vec<Expression> = favorite_ids
            .iter()
            .filter_map(|id| {
                all_stickers
                    .iter()
                    .find(|sticker| &sticker.id == id)
                    .cloned()
            })
            .collect();
        let top_space = current_space
            .and_then(|(space_id, _permissions)| {
                state.spaces.iter().find(|space| space.id == space_id)
            })
            .map(|space| (space.id.clone(), space.name.clone()));
        let top_stickers: Vec<Expression> = top_space
            .as_ref()
            .and_then(|(space_id, _name)| top_expressions(space_id, cx))
            .map(|top| {
                top.stickers
                    .iter()
                    .filter_map(|id| {
                        all_stickers
                            .iter()
                            .find(|sticker| &sticker.id == id)
                            .cloned()
                    })
                    .take(TOP_STICKERS_SHOWN)
                    .collect()
            })
            .unwrap_or_default();
        let theme = cx.theme().clone();
        let needle = search.trim().to_lowercase();

        let mut content: Vec<AnyElement> = Vec::new();
        if all_stickers.is_empty() && search.is_empty() {
            content.push(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .p(theme_spacing(EMPTY_PADDING))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(theme.typography.colors.muted)
                            .child(t("chat:picker.emptyStickers")),
                    )
                    .into_any_element(),
            );
        } else if !search.is_empty() {
            let results: Vec<Expression> = all_stickers
                .iter()
                .filter(|sticker| sticker.name.to_lowercase().contains(&needle))
                .cloned()
                .collect();
            let label = match results.len() {
                0 => t("chat:picker.noResults").to_owned(),
                1 => "1 result".to_owned(),
                count => t_count("chat:picker.results", (count) as i64, &[]),
            };
            content.push(section_label(label.to_uppercase(), cx).into_any_element());
            content.push(self.grid(&results, "search", cx));
        } else {
            if !favorites.is_empty() {
                content.push(
                    section_label(t("chat:picker.favorites").to_uppercase(), cx).into_any_element(),
                );
                content.push(self.grid(&favorites, "favorites", cx));
            }
            if let Some((_space_id, space_name)) = top_space.as_ref()
                && !top_stickers.is_empty()
            {
                content.push(
                    section_label(
                        t_args("chat:picker.topStickers", &[("space", space_name)]).to_uppercase(),
                        cx,
                    )
                    .into_any_element(),
                );
                content.push(self.grid(&top_stickers, "top", cx));
            }
            if !my_stickers.is_empty() {
                content.push(
                    section_label(t("chat:picker.yourStickers").to_uppercase(), cx)
                        .into_any_element(),
                );
                content.push(self.grid(&my_stickers, "mine", cx));
            }
            for group in &space_groups {
                content.push(
                    section_label(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.0))
                            .child(space_icon(
                                format!("sticker-space-{}", group.space_id),
                                &group.name,
                                group.icon_url.clone(),
                                false,
                                SPACE_ICON_SIZE,
                                cx,
                            ))
                            .child(group.name.to_uppercase()),
                        cx,
                    )
                    .into_any_element(),
                );
                content.push(self.grid(&group.stickers, &group.space_id, cx));
            }
        }

        div()
            .track_focus(&self.focus_handle)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .pt(theme_spacing(2.0))
                    .px(theme_spacing(2.0))
                    .pb(theme_spacing(1.5))
                    .child(
                        surface(
                            div()
                                .flex()
                                .flex_row()
                                .flex_1()
                                .items_center()
                                .gap(theme_spacing(1.5))
                                .px(theme_spacing(2.5))
                                .py(theme_spacing(1.5))
                                .rounded(px(SEARCH_RADIUS)),
                            theme.colors.surface.resolve().into(),
                        )
                        .focus_on_mouse_down(self.search_input.read(cx).focus_handle(cx))
                        .child(
                            Icon::new(IconName::MagnifyingGlass)
                                .size(px(SEARCH_ICON_SIZE))
                                .color(theme.typography.colors.muted),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(SEARCH_FONT_SIZE))
                                .text_color(theme.typography.colors.primary)
                                .on_key_down(cx.listener(
                                    |picker, event: &KeyDownEvent, window, cx| {
                                        if event.keystroke.key == "escape" {
                                            picker.search_input.update(cx, |input, cx| {
                                                input.set_content("", window, cx)
                                            });
                                            window.focus(&picker.focus_handle, cx);
                                        }
                                    },
                                ))
                                .child(self.search_input.clone()),
                        )
                        .when(!search.is_empty(), |wrapper| {
                            wrapper.child(
                                IconButton::new(
                                    "sticker-picker-clear-search",
                                    Icon::new(IconName::X).size(px(CLEAR_ICON_SIZE)),
                                    IconButtonProps {
                                        size: SizeValue::Pixels(CLEAR_ICON_SIZE),
                                        padding: px(2.0),
                                        variant: Variant::Plain,
                                        ..icon_button::default_props(cx)
                                    },
                                )
                                .on_click(cx.listener(
                                    |picker, _event, window, cx| {
                                        picker.search_input.update(cx, |input, cx| {
                                            input.set_content("", window, cx)
                                        });
                                    },
                                )),
                            )
                        }),
                    ),
            )
            .child(
                div()
                    .id("sticker-picker-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(theme_spacing(2.0))
                    .pb(theme_spacing(2.0))
                    .children(content),
            )
    }
}
