use gpui::{AnyElement, App, Entity, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_i18n::t;
use mutualzz_protocol::ProfileBlock;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonGroup, ButtonGroupProps, ButtonProps, DividerColor, DividerProps,
    PaperProps, PaperVariant, StyledTypography, Switch, SwitchProps, divider,
};
use mutualzz_ui_core::profile_block_style::supports_profile_block_font;
use mutualzz_ui_core::profile_canvas::is_profile_block_only_me;
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyColor, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::profile::editor::profile_block_appearance_inspector::{
    ALL_SECTIONS, AppearanceChange, AppearanceInspectorProps, AppearanceSection,
    profile_block_appearance_inspector,
};
use crate::components::profile::editor::profile_block_background_color_inspector::profile_block_background_color_inspector;
use crate::components::profile::editor::profile_block_corner_radius_inspector::profile_block_corner_radius_inspector;
use crate::components::profile::editor::profile_block_rotation_inspector::profile_block_rotation_inspector;
use crate::components::profile::editor::profile_block_size_inspector::profile_block_size_inspector;
use crate::components::profile::editor::profile_block_type_inspector::profile_block_type_inspector;
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_embed_inspector::profile_embed_inspector;
use crate::components::profile::editor::profile_inspector_field::InspectorAction;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorField, profile_inspector_field, profile_inspector_group,
};
use crate::components::profile::editor::profile_markdown_field::{
    MarkdownFieldProps, profile_markdown_field,
};
use crate::components::profile::editor::profile_multi_select_panel::{
    MultiSelectProps, profile_multi_select_panel,
};
use crate::components::profile::editor::utils::block_groups::{
    can_group_selection, can_ungroup_selection,
};

const CARD_RADIUS: f32 = 10.0;
const EMPTY_ICON_SIZE: f32 = 28.0;
const EMPTY_ICON_OPACITY: f32 = 0.35;
const EMPTY_TEXT_OPACITY: f32 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockPanelTab {
    #[default]
    Content,
    Layout,
    Style,
    Motion,
}

const BLOCK_PANEL_TABS: [(BlockPanelTab, &str); 4] = [
    (
        BlockPanelTab::Content,
        "settings:profile.inspector.blockTabs.content",
    ),
    (
        BlockPanelTab::Layout,
        "settings:profile.inspector.blockTabs.layout",
    ),
    (
        BlockPanelTab::Style,
        "settings:profile.inspector.blockTabs.style",
    ),
    (
        BlockPanelTab::Motion,
        "settings:profile.inspector.blockTabs.motion",
    ),
];

const VISIBILITY_OPTIONS: [(&str, &str); 3] = [
    ("everyone", "settings:profile.inspector.visibility.everyone"),
    ("friends", "settings:profile.inspector.visibility.friends"),
    ("nobody", "settings:profile.inspector.visibility.nobody"),
];

fn setting_card(cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .gap(theme_spacing(2.5))
    .p(theme_spacing(1.5))
    .rounded(px(CARD_RADIUS))
}

fn tab_buttons(state: &Entity<ProfileEditorState>, active: BlockPanelTab) -> AnyElement {
    BLOCK_PANEL_TABS
        .iter()
        .map(|(tab, label)| {
            let tab = *tab;
            let tab_state = state.clone();
            Button::new(
                SharedString::from(format!("inspector-tab-{label}")),
                t(label),
                ButtonProps {
                    color: Color::Neutral.into(),
                    size: SizeValue::Size(Size::Sm),
                    selected: active == tab,
                    full_width: true,
                    expand: true,
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                tab_state.update(cx, |state, cx| {
                    state.block_tab = tab;
                    cx.notify();
                });
            })
        })
        .fold(
            ButtonGroup::new(ButtonGroupProps {
                color: Color::Neutral.into(),
                full_width: true,
                ..ButtonGroupProps::default()
            }),
            |group, button| group.item(button),
        )
        .into_any_element()
}

