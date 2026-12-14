use mutualzz_i18n::t;
use std::time::Instant;

use gpui::{
    AnyElement, App, Entity, KeyDownEvent, MouseButton, Point, SharedString, div, hsla, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::profile::image::resolve_profile_image_block_url;
use mutualzz_protocol::{ProfileBlockContent, ProfileGalleryImage};
use mutualzz_ui::{Button, ButtonProps, IconButton, IconButtonProps, InputProps};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant, theme_spacing};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::icon_button;
use crate::components::profile::blocks::media::ProfileMedia;
use crate::components::profile::editor::profile_asset_upload::{
    BlockAsset, PROFILE_GALLERY_MAX_IMAGES, append_gallery_image,
};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorField, profile_inspector_field,
};
use crate::components::profile::editor::profile_picker_modal::GifTarget;
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};

const LAYOUTS: [(&str, &str); 6] = [
    ("grid", "settings:profile.inspector.gallery.layouts.grid"),
    (
        "carousel",
        "settings:profile.inspector.gallery.layouts.carousel",
    ),
    (
        "featured",
        "settings:profile.inspector.gallery.layouts.featured",
    ),
    (
        "masonry",
        "settings:profile.inspector.gallery.layouts.masonry",
    ),
    (
        "filmstrip",
        "settings:profile.inspector.gallery.layouts.filmstrip",
    ),
    (
        "slideshow",
        "settings:profile.inspector.gallery.layouts.slideshow",
    ),
];
const GRID_GAP: f32 = 1.5;
const LAYOUT_COLUMNS: usize = 3;
const THUMBNAIL_COLUMNS: usize = 4;
const THUMBNAIL_RADIUS: f32 = 6.0;
const THUMBNAIL_DRAGGING_OPACITY: f32 = 0.7;
const REMOVE_OFFSET: f32 = 2.0;
const FULL_TEXT_SIZE: f32 = 12.0;
const FULL_TEXT_OPACITY: f32 = 0.6;
const DRAG_ACTIVATION_DISTANCE: f32 = 4.0;

pub fn gallery_sortable() -> SortableList {
    SortableList::new(SortableAxis::Free, DRAG_ACTIVATION_DISTANCE)
}

fn image_keys(images: &[ProfileGalleryImage]) -> Vec<SharedString> {
    images
        .iter()
        .enumerate()
        .map(|(index, image)| SharedString::from(format!("{index}:{}", image.src)))
        .collect()
}

pub fn is_https_url(value: &str) -> bool {
    url::Url::parse(value).is_ok_and(|parsed| parsed.scheme() == "https")
}

pub fn move_image(
    images: &[ProfileGalleryImage],
    old_index: usize,
    new_index: usize,
) -> Vec<ProfileGalleryImage> {
    let mut next = images.to_vec();
    let moved = next.remove(old_index);
    next.insert(new_index, moved);
    next
}

impl ProfileEditorState {
    fn update_gallery(
        &mut self,
        cx: &mut gpui::Context<Self>,
        change: impl FnOnce(&mut Vec<ProfileGalleryImage>, &mut Option<String>),
    ) {
        self.update_selected_block(cx, |block| {
            if let ProfileBlockContent::Gallery { images, layout } = &mut block.content {
                change(images, layout);
            }
        });
    }

    pub(crate) fn append_gallery_src(&mut self, src: String, cx: &mut gpui::Context<Self>) {
        self.update_selected_block(cx, |block| append_gallery_image(&mut block.content, src));
    }

    fn add_gallery_url(&mut self, cx: &mut gpui::Context<Self>) {
        let url = self.gallery_url_draft.trim().to_owned();
        if !is_https_url(&url) {
            return;
        }
        self.append_gallery_src(url, cx);
        self.gallery_url_draft.clear();
        cx.notify();
    }

    fn gallery_drag_end(&mut self, cx: &mut gpui::Context<Self>) {
        let now = Instant::now();
        let images = match self.selected_block().map(|block| block.content) {
            Some(ProfileBlockContent::Gallery { images, .. }) => images,
            _ => Vec::new(),
        };
        let Some(drop) = self.gallery_sortable.release(&image_keys(&images), now) else {
            cx.notify();
            return;
        };
        let moved = drop.is_move();
        if moved {
            let reordered = move_image(&images, drop.old_index, drop.new_index);
            self.update_gallery(cx, |images, _layout| *images = reordered);
        }
        self.gallery_sortable
            .settle(drop, moved, DropAnimation::SnapWhenMoved, now);
        cx.notify();
    }
}

struct ThumbnailDrag {
    key: SharedString,
    offset: Point<gpui::Pixels>,
    dragging: bool,
    measure: AnyElement,
}

