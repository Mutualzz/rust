pub mod space_games_field;
pub mod space_image_field;
pub mod space_links_field;
pub mod space_profile_field;
pub mod space_traits_field;

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Focusable, Hsla, Pixels, Rgba, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::space_profile::{
    cleaned_links, cleaned_traits, duplicate_trait_texts, is_hex_color,
};
use mutualzz_client::{
    AvatarFile, ClientState, RestClient, SpaceImageChange, UpdateSpaceProfileFieldsRequest,
    rest_error,
};
use mutualzz_i18n::t;
use mutualzz_protocol::{Space, SpaceTrait, TypingEmoji};
use mutualzz_ui::{ActiveTheme, InputState, InputStateEvent, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, parse_color, theme_spacing};

use crate::components::expression::emoji_picker::EmojiPicker;
use crate::components::image_cropper::accepted_type;
use crate::components::settings::state::{SettingsState, register_draft};
use crate::components::settings::types::SettingsDraft;
use crate::components::space::space_banner::url_resource;
use crate::components::space::space_profile_preview::{
    DEFAULT_PREVIEW_WIDTH, SpaceProfilePreviewProps, space_profile_preview,
};
use space_image_field::ImageDraft;
use space_profile_field::with_dividers;

const PAGE_MIN_COLUMN_WIDTH: f32 = 360.0;

pub(super) type BoundsCell = Rc<Cell<Option<Bounds<Pixels>>>>;

pub(super) struct TraitSlot {
    pub id: u64,
    pub input: Entity<InputState>,
    pub emoji: Option<TypingEmoji>,
    _subscriptions: Vec<Subscription>,
}

pub(super) struct LinkRow {
    pub id: u64,
    pub input: Entity<InputState>,
    _subscription: Subscription,
}

pub(super) struct OpenTraitEmojiPicker {
    pub slot_id: u64,
    pub picker: Entity<EmojiPicker>,
    _subscription: Subscription,
}

pub struct SpaceProfileSettings {
    rest: RestClient,
    client_state: Entity<ClientState>,
    settings: Entity<SettingsState>,
    space_id: String,
    banner: ImageDraft,
    invite_background: ImageDraft,
    banner_color: Option<String>,
    traits: Vec<TraitSlot>,
    new_trait: TraitSlot,
    game_ids: Vec<String>,
    game_search: Entity<InputState>,
    game_search_open: bool,
    links: Vec<LinkRow>,
    show_links: bool,
    trait_emoji_picker: Option<OpenTraitEmojiPicker>,
    trait_slot_bounds: HashMap<u64, BoundsCell>,
    traits_grid_width: Rc<Cell<f32>>,
    games_grid_width: Rc<Cell<f32>>,
    error: Option<String>,
    saving: bool,
    next_id: u64,
    _subscriptions: Vec<Subscription>,
}

pub fn hex_of(color: Hsla) -> String {
    let rgba = Rgba::from(color);
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(rgba.r),
        channel(rgba.g),
        channel(rgba.b)
    )
}