fn visibility_field(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    cx: &App,
) -> AnyElement {
    let current = if is_profile_block_only_me(block.hidden, block.visibility.as_deref()) {
        "nobody".to_owned()
    } else {
        block
            .visibility
            .clone()
            .unwrap_or_else(|| "everyone".to_owned())
    };
    let group = VISIBILITY_OPTIONS
        .iter()
        .map(|(visibility, label)| {
            let visibility = *visibility;
            let visibility_state = state.clone();
            Button::new(
                SharedString::from(format!("inspector-visibility-{visibility}")),
                t(label),
                ButtonProps {
                    color: Color::Neutral.into(),
                    size: SizeValue::Size(Size::Sm),
                    selected: current == visibility,
                    full_width: true,
                    expand: true,
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                visibility_state.update(cx, |state, cx| {
                    state.update_selected_block(cx, |block| {
                        block.hidden = None;
                        block.visibility =
                            (visibility != "everyone").then(|| visibility.to_owned());
                    });
                });
            })
        })
        .fold(
            ButtonGroup::new(ButtonGroupProps {
                color: Color::Neutral.into(),
                full_width: true,
                ..ButtonGroupProps::default()
            }),
            |group, button| group.item(button),
        );
    profile_inspector_field(
        InspectorField::new(
            "inspector-visibility",
            t("settings:profile.inspector.visibility.title"),
        )
        .hint(t("settings:profile.inspector.visibility.hint")),
        Some(group.into_any_element()),
        cx,
    )
}

fn hide_on_desktop_field(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    cx: &App,
) -> AnyElement {
    let switch_state = state.clone();
    let switch = Switch::new(
        "inspector-hide-on-desktop",
        SwitchProps {
            size: SizeValue::Size(Size::Sm),
            checked: block.hidden_on_desktop == Some(true),
            ..SwitchProps::default()
        },
    )
    .on_change(move |checked, _window, cx| {
        switch_state.update(cx, |state, cx| {
            state.update_selected_block(cx, |block| {
                block.hidden_on_desktop = checked.then_some(true);
            });
        });
    });
    profile_inspector_field(
        InspectorField::new(
            "inspector-hide-on-desktop",
            t("settings:profile.inspector.hideOnDesktop"),
        )
        .hint(t("settings:profile.inspector.hideOnDesktopHint"))
        .value(switch),
        None,
        cx,
    )
}

fn block_actions(state: &Entity<ProfileEditorState>) -> AnyElement {
    let forward_state = state.clone();
    let back_state = state.clone();
    let delete_state = state.clone();
    let action_button = |id: &'static str, label: &str, color: Color, icon: IconName| {
        Button::new(
            id,
            label,
            ButtonProps {
                color: color.into(),
                size: SizeValue::Size(Size::Sm),
                ..ButtonProps::default()
            },
        )
        .start_decorator(Icon::new(icon))
    };
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(1.0))
        .child(
            action_button(
                "inspector-forward",
                &t("settings:profile.inspector.forward"),
                Color::Neutral,
                IconName::ArrowUp,
            )
            .on_click(move |_event, _window, cx| {
                forward_state.update(cx, |state, cx| state.layer_selected_block(true, cx));
            }),
        )
        .child(
            action_button(
                "inspector-back",
                &t("settings:profile.inspector.back"),
                Color::Neutral,
                IconName::ArrowDown,
            )
            .on_click(move |_event, _window, cx| {
                back_state.update(cx, |state, cx| state.layer_selected_block(false, cx));
            }),
        )
        .child(
            action_button(
                "inspector-delete",
                &t("settings:profile.inspector.delete"),
                Color::Danger,
                IconName::Trash,
            )
            .on_click(move |_event, _window, cx| {
                delete_state.update(cx, |state, cx| state.delete_selected_block(cx));
            }),
        )
        .into_any_element()
}

fn editor_owner_id(state: &Entity<ProfileEditorState>, cx: &App) -> Option<String> {
    state
        .read(cx)
        .client_state
        .as_ref()
        .and_then(|client_state| client_state.read(cx).current_user.as_ref())
        .map(|user| user.id.clone())
}

fn appearance_change(state: &Entity<ProfileEditorState>) -> AppearanceChange {
    let state = state.clone();
    std::rc::Rc::new(move |patch, _window, cx| {
        state.update(cx, |state, cx| state.update_selected_appearance(patch, cx));
    })
}

fn appearance_section(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    sections: &[AppearanceSection],
    cx: &App,
) -> AnyElement {
    profile_block_appearance_inspector(
        AppearanceInspectorProps {
            id: SharedString::from(format!("inspector-appearance-{:?}", sections)),
            sections: sections.to_vec(),
            block_types: vec![block.content.type_name().to_owned()],
            appearance: block.appearance.clone(),
            on_change: appearance_change(state),
            rest: state.read(cx).rest().clone(),
            owner_id: editor_owner_id(state, cx),
        },
        cx,
    )
}

const BANNER_HEIGHT_DEFAULT: f64 = 58.0;
const BANNER_HEIGHT_MIN: f64 = 35.0;
const BANNER_HEIGHT_MAX: f64 = 75.0;
const BANNER_FOCUS_DEFAULT: f64 = 50.0;
const TEXT_MAX_LENGTH: usize = 2000;