fn thumbnail(
    state: &Entity<ProfileEditorState>,
    index: usize,
    preview_url: Option<String>,
    drag: ThumbnailDrag,
    cx: &App,
) -> AnyElement {
    let ThumbnailDrag {
        key,
        offset,
        dragging,
        measure,
    } = drag;
    let press_state = state.clone();
    let remove_state = state.clone();
    div()
        .id(SharedString::from(format!("gallery-thumbnail-{index}")))
        .relative()
        .left(offset.x)
        .top(offset.y)
        .w_full()
        .aspect_ratio(1.0)
        .rounded(px(THUMBNAIL_RADIUS))
        .overflow_hidden()
        .bg(hsla(0.0, 0.0, 0.0, 0.2))
        .cursor_grab()
        .when(dragging, |tile| tile.opacity(THUMBNAIL_DRAGGING_OPACITY))
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            let position = event.position;
            press_state.update(cx, |state, cx| {
                state.gallery_sortable.begin(key.clone(), position);
                cx.notify();
            });
        })
        .children(preview_url.map(|url| {
            ProfileMedia::new(
                SharedString::from(format!("gallery-thumbnail-media-{index}")),
                url,
            )
            .size_full()
            .object_fit(gpui::ObjectFit::Cover)
        }))
        .child(measure)
        .child(
            div()
                .absolute()
                .top(px(REMOVE_OFFSET))
                .right(px(REMOVE_OFFSET))
                .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
                    cx.stop_propagation()
                })
                .child(
                    mutualzz_ui::Tooltip::new(
                        SharedString::from(format!("gallery-remove-tooltip-{index}")),
                        crate::components::tooltip::props(t(
                            "settings:profile.inspector.gallery.remove",
                        )),
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("gallery-remove-{index}")),
                            Icon::new(IconName::X).weight(Weight::Bold),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Soft,
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("settings:profile.inspector.gallery.remove"))
                        .on_click(move |_event, _window, cx| {
                            remove_state.update(cx, |state, cx| {
                                state.update_gallery(cx, |images, _layout| {
                                    if index < images.len() {
                                        images.remove(index);
                                    }
                                });
                            });
                        }),
                    ),
                ),
        )
        .into_any_element()
}

fn grid(columns: usize, items: Vec<AnyElement>) -> AnyElement {
    let mut items = items.into_iter().peekable();
    let mut rows = Vec::new();
    while items.peek().is_some() {
        let row: Vec<AnyElement> = items.by_ref().take(columns).collect();
        let filler = columns - row.len();
        rows.push(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(GRID_GAP))
                .children(
                    row.into_iter()
                        .map(|item| div().flex_1().min_w_0().child(item)),
                )
                .children((0..filler).map(|_| div().flex_1())),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(GRID_GAP))
        .children(rows)
        .into_any_element()
}

