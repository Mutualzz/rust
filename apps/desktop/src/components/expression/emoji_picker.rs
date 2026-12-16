use gpui::{
    AnyElement, App, BoxShadow, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, ListAlignment, ListOffset, ListState, SharedString, Window, div, hsla, list,
    point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::emoji_autocomplete::{EmojiUsage, can_use_custom_emoji};
use mutualzz_client::permissions::PERMISSION_USE_EXTERNAL_EMOJIS;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::{EXPRESSION_TYPE_EMOJI, Expression};
use mutualzz_ui::StyledTypography;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, InputState, PaperProps, SurfaceLayers, Tooltip,
    TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{ColorLike, SizeValue, Variant, theme_spacing};

use crate::components::expression::gif_picker::{GifPicker, GifPickerEvent};
use crate::components::expression::sticker_picker::{StickerPicker, StickerPickerEvent};
use crate::components::expression::top_expressions::{ensure_top_expressions, top_expressions};
use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::stores::recent_emoji_store::RecentEmojiStore;
use crate::utils::emojis::emoji_picker_data::{PICKER_CATEGORIES, PickerEmoji};
use crate::utils::emojis::emoji_sprite::sprite_emoji;
use crate::utils::emojis::{
    find_emoji, find_emoji_by_native, find_emoji_by_unified, search_emojis, sheet_position,
};

pub const PICKER_WIDTH: f32 = 500.0;
pub const PICKER_HEIGHT: f32 = 500.0;
const PICKER_RADIUS: f32 = 12.0;
const PICKER_ELEVATION: i8 = 1;
const PICKER_ELEVATION_EMBOSSED: i8 = 4;
const SIDEBAR_WIDTH: f32 = 44.0;
const SIDEBAR_BUTTON_SIZE: f32 = 32.0;
const SIDEBAR_BUTTON_RADIUS: f32 = 8.0;
const SIDEBAR_ACTIVE_ALPHA: f32 = 0x25 as f32 / 255.0;
const EMOJI_SIZE: f32 = 28.0;
const EMOJI_BUTTON_PADDING: f32 = 3.0;
const EMOJI_BUTTON_RADIUS: f32 = 6.0;
const GRID_GAP: f32 = 0.5;
const SCROLL_PADDING: f32 = 2.0;
const TAB_FONT_SIZE: f32 = 13.0;
const TAB_PADDING_Y: f32 = 2.5;
const TAB_BORDER: f32 = 2.0;
const SEARCH_FONT_SIZE: f32 = 13.0;
const SEARCH_RADIUS: f32 = 8.0;
const SEARCH_ICON_SIZE: f32 = 14.0;
const CLEAR_ICON_SIZE: f32 = 12.0;
const LABEL_FONT_SIZE: f32 = 11.0;
const SKIN_TONE_BUTTON_SIZE: f32 = 28.0;
const SKIN_TONE_POPOVER_RADIUS: f32 = 20.0;
const SKIN_TONE_POPOVER_RIGHT: f32 = 28.0;
const SKIN_TONE_SHADOW_ALPHA: f32 = 0.25;
const CATEGORY_ICON_SIZE: f32 = 22.0;
const RECENT_ICON_SIZE: f32 = 16.0;
const CLAP_UNIFIED: &str = "1F44F";
const SKIN_TONES: [&str; 5] = ["1F3FB", "1F3FC", "1F3FD", "1F3FE", "1F3FF"];
const RECENT_CATEGORY: &str = "recent";
const FAVORITES_CATEGORY: &str = "favorites";
const TOP_CATEGORY: &str = "top";
const MY_EMOJIS_CATEGORY: &str = "my-emojis";
const CUSTOM_IMAGE_RADIUS: f32 = 4.0;
const SIDEBAR_SPACE_ICON_SIZE: f32 = 22.0;
const SIDEBAR_SPACE_ICON_RADIUS: f32 = 6.0;
const SIDEBAR_DIVIDER_MARGIN_Y: f32 = 1.0;
const SIDEBAR_DIVIDER_MARGIN_X: f32 = 1.5;
const DIVIDER_OPACITY: f32 = 0.3;
const LIST_DIVIDER_MARGIN: f32 = 2.0;
const MENU_PREVIEW_SIZE: f32 = 32.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerTab {
    Emoji,
    Gifs,
    Stickers,
}

pub enum EmojiPickerEvent {
    Selected {
        emoji: &'static PickerEmoji,
        tone: Option<&'static str>,
    },
    Gif(mutualzz_client::GifResult),
    ToggleFavoriteGif(String),
    Sticker(mutualzz_protocol::Expression),
    SelectedCustom(Expression),
    Dismissed,
}

struct PickerMedia {
    gifs: Entity<GifPicker>,
    stickers: Entity<StickerPicker>,
    _subscriptions: [gpui::Subscription; 2],
}

#[derive(Clone)]
enum PickerCell {
    Standard {
        emoji: &'static PickerEmoji,
        tone: Option<&'static str>,
    },
    Custom {
        expression: Box<Expression>,
        url: String,
        live: bool,
    },
}

enum PickerRow {
    Label(SharedString),
    Emojis(Vec<PickerCell>),
    Divider,
}

struct CustomSource {
    rest: RestClient,
    client_state: Entity<ClientState>,
    channel_id: Option<String>,
}

struct SpaceEmojiGroup {
    space_id: String,
    name: String,
    icon_url: Option<String>,
    emojis: Vec<Expression>,
}

struct CustomEmojis {
    mine: Vec<Expression>,
    spaces: Vec<SpaceEmojiGroup>,
}

impl CustomEmojis {
    fn all(&self) -> impl Iterator<Item = &Expression> {
        self.mine
            .iter()
            .chain(self.spaces.iter().flat_map(|group| group.emojis.iter()))
    }

    fn is_empty(&self) -> bool {
        self.mine.is_empty() && self.spaces.is_empty()
    }
}

pub struct EmojiPicker {
    focus_handle: FocusHandle,
    search_input: Entity<InputState>,
    tab: PickerTab,
    emoji_only: bool,
    skin_tone: Option<&'static str>,
    show_skin_tones: bool,
    active_category: SharedString,
    list_state: ListState,
    rows: Vec<PickerRow>,
    category_rows: Vec<(SharedString, usize)>,
    rows_key: Option<RowsKey>,
    media: Option<PickerMedia>,
    custom_source: Option<CustomSource>,
    custom_emoji_filter: Option<CustomEmojiFilter>,
}

pub type CustomEmojiFilter = std::rc::Rc<dyn Fn(&Expression, &ClientState) -> bool>;

type RowsKey = (
    String,
    Option<&'static str>,
    Vec<crate::stores::recent_emoji_store::RecentEmoji>,
    Vec<String>,
    Vec<String>,
    Vec<mutualzz_client::expressions::TopEmoji>,
);

impl EventEmitter<EmojiPickerEvent> for EmojiPicker {}

impl Focusable for EmojiPicker {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn category_icon(category_id: &str) -> IconName {
    match category_id {
        "Smileys & Emotion" => IconName::Smiley,
        "People & Body" => IconName::Users,
        "Animals & Nature" => IconName::Rabbit,
        "Food & Drink" => IconName::ForkKnife,
        "Travel & Places" => IconName::Airplane,
        "Activities" => IconName::GameController,
        "Objects" => IconName::Lightbulb,
        "Flags" => IconName::Flag,
        _ => IconName::Hash,
    }
}

fn chunk_cells(cells: Vec<PickerCell>, per_row: usize, rows: &mut Vec<PickerRow>) {
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        rows.push(PickerRow::Emojis(cells.by_ref().take(per_row).collect()));
    }
}

fn cells_per_row(area_width: f32) -> usize {
    let grid_gap = f32::from(theme_spacing(GRID_GAP));
    let scroll_padding = f32::from(theme_spacing(SCROLL_PADDING));
    let cell = EMOJI_SIZE + EMOJI_BUTTON_PADDING * 2.0 + grid_gap;
    (((area_width - scroll_padding * 2.0 + grid_gap) / cell).floor() as usize).max(1)
}

impl EmojiPicker {
    pub fn new(tab: PickerTab, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("chat:picker.searchEmojis")));
        cx.observe(&search_input, |_picker, _input, cx| cx.notify())
            .detach();
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        Self {
            focus_handle,
            search_input,
            tab,
            emoji_only: false,
            skin_tone: None,
            show_skin_tones: false,
            active_category: RECENT_CATEGORY.into(),
            list_state: ListState::new(0, ListAlignment::Top, px(PICKER_HEIGHT)),
            rows: Vec::new(),
            category_rows: Vec::new(),
            rows_key: None,
            media: None,
            custom_source: None,
            custom_emoji_filter: None,
        }
    }

    pub fn with_custom_emoji_filter(mut self, filter: CustomEmojiFilter) -> Self {
        self.custom_emoji_filter = Some(filter);
        self
    }

    pub fn with_custom_emojis(
        mut self,
        rest: RestClient,
        client_state: Entity<ClientState>,
        channel_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&client_state, |_picker, _state, cx| cx.notify())
            .detach();
        let top_space_id = channel_id
            .as_ref()
            .and_then(|channel_id| client_state.read(cx).channels.get(channel_id))
            .and_then(|channel| channel.space_id.clone());
        if let Some(space_id) = top_space_id.as_deref() {
            ensure_top_expressions(&rest, space_id, cx);
        }
        self.custom_source = Some(CustomSource {
            rest,
            client_state,
            channel_id,
        });
        self
    }

    fn custom_emojis(&self, cx: &App) -> CustomEmojis {
        let Some(source) = self.custom_source.as_ref() else {
            return CustomEmojis {
                mine: Vec::new(),
                spaces: Vec::new(),
            };
        };
        let state = source.client_state.read(cx);
        let Some(current_user_id) = state.current_user.as_ref().map(|user| user.id.clone()) else {
            return CustomEmojis {
                mine: Vec::new(),
                spaces: Vec::new(),
            };
        };
        let current_space_id = source
            .channel_id
            .as_ref()
            .and_then(|channel_id| state.channels.get(channel_id))
            .and_then(|channel| channel.space_id.clone())
            .filter(|space_id| state.own_space_member(space_id).is_some());
        let can_use_external = current_space_id.is_some()
            && source.channel_id.as_ref().is_some_and(|channel_id| {
                state.has_channel_permission(channel_id, PERMISSION_USE_EXTERNAL_EMOJIS)
            });
        let joined_space_ids: Vec<String> =
            state.spaces.iter().map(|space| space.id.clone()).collect();
        let usage = EmojiUsage {
            current_user_id: &current_user_id,
            current_space_id: current_space_id.as_deref(),
            can_use_external,
            joined_space_ids: &joined_space_ids,
        };
        let is_usable = |expression: &Expression| match self.custom_emoji_filter.as_ref() {
            Some(filter) => filter(expression, state),
            None => can_use_custom_emoji(expression, &usage),
        };
        let mine = state
            .expressions
            .iter()
            .filter(|expression| expression.space_id.is_none())
            .filter(|expression| expression.author_id.as_deref() == Some(current_user_id.as_str()))
            .filter(|expression| expression.expression_type == EXPRESSION_TYPE_EMOJI)
            .filter(|expression| is_usable(expression))
            .cloned()
            .collect();
        let spaces = state
            .spaces
            .iter()
            .map(|space| SpaceEmojiGroup {
                space_id: space.id.clone(),
                name: space.name.clone(),
                icon_url: source.rest.space_icon_url(space),
                emojis: space
                    .expressions
                    .iter()
                    .flatten()
                    .filter(|expression| expression.expression_type == EXPRESSION_TYPE_EMOJI)
                    .filter(|expression| is_usable(expression))
                    .cloned()
                    .collect(),
            })
            .filter(|group| !group.emojis.is_empty())
            .collect();
        CustomEmojis { mine, spaces }
    }

    fn top_space(&self, cx: &App) -> Option<(String, String)> {
        let source = self.custom_source.as_ref()?;
        let state = source.client_state.read(cx);
        let space_id = state
            .channels
            .get(source.channel_id.as_ref()?)?
            .space_id
            .clone()?;
        let space = state.spaces.iter().find(|space| space.id == space_id)?;
        Some((space_id, space.name.clone()))
    }

    fn custom_cell(&self, expression: &Expression) -> Option<PickerCell> {
        let source = self.custom_source.as_ref()?;
        Some(PickerCell::Custom {
            url: source.rest.expression_url(expression),
            expression: Box::new(expression.clone()),
            live: true,
        })
    }

    pub fn with_sticker_channel(self, channel_id: Option<String>, cx: &mut Context<Self>) -> Self {
        if let Some(media) = self.media.as_ref() {
            media.stickers.update(cx, |stickers, cx| {
                stickers.set_current_channel(channel_id, cx)
            });
        }
        self
    }

    pub fn with_media(
        mut self,
        rest: mutualzz_client::RestClient,
        client_state: Entity<mutualzz_client::ClientState>,
        cx: &mut Context<Self>,
    ) -> Self {
        let gifs = cx.new(|cx| GifPicker::new(rest.clone(), cx));
        let stickers = cx.new(|cx| StickerPicker::new(client_state, rest, cx));
        let gif_subscription = cx.subscribe(&gifs, |_picker, _gifs, event, cx| match event {
            GifPickerEvent::Selected(gif) => cx.emit(EmojiPickerEvent::Gif(gif.clone())),
            GifPickerEvent::ToggleFavorite(entry) => {
                cx.emit(EmojiPickerEvent::ToggleFavoriteGif(entry.clone()))
            }
        });
        let sticker_subscription = cx.subscribe(&stickers, |_picker, _stickers, event, cx| {
            let StickerPickerEvent::Selected(sticker) = event;
            cx.emit(EmojiPickerEvent::Sticker(sticker.clone()));
        });
        self.media = Some(PickerMedia {
            gifs,
            stickers,
            _subscriptions: [gif_subscription, sticker_subscription],
        });
        self
    }

    pub fn emoji_only(mut self) -> Self {
        self.emoji_only = true;
        self.tab = PickerTab::Emoji;
        self
    }

    fn rebuild_rows(&mut self, search: &str, cx: &App) {
        let recents = cx.global::<RecentEmojiStore>().recents.clone();
        let favorites = crate::stores::account_settings_store::messages(cx)
            .favorite_emojis
            .clone();
        let custom = self.custom_emojis(cx);
        let top_space = self.top_space(cx);
        let top_emojis = top_space
            .as_ref()
            .and_then(|(space_id, _name)| top_expressions(space_id, cx))
            .map(|top| top.emojis.clone())
            .unwrap_or_default();
        let custom_ids: Vec<String> = custom
            .all()
            .map(|expression| expression.id.clone())
            .collect();
        let key: RowsKey = (
            search.to_owned(),
            self.skin_tone,
            recents.clone(),
            favorites.clone(),
            custom_ids,
            top_emojis.clone(),
        );
        if self.rows_key.as_ref() == Some(&key) {
            return;
        }
        let tone_for = |emoji: &PickerEmoji, tone: Option<&'static str>| {
            (!emoji.skin_variations.is_empty())
                .then_some(tone)
                .flatten()
        };
        let mut rows = Vec::new();
        let mut category_rows: Vec<(SharedString, usize)> = Vec::new();
        if !search.is_empty() {
            let query = search.trim().to_lowercase();
            let custom_results: Vec<PickerCell> = custom
                .all()
                .filter(|expression| expression.name.to_lowercase().contains(&query))
                .filter_map(|expression| self.custom_cell(expression))
                .collect();
            let results = search_emojis(search);
            let total = custom_results.len() + results.len();
            rows.push(PickerRow::Label(if total == 0 {
                t("chat:picker.noResults").into()
            } else if total == 1 {
                "1 result".into()
            } else {
                t_count("chat:picker.results", (total) as i64, &[]).into()
            }));
            let per_row = cells_per_row(PICKER_WIDTH);
            let has_custom_results = !custom_results.is_empty();
            if has_custom_results {
                rows.push(PickerRow::Label(t("chat:picker.custom").into()));
                chunk_cells(custom_results, per_row, &mut rows);
            }
            if !results.is_empty() {
                if has_custom_results {
                    rows.push(PickerRow::Label(t("chat:picker.standard").into()));
                }
                let cells = results
                    .into_iter()
                    .map(|emoji| PickerCell::Standard {
                        emoji,
                        tone: tone_for(emoji, self.skin_tone),
                    })
                    .collect();
                chunk_cells(cells, per_row, &mut rows);
            }
        } else {
            let per_row = cells_per_row(PICKER_WIDTH - SIDEBAR_WIDTH);
            let all_custom: Vec<&Expression> = custom.all().collect();
            let favorite_cells: Vec<PickerCell> = favorites
                .iter()
                .filter_map(|key| {
                    if let Some(id) = key.strip_prefix("custom:") {
                        let expression =
                            all_custom.iter().find(|expression| expression.id == id)?;
                        return self.custom_cell(expression);
                    }
                    let (unified, tone) = mutualzz_client::parse_favorite_emoji_key(key)?;
                    let (emoji, _variation_tone) = find_emoji_by_unified(unified)?;
                    let tone = tone
                        .and_then(|tone| SKIN_TONES.iter().copied().find(|known| *known == tone));
                    Some(PickerCell::Standard { emoji, tone })
                })
                .collect();
            if !favorite_cells.is_empty() {
                category_rows.push((FAVORITES_CATEGORY.into(), rows.len()));
                rows.push(PickerRow::Label(t("chat:picker.favorites").into()));
                chunk_cells(favorite_cells, per_row, &mut rows);
            }
            let recent_cells: Vec<PickerCell> = recents
                .iter()
                .filter_map(|recent| {
                    if let Some(recent_custom) = recent.custom.as_ref() {
                        let live = all_custom
                            .iter()
                            .find(|expression| expression.id == recent_custom.id);
                        return Some(PickerCell::Custom {
                            expression: Box::new(
                                live.map(|expression| (*expression).clone())
                                    .unwrap_or_else(|| Expression {
                                        id: recent_custom.id.clone(),
                                        expression_type: EXPRESSION_TYPE_EMOJI,
                                        name: recent_custom.name.clone(),
                                        asset_hash: String::new(),
                                        author_id: None,
                                        space_id: None,
                                        animated: recent_custom.animated,
                                        ..Expression::default()
                                    }),
                            ),
                            url: recent_custom.url.clone(),
                            live: live.is_some(),
                        });
                    }
                    let emoji = find_emoji(&recent.unified)?;
                    let tone = recent
                        .skin_tone
                        .as_deref()
                        .and_then(|tone| SKIN_TONES.iter().copied().find(|known| *known == tone));
                    Some(PickerCell::Standard { emoji, tone })
                })
                .collect();
            if !recent_cells.is_empty() {
                category_rows.push((RECENT_CATEGORY.into(), rows.len()));
                rows.push(PickerRow::Label(t("chat:picker.recentlyUsed").into()));
                chunk_cells(recent_cells, per_row, &mut rows);
            }
            let top_cells: Vec<PickerCell> = top_emojis
                .iter()
                .filter_map(|top_emoji| match top_emoji {
                    mutualzz_client::expressions::TopEmoji::Unicode { value } => {
                        let (emoji, tone) = find_emoji_by_native(value)?;
                        Some(PickerCell::Standard { emoji, tone })
                    }
                    mutualzz_client::expressions::TopEmoji::Expression { id } => {
                        let expression =
                            all_custom.iter().find(|expression| &expression.id == id)?;
                        self.custom_cell(expression)
                    }
                })
                .collect();
            if let Some((_space_id, space_name)) = top_space.as_ref()
                && !top_cells.is_empty()
            {
                category_rows.push((TOP_CATEGORY.into(), rows.len()));
                rows.push(PickerRow::Label(
                    t_args("chat:picker.topEmojis", &[("space", space_name)]).into(),
                ));
                chunk_cells(top_cells, per_row, &mut rows);
            }
            if !custom.mine.is_empty() {
                category_rows.push((MY_EMOJIS_CATEGORY.into(), rows.len()));
                rows.push(PickerRow::Label(t("chat:picker.yourEmojis").into()));
                let cells = custom
                    .mine
                    .iter()
                    .filter_map(|expression| self.custom_cell(expression))
                    .collect();
                chunk_cells(cells, per_row, &mut rows);
            }
            for group in &custom.spaces {
                category_rows.push((format!("space-{}", group.space_id).into(), rows.len()));
                rows.push(PickerRow::Label(group.name.clone().into()));
                let cells = group
                    .emojis
                    .iter()
                    .filter_map(|expression| self.custom_cell(expression))
                    .collect();
                chunk_cells(cells, per_row, &mut rows);
            }
            if !custom.is_empty() {
                rows.push(PickerRow::Divider);
            }
            for category in &PICKER_CATEGORIES {
                category_rows.push((category.id.into(), rows.len()));
                rows.push(PickerRow::Label(category.id.into()));
                let cells = category
                    .emojis
                    .iter()
                    .map(|emoji| PickerCell::Standard {
                        emoji,
                        tone: tone_for(emoji, self.skin_tone),
                    })
                    .collect();
                chunk_cells(cells, per_row, &mut rows);
            }
        }
        self.list_state.reset(rows.len());
        self.rows = rows;
        self.category_rows = category_rows;
        self.rows_key = Some(key);
    }

    fn select(&mut self, cell: &PickerCell, cx: &mut Context<Self>) {
        match cell {
            PickerCell::Standard { emoji, tone } => {
                cx.update_global::<RecentEmojiStore, _>(|store, _cx| {
                    store.add_standard(emoji.unified, *tone);
                });
                cx.emit(EmojiPickerEvent::Selected { emoji, tone: *tone });
            }
            PickerCell::Custom {
                expression,
                url,
                live,
            } => {
                if !live {
                    return;
                }
                cx.update_global::<RecentEmojiStore, _>(|store, _cx| {
                    store.add_custom(&expression.id, &expression.name, url, expression.animated);
                });
                cx.emit(EmojiPickerEvent::SelectedCustom(
                    expression.as_ref().clone(),
                ));
            }
        }
    }

    fn scroll_to_category(
        &mut self,
        category_id: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search_input
            .update(cx, |input, cx| input.set_content("", window, cx));
        let search = String::new();
        self.rebuild_rows(&search, cx);
        if let Some((_, row)) = self
            .category_rows
            .iter()
            .find(|(category, _)| *category == category_id)
        {
            self.list_state.scroll_to(ListOffset {
                item_ix: *row,
                offset_in_item: px(0.0),
            });
        }
        self.active_category = category_id;
        cx.notify();
    }

    fn render_row(
        &mut self,
        index: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let hover_background = cx.theme().colors.surface.solid();
        match &self.rows[index] {
            PickerRow::Label(label) => div()
                .px(theme_spacing(0.5))
                .pt(theme_spacing(2.5))
                .pb(theme_spacing(1.0))
                .text_size(px(LABEL_FONT_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(muted)
                .letter_spacing(gpui::LetterSpacing::Em(0.05))
                .child(label.to_uppercase())
                .into_any_element(),
            PickerRow::Divider => div()
                .my(theme_spacing(LIST_DIVIDER_MARGIN))
                .child(
                    mutualzz_ui::divider(
                        mutualzz_ui::DividerProps {
                            line_color: mutualzz_ui::DividerColor::Theme(
                                mutualzz_ui_core::Color::Neutral,
                            ),
                            ..mutualzz_ui::DividerProps::default()
                        },
                        cx,
                    )
                    .opacity(DIVIDER_OPACITY),
                )
                .into_any_element(),
            PickerRow::Emojis(cells) => div()
                .flex()
                .flex_row()
                .gap(theme_spacing(GRID_GAP))
                .pb(theme_spacing(GRID_GAP))
                .children(cells.iter().enumerate().map(|(position, cell)| {
                    let content = match cell {
                        PickerCell::Standard { emoji, tone } => {
                            let (sheet_x, sheet_y) = sheet_position(emoji, *tone);
                            sprite_emoji(sheet_x, sheet_y, EMOJI_SIZE)
                        }
                        PickerCell::Custom { url, .. } => gpui::img(url.clone())
                            .size(px(EMOJI_SIZE))
                            .object_fit(gpui::ObjectFit::Contain)
                            .rounded(px(CUSTOM_IMAGE_RADIUS))
                            .into_any_element(),
                    };
                    let selected_cell = cell.clone();
                    let tooltip_id = SharedString::from(format!("picker-emoji-{index}-{position}"));
                    div()
                        .id(tooltip_id)
                        .transition_properties(
                            &[gpui::TransitionProperty::Background],
                            std::time::Duration::from_millis(100),
                            gpui::css_ease,
                        )
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .p(px(EMOJI_BUTTON_PADDING))
                        .rounded(px(EMOJI_BUTTON_RADIUS))
                        .cursor_pointer()
                        .hover(move |button| button.bg(hover_background))
                        .child(content)
                        .on_click(cx.listener(move |picker, _event, _window, cx| {
                            picker.select(&selected_cell, cx);
                        }))
                        .on_mouse_down(gpui::MouseButton::Right, {
                            let menu_cell = cell.clone();
                            move |event, window, cx| {
                                cx.stop_propagation();
                                open_favorite_menu(&menu_cell, event.position, window, cx);
                            }
                        })
                }))
                .into_any_element(),
        }
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        let tabs = [
            (PickerTab::Emoji, t("chat:picker.tabs.emoji")),
            (PickerTab::Gifs, t("chat:picker.tabs.gifs")),
            (PickerTab::Stickers, t("chat:picker.tabs.stickers")),
        ];
        div()
            .flex()
            .flex_row()
            .flex_none()
            .border_b_1()
            .border_color(colors.surface.solid())
            .children(
                tabs.into_iter()
                    .filter(|(tab, _)| {
                        *tab == PickerTab::Emoji || (!self.emoji_only && self.media.is_some())
                    })
                    .map(|(tab, label)| {
                        let active = self.tab == tab;
                        let secondary = text_colors.secondary;
                        div()
                            .id(SharedString::from(format!("picker-tab-{label}")))
                            .transition(std::time::Duration::from_millis(150), gpui::css_ease)
                            .flex()
                            .flex_1()
                            .justify_center()
                            .py(theme_spacing(TAB_PADDING_Y))
                            .border_b(px(TAB_BORDER))
                            .border_color(if active {
                                colors.primary
                            } else {
                                gpui::transparent_black()
                            })
                            .text_size(px(TAB_FONT_SIZE))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active {
                                colors.primary
                            } else {
                                text_colors.muted
                            })
                            .cursor_pointer()
                            .hover(move |tab| tab.text_color(secondary))
                            .child(label)
                            .on_click(cx.listener(move |picker, _event, _window, cx| {
                                picker.tab = tab;
                                cx.notify();
                            }))
                    }),
            )
    }

    fn render_skin_tone_button(
        &self,
        id: SharedString,
        tone: Option<&'static str>,
        active: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let colors = cx.theme().colors;
        let surface = colors.surface.solid();
        let clap = find_emoji(CLAP_UNIFIED).expect("clap emoji exists");
        let (sheet_x, sheet_y) = sheet_position(clap, tone);
        div()
            .id(id)
            .transition(std::time::Duration::from_millis(100), gpui::css_ease)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(SKIN_TONE_BUTTON_SIZE))
            .rounded(px(EMOJI_BUTTON_RADIUS))
            .border_2()
            .border_color(if active {
                colors.primary
            } else {
                gpui::transparent_black()
            })
            .when(active, |button| button.bg(surface))
            .cursor_pointer()
            .hover(move |button| button.bg(surface))
            .child(sprite_emoji(sheet_x, sheet_y, EMOJI_SIZE))
    }

    fn render_search_row(&self, search: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        let skin_tone = self.skin_tone;
        let toggle = self
            .render_skin_tone_button("picker-skin-tone".into(), skin_tone, false, cx)
            .on_click(cx.listener(|picker, _event, _window, cx| {
                picker.show_skin_tones = !picker.show_skin_tones;
                cx.notify();
            }));
        let popover = self.show_skin_tones.then(|| {
            let options = std::iter::once(None).chain(SKIN_TONES.iter().copied().map(Some));
            let surface_border = match colors.surface {
                ColorLike::Solid(color) => Some(color),
                ColorLike::LinearGradient(_) => None,
            };
            mutualzz_ui::surface(
                div()
                    .absolute()
                    .right(px(SKIN_TONE_POPOVER_RIGHT))
                    .top(px(0.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .px(theme_spacing(2.0))
                    .py(theme_spacing(1.0))
                    .rounded(px(SKIN_TONE_POPOVER_RADIUS))
                    .when_some(surface_border, |popover, border_color| {
                        popover.border_1().border_color(border_color)
                    }),
                SurfaceLayers {
                    shadow: Some(BoxShadow {
                        color: hsla(0.0, 0.0, 0.0, SKIN_TONE_SHADOW_ALPHA),
                        offset: point(px(0.0), px(2.0)),
                        blur_radius: px(12.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }),
                    ..colors.background.resolve().into()
                },
            )
            .children(options.enumerate().map(|(position, tone)| {
                self.render_skin_tone_button(
                    format!("picker-skin-tone-{position}").into(),
                    tone,
                    skin_tone == tone,
                    cx,
                )
                .on_click(cx.listener(move |picker, _event, _window, cx| {
                    picker.skin_tone = tone;
                    picker.show_skin_tones = false;
                    cx.notify();
                }))
            }))
        });

        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(theme_spacing(2.0))
            .pt(theme_spacing(2.0))
            .px(theme_spacing(2.0))
            .pb(theme_spacing(1.5))
            .child(
                mutualzz_ui::surface(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .px(theme_spacing(2.5))
                        .py(theme_spacing(1.5))
                        .rounded(px(SEARCH_RADIUS)),
                    colors.surface.resolve().into(),
                )
                .child(
                    Icon::new(IconName::MagnifyingGlass)
                        .size(px(SEARCH_ICON_SIZE))
                        .color(text_colors.muted),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(SEARCH_FONT_SIZE))
                        .text_color(text_colors.primary)
                        .child(self.search_input.clone()),
                )
                .when(!search.is_empty(), |wrapper| {
                    wrapper.child(
                        IconButton::new(
                            "picker-clear-search",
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
                                picker
                                    .search_input
                                    .update(cx, |input, cx| input.set_content("", window, cx));
                            },
                        )),
                    )
                }),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .child(toggle)
                    .children(popover),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        let surface = colors.surface.solid();
        let has_recents = !cx.global::<RecentEmojiStore>().recents.is_empty();
        let has_favorites = self
            .category_rows
            .iter()
            .any(|(category, _row)| category.as_ref() == FAVORITES_CATEGORY);
        let has_top = self
            .category_rows
            .iter()
            .any(|(category, _row)| category.as_ref() == TOP_CATEGORY);
        let top_space = self.top_space(cx);
        let custom = self.custom_emojis(cx);
        enum SidebarIcon {
            Phosphor(IconName, f32),
            Space(String, Option<String>),
        }
        let mut items: Vec<Option<(SharedString, SharedString, SidebarIcon)>> = Vec::new();
        if has_favorites {
            items.push(Some((
                FAVORITES_CATEGORY.into(),
                t("chat:picker.favorites").into(),
                SidebarIcon::Phosphor(IconName::Star, RECENT_ICON_SIZE),
            )));
        }
        if has_recents {
            items.push(Some((
                RECENT_CATEGORY.into(),
                t("chat:picker.recentlyUsed").into(),
                SidebarIcon::Phosphor(IconName::Clock, RECENT_ICON_SIZE),
            )));
        }
        if let Some((_space_id, space_name)) = top_space.as_ref()
            && has_top
        {
            items.push(Some((
                TOP_CATEGORY.into(),
                t_args("chat:picker.topEmojis", &[("space", space_name)]).into(),
                SidebarIcon::Phosphor(IconName::TrendUp, RECENT_ICON_SIZE),
            )));
        }
        if !custom.mine.is_empty() {
            items.push(Some((
                MY_EMOJIS_CATEGORY.into(),
                t("chat:picker.yourEmojis").into(),
                SidebarIcon::Phosphor(IconName::User, RECENT_ICON_SIZE),
            )));
        }
        for group in &custom.spaces {
            items.push(Some((
                format!("space-{}", group.space_id).into(),
                group.name.clone().into(),
                SidebarIcon::Space(group.name.clone(), group.icon_url.clone()),
            )));
        }
        if !custom.is_empty() {
            items.push(None);
        }
        for category in &PICKER_CATEGORIES {
            items.push(Some((
                category.id.into(),
                category.id.into(),
                SidebarIcon::Phosphor(category_icon(category.id), CATEGORY_ICON_SIZE),
            )));
        }
        let divider_color = colors.neutral;
        div()
            .id("picker-sidebar")
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .w(px(SIDEBAR_WIDTH))
            .py(theme_spacing(1.0))
            .gap(theme_spacing(0.5))
            .overflow_x_hidden()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(surface)
            .children(items.into_iter().enumerate().map(|(index, item)| {
                let Some((category_id, label, icon)) = item else {
                    return div()
                        .flex_none()
                        .my(theme_spacing(SIDEBAR_DIVIDER_MARGIN_Y))
                        .mx(theme_spacing(SIDEBAR_DIVIDER_MARGIN_X))
                        .w(px(SIDEBAR_WIDTH) - theme_spacing(SIDEBAR_DIVIDER_MARGIN_X) * 2.0)
                        .h(px(1.0))
                        .bg(divider_color)
                        .opacity(DIVIDER_OPACITY)
                        .into_any_element();
                };
                let active = self.active_category == category_id;
                let secondary = text_colors.secondary;
                let icon_element = match icon {
                    SidebarIcon::Phosphor(name, size) => {
                        Icon::new(name).size(px(size)).into_any_element()
                    }
                    SidebarIcon::Space(_name, Some(url)) => gpui::img(url)
                        .size(px(SIDEBAR_SPACE_ICON_SIZE))
                        .rounded(px(SIDEBAR_SPACE_ICON_RADIUS))
                        .object_fit(gpui::ObjectFit::Cover)
                        .into_any_element(),
                    SidebarIcon::Space(name, None) => div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(SIDEBAR_SPACE_ICON_SIZE))
                        .rounded(px(SIDEBAR_SPACE_ICON_RADIUS))
                        .border_1()
                        .border_color(colors.primary)
                        .text_size(px(LABEL_FONT_SIZE))
                        .child(crate::components::space::space_icon::as_acronym(&name))
                        .into_any_element(),
                };
                let click_category = category_id.clone();
                Tooltip::new(
                    SharedString::from(format!("picker-category-{index}-tooltip")),
                    TooltipProps {
                        placement: TooltipPlacement::Right,
                        ..crate::components::tooltip::props(label)
                    },
                )
                .child(
                    div()
                        .id(SharedString::from(format!("picker-category-{index}")))
                        .transition(std::time::Duration::from_millis(100), gpui::css_ease)
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(SIDEBAR_BUTTON_SIZE))
                        .rounded(px(SIDEBAR_BUTTON_RADIUS))
                        .border_2()
                        .border_color(if active {
                            colors.primary
                        } else {
                            gpui::transparent_black()
                        })
                        .when(active, |button| {
                            button.bg(gpui::Hsla {
                                a: SIDEBAR_ACTIVE_ALPHA,
                                ..colors.primary
                            })
                        })
                        .text_color(if active {
                            colors.primary
                        } else {
                            text_colors.muted
                        })
                        .cursor_pointer()
                        .hover(move |button| button.bg(surface).text_color(secondary))
                        .child(icon_element)
                        .on_click(cx.listener(move |picker, _event, window, cx| {
                            picker.scroll_to_category(click_category.clone(), window, cx);
                        })),
                )
                .into_any_element()
            }))
    }
}