#[derive(Clone, Copy)]
enum HeaderField {
    BannerHeight,
    BannerFocus,
}

fn set_header_field(
    state: &Entity<ProfileEditorState>,
    field: HeaderField,
    value: Option<f64>,
    cx: &mut App,
) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| {
            if let mutualzz_protocol::ProfileBlockContent::Header {
                banner_height,
                banner_focus_y,
            } = &mut block.content
            {
                match field {
                    HeaderField::BannerHeight => *banner_height = value,
                    HeaderField::BannerFocus => *banner_focus_y = value,
                }
            }
        });
    });
}

fn header_slider_field(
    state: &Entity<ProfileEditorState>,
    field: HeaderField,
    stored: Option<f64>,
    cx: &App,
) -> AnyElement {
    let (id, label, default, min, max, hint) = match field {
        HeaderField::BannerHeight => (
            "inspector-banner-height",
            t("settings:profile.inspector.bannerHeight"),
            BANNER_HEIGHT_DEFAULT,
            BANNER_HEIGHT_MIN,
            BANNER_HEIGHT_MAX,
            Some(t("settings:profile.inspector.headerSizeHint")),
        ),
        HeaderField::BannerFocus => (
            "inspector-banner-focus",
            t("settings:profile.inspector.bannerCropPosition"),
            BANNER_FOCUS_DEFAULT,
            0.0,
            100.0,
            None,
        ),
    };
    let value = stored.unwrap_or(default);
    let reset_state = state.clone();
    let on_reset: Option<InspectorAction> = stored.is_some().then(|| {
        std::rc::Rc::new(move |_window: &mut gpui::Window, cx: &mut App| {
            set_header_field(&reset_state, field, None, cx)
        }) as InspectorAction
    });
    let change_state = state.clone();
    let mut inspector_field = InspectorField::new(id, label)
        .value(format!("{value}%"))
        .on_reset(on_reset);
    if let Some(hint) = hint {
        inspector_field = inspector_field.hint(hint);
    }
    profile_inspector_field(
        inspector_field,
        Some(
            mutualzz_ui::Slider::new(
                SharedString::from(format!("{id}-slider")),
                mutualzz_ui::SliderProps {
                    min: min as f32,
                    max: max as f32,
                    value_label_display: mutualzz_ui::SliderValueLabelDisplay::Auto,
                    ..mutualzz_ui::SliderProps::default()
                },
                value as f32,
            )
            .value_label_format(|value| format!("{value}%").into())
            .on_change(move |value, _window, cx| {
                set_header_field(&change_state, field, Some(f64::from(value)), cx)
            })
            .into_any_element(),
        ),
        cx,
    )
}

const PREVIEW_HEIGHT: f32 = 120.0;
const PREVIEW_RADIUS: f32 = 8.0;
const NEUTRAL_SOFT_ALPHA: u8 = 10;
const STICKER_PREVIEW_SIZE: u32 = 256;
const STICKER_PLACEHOLDER_OPACITY: f32 = 0.45;
const STICKER_PLACEHOLDER_ICON_SIZE: f32 = 28.0;

fn sticker_preview(
    expression_id: &str,
    rest: &mutualzz_client::RestClient,
    cx: &App,
) -> AnyElement {
    let expression_id = expression_id.trim();
    let sticker = (!expression_id.is_empty())
        .then(|| crate::stores::expression_store::peek(expression_id, cx))
        .flatten();
    let neutral_soft = mutualzz_ui_core::with_alpha(cx.theme().colors.neutral, NEUTRAL_SOFT_ALPHA);
    div()
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(px(PREVIEW_HEIGHT))
        .rounded(px(PREVIEW_RADIUS))
        .overflow_hidden()
        .when(expression_id.is_empty(), |preview| preview.bg(neutral_soft))
        .child(match sticker {
            Some(sticker) => gpui::img(rest.sticker_url(&sticker, STICKER_PREVIEW_SIZE))
                .rounded(px(PREVIEW_RADIUS))
                .size_full()
                .object_fit(gpui::ObjectFit::Contain)
                .into_any_element(),
            None => div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(0.75))
                .opacity(STICKER_PLACEHOLDER_OPACITY)
                .child(
                    Icon::new(IconName::Sticker)
                        .weight(gpui_phosphor::Weight::Fill)
                        .size(px(STICKER_PLACEHOLDER_ICON_SIZE)),
                )
                .child(div().typography(TypographyLevel::BodyXs).child(
                    if expression_id.is_empty() {
                        t("settings:profile.inspector.chooseSticker")
                    } else {
                        t("settings:profile.blocks.stickerUnavailable")
                    },
                ))
                .into_any_element(),
        })
        .into_any_element()
}