impl SpaceProfileSettings {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        settings: Entity<SettingsState>,
        space_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let game_search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("space:profile.gameSearchPlaceholder"))
        });
        let subscriptions = vec![
            cx.subscribe(
                &game_search,
                |_settings, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.observe(&client_state, |_settings, _state, cx| cx.notify()),
        ];
        let mut next_id = 0;
        let new_trait = Self::make_trait_slot(&mut next_id, None, window, cx);
        let mut page = Self {
            rest,
            client_state,
            settings,
            space_id,
            banner: ImageDraft::default(),
            invite_background: ImageDraft::default(),
            banner_color: None,
            traits: Vec::new(),
            new_trait,
            game_ids: Vec::new(),
            game_search,
            game_search_open: false,
            links: Vec::new(),
            show_links: true,
            trait_emoji_picker: None,
            trait_slot_bounds: HashMap::new(),
            traits_grid_width: Rc::new(Cell::new(0.0)),
            games_grid_width: Rc::new(Cell::new(0.0)),
            error: None,
            saving: false,
            next_id,
            _subscriptions: subscriptions,
        };
        page.reset(window, cx);
        page
    }

    fn space<'state>(&self, cx: &'state App) -> Option<&'state Space> {
        self.client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
    }

    fn make_trait_slot(
        next_id: &mut u64,
        source: Option<&SpaceTrait>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TraitSlot {
        *next_id += 1;
        let id = *next_id;
        let input = cx.new(|cx| {
            let input = InputState::new(cx)
                .with_max_length(mutualzz_client::space_profile::SPACE_TRAIT_MAX_LENGTH);
            if source.is_none() {
                input.with_placeholder(t("space:profile.traitPlaceholder"))
            } else {
                input
            }
        });
        if let Some(source) = source {
            input.update(cx, |input, cx| {
                input.set_content(source.text.clone(), window, cx)
            });
        }
        let focus_handle = input.read(cx).focus_handle(cx);
        let subscriptions = vec![
            cx.subscribe(&input, |_settings, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            }),
            cx.on_blur(&focus_handle, window, move |settings, window, cx| {
                settings.commit_trait(id, window, cx)
            }),
        ];
        TraitSlot {
            id,
            input,
            emoji: source.and_then(|source| source.emoji.clone()),
            _subscriptions: subscriptions,
        }
    }

    fn make_link_row(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) -> LinkRow {
        self.next_id += 1;
        let input = cx.new(|cx| InputState::new(cx).with_placeholder("https://"));
        input.update(cx, |input, cx| {
            input.set_content(url.to_owned(), window, cx)
        });
        let subscription = cx
            .subscribe(&input, |_settings, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            });
        LinkRow {
            id: self.next_id,
            input,
            _subscription: subscription,
        }
    }

    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let space = self.space(cx).cloned().unwrap_or_default();
        self.apply_source(&space, window, cx);
        self.error = None;
        cx.notify();
    }

    fn apply_source(&mut self, source: &Space, window: &mut Window, cx: &mut Context<Self>) {
        self.banner = ImageDraft::default();
        self.invite_background = ImageDraft::default();
        self.banner_color = source.banner_color.clone();
        let mut next_id = self.next_id;
        self.traits = source
            .traits
            .iter()
            .map(|space_trait| Self::make_trait_slot(&mut next_id, Some(space_trait), window, cx))
            .collect();
        self.new_trait = Self::make_trait_slot(&mut next_id, None, window, cx);
        self.next_id = next_id;
        self.game_ids = source.game_ids.clone();
        self.links = Vec::new();
        for link in &source.links {
            let row = self.make_link_row(&link.url, window, cx);
            self.links.push(row);
        }
        self.show_links = source.shows_links();
        self.trait_emoji_picker = None;
        self.game_search_open = false;
    }

    fn trait_values(&self, cx: &App) -> Vec<SpaceTrait> {
        self.traits
            .iter()
            .map(|slot| SpaceTrait {
                text: slot.input.read(cx).text().to_owned(),
                emoji: slot.emoji.clone(),
            })
            .collect()
    }

    fn link_urls(&self, cx: &App) -> Vec<String> {
        self.links
            .iter()
            .map(|row| row.input.read(cx).text().to_owned())
            .collect()
    }

    pub(super) fn duplicate_texts(&self, cx: &App) -> std::collections::HashSet<String> {
        let new_text = self.new_trait.input.read(cx).text().to_owned();
        let mut texts: Vec<String> = self
            .traits
            .iter()
            .map(|slot| slot.input.read(cx).text().to_owned())
            .collect();
        if !new_text.trim().is_empty() {
            texts.push(new_text);
        }
        duplicate_trait_texts(texts.iter().map(String::as_str))
    }

    fn has_changes(&self, space: &Space, cx: &App) -> bool {
        self.banner.is_dirty()
            || self.invite_background.is_dirty()
            || self.banner_color != space.banner_color
            || cleaned_traits(&self.trait_values(cx)) != space.traits
            || self.game_ids != space.game_ids
            || cleaned_links(&self.link_urls(cx)) != space.links
            || self.show_links != space.shows_links()
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let Some(space) = self.space(cx).cloned() else {
            return;
        };
        let traits = cleaned_traits(&self.trait_values(cx));
        let links = cleaned_links(&self.link_urls(cx));
        let banner_path = self.banner.change();
        let invite_background_path = self.invite_background.change();
        let banner_color =
            (self.banner_color != space.banner_color).then(|| self.banner_color.clone());
        let traits = (traits != space.traits).then_some(traits);
        let game_ids = (self.game_ids != space.game_ids).then(|| self.game_ids.clone());
        let links = (links != space.links).then_some(links);
        let show_links = (self.show_links != space.shows_links()).then_some(self.show_links);
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            let request = UpdateSpaceProfileFieldsRequest {
                banner: read_image_change(banner_path)?,
                invite_background: read_image_change(invite_background_path)?,
                banner_color,
                traits,
                game_ids,
                links,
                show_links,
            };
            rest.update_space_profile_fields(&space_id, request).await
        });
        cx.spawn_in(window, async move |settings, cx| {
            let result = task.await;
            let _ = settings.update_in(cx, |settings, window, cx| {
                settings.finish_save(result, window, cx)
            });
        })
        .detach();
    }

    fn finish_save(
        &mut self,
        result: anyhow::Result<Space>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.saving = false;
        match result {
            Ok(updated) => {
                self.apply_source(&updated, window, cx);
                self.client_state.update(cx, |state, cx| {
                    state.update_space(updated);
                    cx.notify();
                });
                self.error = None;
                crate::components::toast::show_success(t("space:profile.updatedSuccess"), cx);
            }
            Err(error) => {
                let message = rest_error(&error)
                    .and_then(|rest_error| {
                        rest_error
                            .errors
                            .first()
                            .map(|field_error| field_error.message.clone())
                            .or_else(|| Some(rest_error.message.clone()))
                    })
                    .filter(|message| !message.is_empty())
                    .unwrap_or_else(|| t("space:profile.genericError"));
                self.error = Some(message.clone());
                crate::components::toast::show_error(message, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn set_banner_color(&mut self, value: &str, cx: &mut Context<Self>) {
        if is_hex_color(value) {
            self.banner_color = Some(value.to_lowercase());
            cx.notify();
        }
    }

    fn preview(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(space) = self.space(cx).cloned() else {
            return div().into_any_element();
        };
        let banner = self.banner.preview(
            self.rest
                .space_banner_url_for(&space.id, space.banner.as_deref())
                .map(|url| url_resource(&url)),
        );
        let links = if self.show_links {
            cleaned_links(&self.link_urls(cx))
        } else {
            Vec::new()
        };
        let props = SpaceProfilePreviewProps {
            id: "space-settings-profile-preview".into(),
            name: space.name.clone(),
            icon_url: self.rest.space_icon_url(&space),
            banner,
            banner_color: self.banner_color.as_deref().and_then(parse_color),
            traits: cleaned_traits(&self.trait_values(cx)),
            game_ids: self.game_ids.clone(),
            links,
            width: Some(px(DEFAULT_PREVIEW_WIDTH)),
        };
        let muted = cx.theme().typography.colors.muted;
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(muted)
                    .child(t("space:profile.preview").to_uppercase()),
            )
            .child(space_profile_preview(props, &self.rest, window, cx))
            .into_any_element()
    }
}

fn read_image_change(change: Option<Option<PathBuf>>) -> anyhow::Result<SpaceImageChange> {
    Ok(match change {
        None => SpaceImageChange::Keep,
        Some(None) => SpaceImageChange::Remove,
        Some(Some(path)) => {
            let (content_type, _format) =
                accepted_type(&path).ok_or_else(|| anyhow::anyhow!("unsupported image type"))?;
            let filename = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("image")
                .to_owned();
            SpaceImageChange::Upload(AvatarFile {
                bytes: std::fs::read(&path)?,
                filename,
                content_type: content_type.to_owned(),
            })
        }
    })
}

impl SpaceProfileSettings {
    pub fn render_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(space) = self.space(cx).cloned() else {
            return div().into_any_element();
        };
        let has_duplicates = !self.duplicate_texts(cx).is_empty();
        if self.has_changes(&space, cx) {
            let save = cx.weak_entity();
            let reset = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving: self.saving,
                    can_save: !has_duplicates,
                    on_save: Rc::new(move |window, cx| {
                        let _ = save.update(cx, |settings, cx| settings.save(window, cx));
                    }),
                    on_reset: Rc::new(move |window, cx| {
                        let _ = reset.update(cx, |settings, cx| settings.reset(window, cx));
                    }),
                },
                cx,
            );
        }
        let danger = cx.theme().colors.danger;
        let sections = vec![
            self.banner_section(&space, cx),
            self.traits_field(window, cx),
            self.games_field(cx),
            self.links_field(cx),
            self.invite_background_section(&space, cx),
        ];
        let preview = self.preview(window, cx);
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_start()
            .gap(theme_spacing(6.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(PAGE_MIN_COLUMN_WIDTH))
                    .gap(theme_spacing(4.0))
                    .children(self.error.clone().map(|error| {
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(danger)
                            .child(error)
                    }))
                    .children(with_dividers(sections, cx)),
            )
            .child(preview)
            .into_any_element()
    }
}

pub(super) fn slot_key(prefix: &str, id: u64) -> SharedString {
    SharedString::from(format!("{prefix}-{id}"))
}