fn open_favorite_menu(
    cell: &PickerCell,
    position: gpui::Point<gpui::Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    use crate::components::context_item::ContextItem;
    use crate::components::context_menu::ContextMenuEntry;
    let favorites = crate::stores::account_settings_store::messages(cx)
        .favorite_emojis
        .clone();
    let (key, header): (String, crate::components::context_menu::ContextMenuElement) = match cell {
        PickerCell::Standard { emoji, tone } => {
            let emoji: &'static PickerEmoji = emoji;
            let tone = (!emoji.skin_variations.is_empty())
                .then_some(*tone)
                .flatten();
            let (sheet_x, sheet_y) = sheet_position(emoji, tone);
            (
                mutualzz_client::favorite_emoji_key(emoji.unified, tone),
                std::rc::Rc::new(move |_menu, cx| {
                    menu_header(
                        sprite_emoji(sheet_x, sheet_y, MENU_PREVIEW_SIZE),
                        format!(":{}:", emoji.short_name),
                        emoji.name.to_owned(),
                        cx,
                    )
                }),
            )
        }
        PickerCell::Custom {
            expression, url, ..
        } => {
            let url = url.clone();
            let name = expression.name.clone();
            let token = if expression.animated {
                format!("<a:{}:{}>", expression.name, expression.id)
            } else {
                format!("<:{}:{}>", expression.name, expression.id)
            };
            (
                format!("custom:{}", expression.id),
                std::rc::Rc::new(move |_menu, cx| {
                    menu_header(
                        gpui::img(url.clone())
                            .size(px(MENU_PREVIEW_SIZE))
                            .object_fit(gpui::ObjectFit::Contain)
                            .rounded(px(CUSTOM_IMAGE_RADIUS))
                            .into_any_element(),
                        format!(":{name}:"),
                        token.clone(),
                        cx,
                    )
                }),
            )
        }
    };
    let is_favorited = mutualzz_client::is_favorite_emoji(&favorites, &key);
    let mut item = ContextItem::new(
        if is_favorited {
            t("chat:favorites.remove")
        } else {
            t("chat:favorites.add")
        },
        move |_window, cx| {
            let next = mutualzz_client::toggle_favorite_emoji(&favorites, &key);
            crate::routes::authenticated::patch_message_preferences(
                mutualzz_protocol::MessagePreferencesPatch {
                    favorite_emojis: Some(next),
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

fn menu_header(preview: AnyElement, title: String, detail: String, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .pt(px(6.0))
        .px(px(8.0))
        .pb(px(4.0))
        .child(preview)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .typography(mutualzz_ui_core::TypographyLevel::LabelSm)
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .child(
                    div()
                        .typography(mutualzz_ui_core::TypographyLevel::LabelXs)
                        .text_color(muted)
                        .child(detail),
                ),
        )
        .into_any_element()
}

impl Render for EmojiPicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = self.search_input.read(cx).text().trim().to_owned();
        self.rebuild_rows(&search, cx);

        let body = (self.tab == PickerTab::Emoji).then(|| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(self.render_search_row(&search, cx))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .when(search.is_empty(), |body| {
                            body.child(self.render_sidebar(cx))
                        })
                        .child(
                            div()
                                .flex_1()
                                .h_full()
                                .px(theme_spacing(SCROLL_PADDING))
                                .child(
                                    list(self.list_state.clone(), cx.processor(Self::render_row))
                                        .size_full(),
                                ),
                        ),
                )
        });

        let media_body = self.media.as_ref().and_then(|media| {
            let view: gpui::AnyView = match self.tab {
                PickerTab::Emoji => return None,
                PickerTab::Gifs => media.gifs.clone().into(),
                PickerTab::Stickers => media.stickers.clone().into(),
            };
            Some(div().flex().flex_col().flex_1().min_h_0().child(view))
        });

        paper(
            PaperProps {
                elevation: crate::components::paper::embossed(
                    PICKER_ELEVATION_EMBOSSED,
                    PICKER_ELEVATION,
                ),
                ..paper::default_props()
            },
            cx,
        )
        .id("emoji-picker")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .track_focus(&self.focus_handle)
        .on_key_down(cx.listener(|_picker, event: &KeyDownEvent, _window, cx| {
            if event.keystroke.key == "escape" {
                cx.emit(EmojiPickerEvent::Dismissed);
            }
        }))
        .occlude()
        .rounded(px(PICKER_RADIUS))
        .overflow_hidden()
        .w(px(PICKER_WIDTH))
        .h(px(PICKER_HEIGHT))
        .flex_col()
        .child(self.render_tabs(cx))
        .children(body)
        .children(media_body)
    }
}