fn image_content(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    rest: &mutualzz_client::RestClient,
    cx: &App,
) -> Vec<AnyElement> {
    let mutualzz_protocol::ProfileBlockContent::Image {
        src,
        object_fit,
        focus_x,
        focus_y,
        zoom,
        ..
    } = &block.content
    else {
        return Vec::new();
    };
    let src = src.as_str();
    use mutualzz_client::profile::image::{
        is_profile_image_cdn_hash, resolve_profile_image_block_url,
    };
    let snapshot = state.read(cx);
    let owner_id = snapshot
        .client_state
        .as_ref()
        .and_then(|client_state| client_state.read(cx).current_user.as_ref())
        .map(|user| user.id.clone())
        .unwrap_or_default();
    let uploading = snapshot.uploading_block_asset
        == Some(crate::components::profile::editor::profile_asset_upload::BlockAsset::Image);
    let preview_url = resolve_profile_image_block_url(src, |hash, animated| {
        rest.profile_block_image_url(&owner_id, hash, animated)
    });
    let neutral_soft = mutualzz_ui_core::with_alpha(cx.theme().colors.neutral, NEUTRAL_SOFT_ALPHA);
    let input_value = if !src.is_empty() && !is_profile_image_cdn_hash(src) {
        src.to_owned()
    } else {
        String::new()
    };
    let src_state = state.clone();
    let upload_state = state.clone();
    let gif_state = state.clone();
    let mut children = Vec::new();
    let croppable =
        mutualzz_client::profile::image::is_profile_image_croppable(object_fit.as_deref());
    if let Some(preview_url) = preview_url.clone().filter(|_| croppable) {
        children.push(
            crate::components::profile::editor::profile_image_crop_inspector::ProfileImageCropInspector::new(
                state,
                preview_url,
                mutualzz_client::profile::image::ProfileImageCrop::from_block(*focus_x, *focus_y, *zoom),
                (block.width, block.height),
            )
            .into_any_element(),
        );
    }
    if let Some(preview_url) = preview_url.filter(|_| !croppable) {
        children.push(
            div()
                .flex()
                .w_full()
                .max_h(px(PREVIEW_HEIGHT))
                .h(px(PREVIEW_HEIGHT))
                .rounded(px(PREVIEW_RADIUS))
                .overflow_hidden()
                .bg(neutral_soft)
                .child(
                    crate::components::profile::blocks::media::ProfileMedia::new(
                        "inspector-image-preview",
                        preview_url,
                    )
                    .rounded(px(PREVIEW_RADIUS))
                    .size_full()
                    .object_fit(gpui::ObjectFit::Contain),
                )
                .into_any_element(),
        );
    }
    children.push(
        crate::components::controlled_input::ControlledInput::new(
            "inspector-image-src",
            crate::components::controlled_input::ControlledInputKind::Single(
                mutualzz_ui::InputProps::default(),
            ),
        )
        .value(input_value)
        .placeholder(if src.is_empty() {
            t("settings:profile.inspector.imageUrl")
        } else {
            t("settings:profile.inspector.imageUploaded")
        })
        .on_change(move |value, _window, cx| {
            src_state.update(cx, |state, cx| {
                state.update_selected_block(cx, |block| {
                    crate::components::profile::editor::profile_image_crop_inspector::set_image_src(
                        &mut block.content,
                        value.to_string(),
                    );
                });
            });
        })
        .into_any_element(),
    );
    children.push(
        div()
            .flex()
            .flex_row()
            .flex_1()
            .gap(theme_spacing(1.25))
            .child(
                Button::new(
                    "inspector-upload-image",
                    t("settings:profile.inspector.uploadImage"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        loading: uploading,
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::Upload).weight(gpui_phosphor::Weight::Fill))
                .on_click(move |_event, _window, cx| {
                    upload_state.update(cx, |state, cx| {
                        state.pick_block_asset(
                            crate::components::profile::editor::profile_asset_upload::BlockAsset::Image,
                            cx,
                        )
                    });
                }),
            )
            .child(
                Button::new(
                    "inspector-choose-gif",
                    t("settings:profile.inspector.chooseGif"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::Gif).weight(gpui_phosphor::Weight::Fill))
                .on_click(move |_event, _window, cx| {
                    gif_state.update(cx, |state, cx| state.open_gif_picker(
                        crate::components::profile::editor::profile_picker_modal::GifTarget::ImageSrc,
                        cx,
                    ));
                }),
            )
            .into_any_element(),
    );
    children
}