pub fn profile_gallery_inspector(
    state: &Entity<ProfileEditorState>,
    images: &[ProfileGalleryImage],
    layout: Option<&str>,
    owner_id: &str,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let rest = snapshot.rest().clone();
    let uploading = snapshot.uploading_block_asset == Some(BlockAsset::GalleryImage);
    let url_draft = snapshot.gallery_url_draft.clone();
    let now = Instant::now();
    let keys = image_keys(images);
    let offsets = snapshot.gallery_sortable.offsets(&keys, now);
    let dragging_key = snapshot.gallery_sortable.dragging_key().cloned();
    let capturing = snapshot.gallery_sortable.is_capturing();
    let frames = snapshot.gallery_sortable.animation_frames(now);
    let is_full = images.len() >= PROFILE_GALLERY_MAX_IMAGES;
    let current_layout = layout.unwrap_or("grid");

    let layout_buttons: Vec<AnyElement> = LAYOUTS
        .iter()
        .map(|(value, label)| {
            let value = *value;
            let layout_state = state.clone();
            Button::new(
                SharedString::from(format!("gallery-layout-{value}")),
                t(label),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: if current_layout == value {
                        Color::Primary.into()
                    } else {
                        Color::Neutral.into()
                    },
                    full_width: true,
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                layout_state.update(cx, |state, cx| {
                    state.update_gallery(cx, |_images, layout| *layout = Some(value.to_owned()));
                });
            })
            .into_any_element()
        })
        .collect();

    let thumbnails: Vec<AnyElement> = images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            let preview_url = resolve_profile_image_block_url(&image.src, |hash, animated| {
                rest.profile_block_image_url(owner_id, hash, animated)
            });
            let key = keys[index].clone();
            thumbnail(
                state,
                index,
                preview_url,
                ThumbnailDrag {
                    dragging: dragging_key.as_ref() == Some(&key),
                    key,
                    offset: offsets.get(index).copied().unwrap_or_default(),
                    measure: snapshot.gallery_sortable.measure(index, images.len(), now),
                },
                cx,
            )
        })
        .collect();

    let upload_state = state.clone();
    let gif_state = state.clone();
    let draft_state = state.clone();
    let enter_state = state.clone();
    let add_state = state.clone();
    let move_state = state.clone();
    let up_state = state.clone();

    let mut image_children: Vec<AnyElement> = Vec::new();
    if !images.is_empty() {
        image_children.push(grid(THUMBNAIL_COLUMNS, thumbnails));
    }
    image_children.push(
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
            .child(
                Button::new(
                    "gallery-upload",
                    t("settings:profile.inspector.gallery.upload"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        loading: uploading,
                        disabled: is_full,
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::Upload).weight(Weight::Fill))
                .on_click(move |_event, _window, cx| {
                    upload_state.update(cx, |state, cx| {
                        state.pick_block_asset(BlockAsset::GalleryImage, cx)
                    });
                }),
            )
            .child(
                Button::new(
                    "gallery-choose-gif",
                    t("settings:profile.inspector.chooseGif"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        disabled: is_full,
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::Gif).weight(Weight::Fill))
                .on_click(move |_event, _window, cx| {
                    gif_state.update(cx, |state, cx| {
                        state.open_gif_picker(GifTarget::GalleryAppend, cx)
                    });
                }),
            )
            .into_any_element(),
    );
    image_children.push(
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                        if event.keystroke.key == "enter" {
                            enter_state.update(cx, |state, cx| state.add_gallery_url(cx));
                        }
                    })
                    .child(
                        ControlledInput::new(
                            "gallery-url",
                            ControlledInputKind::Single(InputProps {
                                size: SizeValue::Size(Size::Sm),
                                disabled: is_full,
                                ..InputProps::default()
                            }),
                        )
                        .value(url_draft.clone())
                        .placeholder(t("settings:profile.inspector.gallery.urlPlaceholder"))
                        .on_change(move |value, _window, cx| {
                            draft_state.update(cx, |state, cx| {
                                state.gallery_url_draft = value.to_string();
                                cx.notify();
                            });
                        }),
                    ),
            )
            .child(
                mutualzz_ui::Tooltip::new(
                    "gallery-add-url-tooltip",
                    crate::components::tooltip::props(t(
                        "settings:profile.inspector.gallery.addUrl",
                    )),
                )
                .child(
                    IconButton::new(
                        "gallery-add-url",
                        Icon::new(IconName::Plus).weight(Weight::Bold),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Soft,
                            disabled: is_full || !is_https_url(url_draft.trim()),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .aria_label(t("settings:profile.inspector.gallery.addUrl"))
                    .on_click(move |_event, _window, cx| {
                        add_state.update(cx, |state, cx| state.add_gallery_url(cx));
                    }),
                ),
            )
            .into_any_element(),
    );
    if is_full {
        image_children.push(
            div()
                .text_size(px(FULL_TEXT_SIZE))
                .opacity(FULL_TEXT_OPACITY)
                .child(t("settings:profile.inspector.gallery.full"))
                .into_any_element(),
        );
    }

    let mut images_field = InspectorField::new(
        "gallery-images",
        t("settings:profile.inspector.gallery.images"),
    )
    .value(format!("{}/{PROFILE_GALLERY_MAX_IMAGES}", images.len()));
    if images.len() > 1 {
        images_field = images_field.hint(t("settings:profile.inspector.gallery.reorderHint"));
    }

    div()
        .relative()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(profile_inspector_field(
            InspectorField::new(
                "gallery-layout",
                t("settings:profile.inspector.gallery.layout"),
            ),
            Some(grid(LAYOUT_COLUMNS, layout_buttons)),
            cx,
        ))
        .child(profile_inspector_field(
            images_field,
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .children(image_children)
                    .into_any_element(),
            ),
            cx,
        ))
        .children(frames)
        .when(capturing, |inspector| {
            inspector.child(pointer_capture(
                move |position, _window, cx| {
                    move_state.update(cx, |state, cx| {
                        state.gallery_sortable.move_to(position);
                        cx.notify();
                    });
                },
                move |_window, cx| {
                    up_state.update(cx, |state, cx| state.gallery_drag_end(cx));
                },
            ))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(src: &str) -> ProfileGalleryImage {
        ProfileGalleryImage {
            src: src.to_owned(),
        }
    }

    #[test]
    fn moving_an_image_keeps_the_rest_in_order() {
        let images = vec![image("a"), image("b"), image("c")];
        let moved = move_image(&images, 0, 2);
        let sources: Vec<&str> = moved.iter().map(|image| image.src.as_str()).collect();
        assert_eq!(sources, vec!["b", "c", "a"]);
        assert!(is_https_url("https://example.com/cat.png"));
        assert!(!is_https_url("http://example.com/cat.png"));
    }
}
