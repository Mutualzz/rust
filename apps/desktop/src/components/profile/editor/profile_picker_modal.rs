use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, AnyView, App, Entity, FontWeight, Subscription, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{IconButton, IconButtonProps, Modal, PaperProps, StyledTypography};
use mutualzz_ui_core::{
    OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, theme_spacing,
};

use crate::components::expression::gif_picker::{GifPicker, GifPickerEvent};
use crate::components::expression::sticker_picker::{StickerPicker, StickerPickerEvent};
use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;

const MODAL_RADIUS: f32 = 16.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const MODAL_WIDTH: f32 = 420.0;
const DRAW_MODAL_WIDTH: f32 = 600.0;
const MODAL_WIDTH_FRACTION: f32 = 0.92;
const MODAL_MAX_HEIGHT: f32 = 720.0;
const MODAL_MAX_HEIGHT_FRACTION: f32 = 0.85;
const BODY_HEIGHT: f32 = 520.0;
const BODY_HEIGHT_FRACTION: f32 = 0.55;
const TITLE_ICON_SIZE: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GifTarget {
    ImageSrc,
    GalleryAppend,
}

pub struct PickerModal {
    title: String,
    icon: IconName,
    width: f32,
    fixed_body: bool,
    view: AnyView,
    _subscription: Subscription,
}

impl ProfileEditorState {
    pub(crate) fn open_sticker_picker(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(client_state) = self.client_state.clone() else {
            return;
        };
        let rest = self.rest().clone();
        let picker = cx.new(|cx| StickerPicker::new(client_state, rest, cx));
        let subscription = cx.subscribe(&picker, |state, _picker, event, cx| {
            let StickerPickerEvent::Selected(sticker) = event;
            let sticker_id = sticker.id.clone();
            state.update_selected_block(cx, |block| {
                if let mutualzz_protocol::ProfileBlockContent::Sticker { expression_id } =
                    &mut block.content
                {
                    *expression_id = sticker_id;
                }
            });
            state.picker_modal = None;
            cx.notify();
        });
        self.picker_modal = Some(PickerModal {
            title: t("settings:profile.inspector.chooseSticker"),
            icon: IconName::Sticker,
            width: MODAL_WIDTH,
            fixed_body: true,
            view: picker.into(),
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(crate) fn open_gif_picker(&mut self, target: GifTarget, cx: &mut gpui::Context<Self>) {
        let rest = self.rest().clone();
        let picker = cx.new(|cx| GifPicker::new(rest, cx));
        let subscription = cx.subscribe(&picker, move |state, _picker, event, cx| match event {
            GifPickerEvent::Selected(gif) => {
                let next_src = mutualzz_client::profile::image::resolve_gif_image_block_src(
                    &gif.url,
                    &gif.preview,
                );
                match target {
                    GifTarget::ImageSrc => state.update_selected_block(cx, |block| {
                        if let mutualzz_protocol::ProfileBlockContent::Image { src, .. } =
                            &mut block.content
                        {
                            *src = next_src;
                        }
                    }),
                    GifTarget::GalleryAppend => state.append_gallery_src(next_src, cx),
                }
                state.picker_modal = None;
                cx.notify();
            }
            GifPickerEvent::ToggleFavorite(entry) => {
                let Some(patch_messages) = state.patch_messages.clone() else {
                    return;
                };
                let current = crate::stores::account_settings_store::messages(cx)
                    .favorite_gifs
                    .clone();
                let next = mutualzz_client::toggle_favorite_gif(&current, entry);
                patch_messages(
                    mutualzz_protocol::MessagePreferencesPatch {
                        favorite_gifs: Some(next),
                        ..mutualzz_protocol::MessagePreferencesPatch::default()
                    },
                    cx,
                );
            }
        });
        self.picker_modal = Some(PickerModal {
            title: t("settings:profile.inspector.chooseGif"),
            icon: IconName::Gif,
            width: MODAL_WIDTH,
            fixed_body: true,
            view: picker.into(),
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(crate) fn open_draw_editor(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(block) = self.selected_block() else {
            return;
        };
        let mutualzz_protocol::ProfileBlockContent::Draw { paths, .. } = &block.content else {
            return;
        };
        let paths = paths.clone();
        let background = block.background_color.clone();
        let editor = cx.new(|_cx| {
            crate::components::profile::editor::profile_draw_block_editor::ProfileDrawEditor::new(
                paths.as_deref(),
                background.as_deref(),
            )
        });
        let subscription = cx.subscribe(
            &editor,
            |state,
             _editor,
             applied: &crate::components::profile::editor::profile_draw_block_editor::DrawApplied,
             cx| {
                let svg = applied.svg_data.clone();
                let paths_json = applied.paths.clone();
                let background = applied.background_color.clone();
                state.update_selected_block(cx, |block| {
                    if let mutualzz_protocol::ProfileBlockContent::Draw {
                        svg_data, paths, ..
                    } = &mut block.content
                    {
                        *svg_data = Some(svg);
                        *paths = Some(paths_json);
                    }
                    block.background_color = Some(background);
                });
                state.picker_modal = None;
                cx.notify();
            },
        );
        self.picker_modal = Some(PickerModal {
            title: t("settings:profile.inspector.openDrawingEditor"),
            icon: IconName::PencilSimple,
            width: DRAW_MODAL_WIDTH,
            fixed_body: false,
            view: editor.into(),
            _subscription: subscription,
        });
        cx.notify();
    }

    fn close_picker_modal(&mut self, cx: &mut gpui::Context<Self>) {
        self.picker_modal = None;
        cx.notify();
    }
}

pub fn profile_picker_modal(
    state: &Entity<ProfileEditorState>,
    window: &mut Window,
    cx: &App,
) -> Option<AnyElement> {
    let modal = state.read(cx).picker_modal.as_ref()?;
    let viewport = window.viewport_size();
    let width = (f32::from(viewport.width) * MODAL_WIDTH_FRACTION).min(modal.width);
    let max_height = (f32::from(viewport.height) * MODAL_MAX_HEIGHT_FRACTION).min(MODAL_MAX_HEIGHT);
    let body_height = (f32::from(viewport.height) * BODY_HEIGHT_FRACTION).min(BODY_HEIGHT);
    let close_state = state.clone();
    let button_state = state.clone();
    let content = paper(
        PaperProps {
            elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .gap(theme_spacing(2.0))
    .p(theme_spacing(3.0))
    .rounded(px(MODAL_RADIUS))
    .w(px(width))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(
                        Icon::new(modal.icon)
                            .weight(Weight::Fill)
                            .size(px(TITLE_ICON_SIZE)),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::TitleSm)
                            .font_weight(FontWeight::BOLD)
                            .child(modal.title.clone()),
                    ),
            )
            .child(
                IconButton::new(
                    "profile-picker-modal-close",
                    Icon::new(IconName::X),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(move |_event, _window, cx| {
                    button_state.update(cx, |state, cx| state.close_picker_modal(cx));
                }),
            ),
    )
    .child(if modal.fixed_body {
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .h(px(body_height))
            .child(modal.view.clone())
    } else {
        div().flex().flex_col().child(modal.view.clone())
    })
    .when(modal.fixed_body, |content| content.max_h(px(max_height)));
    Some(
        Modal::new(
            "profile-picker-modal",
            Rc::new(move |_window, cx| {
                close_state.update(cx, |state, cx| state.close_picker_modal(cx));
            }),
            content,
        )
        .show_close_button(false)
        .into_any_element(),
    )
}