struct MusicFields {
    title: Option<String>,
    artists: Option<String>,
    image: Option<String>,
    track: Option<serde_json::Value>,
    youtube_url: Option<String>,
    audio_hash: Option<String>,
    spotify_url: Option<String>,
}

fn update_music(
    state: &Entity<ProfileEditorState>,
    cx: &mut App,
    change: impl FnOnce(&mut MusicFieldsMut<'_>),
) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| {
            if let mutualzz_protocol::ProfileBlockContent::Music {
                title,
                artists,
                image,
                youtube_url,
                audio_hash,
                track,
                spotify_url,
                ..
            } = &mut block.content
            {
                change(&mut MusicFieldsMut {
                    title,
                    artists,
                    image,
                    youtube_url,
                    audio_hash,
                    track,
                    spotify_url,
                });
            }
        });
    });
}

struct MusicFieldsMut<'block> {
    title: &'block mut Option<String>,
    artists: &'block mut Option<String>,
    image: &'block mut Option<String>,
    youtube_url: &'block mut Option<String>,
    audio_hash: &'block mut Option<String>,
    track: &'block mut Option<serde_json::Value>,
    spotify_url: &'block mut Option<String>,
}

fn status_row(
    id: &'static str,
    label: &str,
    ellipsis: bool,
    on_remove: impl Fn(&mut App) + 'static,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .flex_1()
                .opacity(0.8)
                .when(ellipsis, |text| {
                    text.overflow_hidden().text_ellipsis().whitespace_nowrap()
                })
                .child(label.to_owned()),
        )
        .child(
            Button::new(
                id,
                t("settings:profile.remove"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| on_remove(cx)),
        )
        .into_any_element()
}

fn music_text_input(
    state: &Entity<ProfileEditorState>,
    id: &'static str,
    value: Option<String>,
    placeholder: &str,
    apply: fn(&mut MusicFieldsMut<'_>, Option<String>),
) -> AnyElement {
    let input_state = state.clone();
    crate::components::controlled_input::ControlledInput::new(
        id,
        crate::components::controlled_input::ControlledInputKind::Single(
            mutualzz_ui::InputProps::default(),
        ),
    )
    .value(value.unwrap_or_default())
    .placeholder(placeholder)
    .on_change(move |text, _window, cx| {
        let next = (!text.is_empty()).then(|| text.to_string());
        update_music(&input_state, cx, |fields| apply(fields, next));
    })
    .into_any_element()
}

fn music_content(
    state: &Entity<ProfileEditorState>,
    fields: MusicFields,
    cx: &App,
) -> Vec<AnyElement> {
    use crate::components::profile::editor::profile_asset_upload::BlockAsset;
    if fields.audio_hash.is_some() {
        let remove_state = state.clone();
        return vec![
            status_row(
                "inspector-music-mp3-remove",
                &t("settings:profile.inspector.mp3Uploaded"),
                false,
                move |cx| {
                    update_music(&remove_state, cx, |music| {
                        *music.audio_hash = None;
                        *music.title = None;
                        *music.artists = None;
                        *music.image = None;
                    });
                },
            ),
            crate::components::profile::editor::profile_inspector_field::inspector_field_label(t(
                "settings:profile.inspector.trackInfo",
            )),
            music_text_input(
                state,
                "inspector-music-title",
                fields.title,
                &t("settings:profile.inspector.songTitle"),
                |music, value| *music.title = value,
            ),
            music_text_input(
                state,
                "inspector-music-artists",
                fields.artists,
                &t("settings:profile.inspector.artists"),
                |music, value| *music.artists = value,
            ),
            music_text_input(
                state,
                "inspector-music-image",
                fields.image,
                &t("settings:profile.inspector.coverImageUrlOptional"),
                |music, value| *music.image = value,
            ),
        ];
    }
    if fields.spotify_url.is_some() {
        let remove_state = state.clone();
        return vec![status_row(
            "inspector-music-spotify-remove",
            &t("settings:profile.inspector.spotifyLinked"),
            true,
            move |cx| update_music(&remove_state, cx, |music| *music.spotify_url = None),
        )];
    }
    if fields.youtube_url.is_some() {
        let remove_state = state.clone();
        return vec![status_row(
            "inspector-music-youtube-remove",
            &t("settings:profile.inspector.youtubeLinked"),
            true,
            move |cx| update_music(&remove_state, cx, |music| *music.youtube_url = None),
        )];
    }
    let track = fields.track.as_ref().and_then(|track| {
        serde_json::from_value::<mutualzz_client::profile::music::MusicTrack>(track.clone()).ok()
    });
    let has_track = fields.track.is_some();
    let mut children = vec![
        crate::components::profile::editor::profile_block_music_picker::profile_music_picker(
            state,
            crate::components::profile::editor::profile_block_music_picker::MusicPickerTarget::Block,
            track,
            cx,
        ),
    ];
    if !has_track {
        let youtube_state = state.clone();
        let upload_state = state.clone();
        let uploading = state.read(cx).uploading_block_asset == Some(BlockAsset::Music);
        children.push(
            crate::components::controlled_input::ControlledInput::new(
                "inspector-music-youtube",
                crate::components::controlled_input::ControlledInputKind::Single(
                    mutualzz_ui::InputProps::default(),
                ),
            )
            .placeholder(t("settings:profile.inspector.youtubeLink"))
            .on_change(move |text, _window, cx| {
                let value = text.trim().to_owned();
                if value.is_empty() {
                    return;
                }
                update_music(&youtube_state, cx, |music| {
                    *music.youtube_url = Some(value);
                    *music.audio_hash = None;
                    *music.spotify_url = None;
                });
            })
            .into_any_element(),
        );
        children.push(spotify_link_input(state, cx));
        children.push(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.0))
                .child(
                    Button::new(
                        "inspector-music-upload",
                        t("settings:profile.inspector.uploadMp3"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            loading: uploading,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        upload_state.update(cx, |state, cx| {
                            state.pick_block_asset(BlockAsset::Music, cx)
                        });
                    }),
                )
                .into_any_element(),
        );
        children.push(
            div()
                .typography(TypographyLevel::BodyXs)
                .opacity(0.55)
                .line_height(gpui::relative(1.4))
                .child(t("settings:profile.inspector.blockMusicHint"))
                .into_any_element(),
        );
    }
    children
}

fn spotify_link_input(state: &Entity<ProfileEditorState>, cx: &App) -> AnyElement {
    let draft = state.read(cx).spotify_link_draft.clone();
    let trimmed = draft.trim();
    let invalid =
        !trimmed.is_empty() && mutualzz_client::profile::music::spotify_track_id(trimmed).is_none();
    let input_state = state.clone();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(
            crate::components::controlled_input::ControlledInput::new(
                "inspector-music-spotify",
                crate::components::controlled_input::ControlledInputKind::Single(
                    mutualzz_ui::InputProps {
                        color: if invalid {
                            Color::Danger.into()
                        } else {
                            mutualzz_ui::InputProps::default().color
                        },
                        ..mutualzz_ui::InputProps::default()
                    },
                ),
            )
            .value(draft)
            .placeholder(t("settings:profile.inspector.spotifyLink"))
            .on_change(move |text, _window, cx| {
                let next = text.to_string();
                let spotify_url = mutualzz_client::profile::music::spotify_track_id(&next)
                    .map(|track_id| mutualzz_client::profile::music::spotify_track_url(&track_id));
                input_state.update(cx, |state, cx| {
                    state.spotify_link_draft = if spotify_url.is_some() {
                        String::new()
                    } else {
                        next
                    };
                    cx.notify();
                });
                if let Some(spotify_url) = spotify_url {
                    update_music(&input_state, cx, |music| {
                        *music.spotify_url = Some(spotify_url);
                        *music.youtube_url = None;
                        *music.audio_hash = None;
                        *music.track = None;
                    });
                }
            }),
        )
        .when(invalid, |field| {
            field.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(cx.theme().colors.danger)
                    .child(t("settings:profile.inspector.spotifyLinkInvalid")),
            )
        })
        .into_any_element()
}

const DRAW_PREVIEW_HEIGHT: f32 = 80.0;
const DRAW_DEFAULT_BACKGROUND: &str = "#1a1a2e";

fn draw_content(
    state: &Entity<ProfileEditorState>,
    svg_data: Option<String>,
    background_color: Option<String>,
    cx: &App,
) -> AnyElement {
    let has_drawing = svg_data.is_some();
    let open_state = state.clone();
    let background = mutualzz_ui_core::parse_css_color(
        background_color
            .as_deref()
            .unwrap_or(DRAW_DEFAULT_BACKGROUND),
    );
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(match svg_data {
            Some(svg) => div()
                .flex()
                .h(px(DRAW_PREVIEW_HEIGHT))
                .rounded(px(PREVIEW_RADIUS))
                .overflow_hidden()
                .when_some(background, |preview, background| preview.bg(background))
                .child(crate::components::profile::blocks::draw::SvgContain {
                    id: "inspector-draw-preview".into(),
                    svg,
                    radius: px(0.0),
                })
                .into_any_element(),
            None => div()
                .typography(TypographyLevel::BodyXs)
                .text_color(cx.theme().typography.colors.muted)
                .text_center()
                .child(t("settings:profile.inspector.noDrawingYet"))
                .into_any_element(),
        })
        .child(
            Button::new(
                "inspector-open-draw",
                if has_drawing {
                    t("settings:profile.inspector.editDrawing")
                } else {
                    t("settings:profile.inspector.openDrawingEditor")
                },
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Primary.into(),
                    full_width: true,
                    ..ButtonProps::default()
                },
            )
            .start_decorator(Icon::new(IconName::PencilSimple).weight(gpui_phosphor::Weight::Fill))
            .on_click(move |_event, _window, cx| {
                open_state.update(cx, |state, cx| state.open_draw_editor(cx));
            }),
        )
        .into_any_element()
}

fn content_tab(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    cx: &App,
) -> Vec<AnyElement> {
    let rest = state.read(cx).rest().clone();
    let mut children = Vec::new();
    match &block.content {
        mutualzz_protocol::ProfileBlockContent::Header {
            banner_height,
            banner_focus_y,
        } => {
            children.push(header_slider_field(
                state,
                HeaderField::BannerHeight,
                *banner_height,
                cx,
            ));
            children.push(header_slider_field(
                state,
                HeaderField::BannerFocus,
                *banner_focus_y,
                cx,
            ));
        }
        mutualzz_protocol::ProfileBlockContent::Text { content } => {
            let text_state = state.clone();
            children.push(profile_markdown_field(
                MarkdownFieldProps {
                    id: "inspector-text-content".into(),
                    value: content.clone(),
                    placeholder: t("settings:profile.inspector.writeSomething").into(),
                    max_length: Some(TEXT_MAX_LENGTH),
                    focus_request: None,
                    min_height: 30.0,
                },
                &rest,
                move |next, _window, cx| {
                    text_state.update(cx, |state, cx| {
                        state.update_selected_block(cx, |block| {
                            if let mutualzz_protocol::ProfileBlockContent::Text { content } =
                                &mut block.content
                            {
                                *content = next;
                            }
                        });
                    });
                },
            ));
        }
        mutualzz_protocol::ProfileBlockContent::Music {
            title,
            artists,
            image,
            track,
            youtube_url,
            audio_hash,
            spotify_url,
            ..
        } => {
            children.extend(music_content(
                state,
                MusicFields {
                    title: title.clone(),
                    artists: artists.clone(),
                    image: image.clone(),
                    track: track.clone(),
                    youtube_url: youtube_url.clone(),
                    audio_hash: audio_hash.clone(),
                    spotify_url: spotify_url.clone(),
                },
                cx,
            ));
        }
        mutualzz_protocol::ProfileBlockContent::Image { .. } => {
            children.extend(image_content(state, block, &rest, cx));
        }
        mutualzz_protocol::ProfileBlockContent::Draw { svg_data, .. } => {
            children.push(draw_content(
                state,
                svg_data.clone().filter(|svg| !svg.is_empty()),
                block.background_color.clone(),
                cx,
            ));
        }
        mutualzz_protocol::ProfileBlockContent::Gallery { images, layout } => {
            let owner_id = state
                .read(cx)
                .client_state
                .as_ref()
                .and_then(|client_state| client_state.read(cx).current_user.as_ref())
                .map(|user| user.id.clone())
                .unwrap_or_default();
            children.push(
                crate::components::profile::editor::profile_gallery_inspector::profile_gallery_inspector(
                    state,
                    images,
                    layout.as_deref(),
                    &owner_id,
                    cx,
                ),
            );
        }
        mutualzz_protocol::ProfileBlockContent::Sticker { expression_id } => {
            children.push(sticker_preview(expression_id, &rest, cx));
            let picker_state = state.clone();
            children.push(
                Button::new(
                    "inspector-choose-sticker",
                    if expression_id.trim().is_empty() {
                        t("settings:profile.inspector.chooseSticker")
                    } else {
                        t("settings:profile.inspector.changeSticker")
                    },
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::Sticker).weight(gpui_phosphor::Weight::Fill))
                .on_click(move |_event, _window, cx| {
                    picker_state.update(cx, |state, cx| state.open_sticker_picker(cx));
                })
                .into_any_element(),
            );
        }
        _ => {}
    }
    children.extend(profile_embed_inspector(state, block, cx));
    children.extend(profile_block_type_inspector(state, block, &rest, cx));
    children
}

fn tab_content(
    state: &Entity<ProfileEditorState>,
    block: &ProfileBlock,
    tab: BlockPanelTab,
    cx: &App,
) -> Vec<AnyElement> {
    let type_name = block.content.type_name();
    match tab {
        BlockPanelTab::Content => content_tab(state, block, cx),
        BlockPanelTab::Layout => profile_block_size_inspector(state, block, cx)
            .into_iter()
            .chain(profile_block_rotation_inspector(state, block, cx))
            .chain([appearance_section(
                state,
                block,
                &[AppearanceSection::Layout],
                cx,
            )])
            .collect(),
        BlockPanelTab::Style => vec![
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(3.0))
                .when(supports_profile_block_font(type_name), |style| {
                    style.child(profile_inspector_group(
                        t("settings:profile.inspector.styleGroups.text"),
                        vec![appearance_section(
                            state,
                            block,
                            &[AppearanceSection::Text],
                            cx,
                        )],
                        cx,
                    ))
                })
                .child(profile_inspector_group(
                    t("settings:profile.inspector.styleGroups.fill"),
                    profile_block_background_color_inspector(state, block, cx)
                        .into_iter()
                        .chain([appearance_section(
                            state,
                            block,
                            &[AppearanceSection::Fill],
                            cx,
                        )])
                        .collect(),
                    cx,
                ))
                .child(profile_inspector_group(
                    t("settings:profile.inspector.styleGroups.shape"),
                    vec![
                        profile_block_corner_radius_inspector(state, block, cx),
                        appearance_section(state, block, &[AppearanceSection::Shape], cx),
                    ],
                    cx,
                ))
                .child(profile_inspector_group(
                    t("settings:profile.inspector.styleGroups.effects"),
                    vec![appearance_section(
                        state,
                        block,
                        &[AppearanceSection::Effects],
                        cx,
                    )],
                    cx,
                ))
                .child(appearance_section(
                    state,
                    block,
                    &[AppearanceSection::Reset],
                    cx,
                ))
                .into_any_element(),
        ],
        BlockPanelTab::Motion => vec![appearance_section(
            state,
            block,
            &[AppearanceSection::Motion],
            cx,
        )],
    }
}

pub fn profile_block_inspector(state: &Entity<ProfileEditorState>, cx: &App) -> AnyElement {
    let snapshot = state.read(cx);
    let selected_ids = snapshot.selected_block_ids.clone();
    let blocks = snapshot
        .draft()
        .map(|draft| draft.blocks.clone())
        .unwrap_or_default();
    let content = if selected_ids.len() > 1 {
        let selected_blocks: Vec<&ProfileBlock> = blocks
            .iter()
            .filter(|block| selected_ids.contains(&block.id))
            .collect();
        let style_section = profile_block_appearance_inspector(
            AppearanceInspectorProps {
                id: "inspector-appearance-multi".into(),
                sections: ALL_SECTIONS.to_vec(),
                block_types: selected_blocks
                    .iter()
                    .map(|block| block.content.type_name().to_owned())
                    .collect(),
                appearance: selected_blocks
                    .first()
                    .and_then(|block| block.appearance.clone()),
                on_change: appearance_change(state),
                rest: state.read(cx).rest().clone(),
                owner_id: editor_owner_id(state, cx),
            },
            cx,
        );
        profile_multi_select_panel(
            state,
            MultiSelectProps {
                selected_count: selected_ids.len(),
                can_group: can_group_selection(&blocks, &selected_ids),
                can_ungroup: can_ungroup_selection(&blocks, &selected_ids),
                style_section,
            },
            cx,
        )
    } else if let Some(block) = snapshot.selected_block() {
        let tab = snapshot.block_tab;
        setting_card(cx)
            .child(tab_buttons(state, tab))
            .children(tab_content(state, &block, tab, cx))
            .child(divider(
                DividerProps {
                    line_color: DividerColor::Typography(TypographyColor::Muted),
                    ..DividerProps::default()
                },
                cx,
            ))
            .child(visibility_field(state, &block, cx))
            .child(hide_on_desktop_field(state, &block, cx))
            .child(block_actions(state))
            .into_any_element()
    } else {
        paper(
            PaperProps {
                variant: PaperVariant::Soft,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .items_center()
        .gap(theme_spacing(1.25))
        .p(theme_spacing(2.0))
        .rounded(px(CARD_RADIUS))
        .child(
            Icon::new(IconName::CursorClick)
                .size(px(EMPTY_ICON_SIZE))
                .color(
                    cx.theme()
                        .typography
                        .colors
                        .primary
                        .opacity(EMPTY_ICON_OPACITY),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .opacity(EMPTY_TEXT_OPACITY)
                .text_center()
                .child(t("settings:profile.inspector.clickBlockToEdit")),
        )
        .into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.5))
        .child(content)
        .into_any_element()
}
