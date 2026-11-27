use gpui::{
    AnyElement, App, Bounds, FontWeight, ObjectFit, Pixels, SharedString, Window, anchored, canvas,
    deferred, div, img, point, prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::Expression;
use mutualzz_ui::{ActiveTheme, PaperProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::paper::{self, paper};
use crate::components::space::space_icon::space_icon;
use crate::components::user::user_avatar::user_avatar;
use crate::stores::client_state_store;

const POPUP_WIDTH: f32 = 250.0;
const POPUP_RADIUS: f32 = 8.0;
const POPUP_ELEVATION: i8 = 3;
const POPUP_ELEVATION_EMBOSSED: i8 = 1;
const PREVIEW_IMAGE_SIZE: f32 = 48.0;
const STICKER_PREVIEW_SIZE: f32 = 64.0;
const STICKER_POPUP_OFFSET_Y: f32 = 300.0;
const SPACE_ICON_SIZE: f32 = 48.0;
const AVATAR_SIZE: f32 = 36.0;
const POPUP_OFFSET_X: f32 = 55.0;
const DEFAULT_POPUP_OFFSET_Y: f32 = 125.0;
const CUSTOM_POPUP_OFFSET_Y: f32 = 200.0;
const DIVIDER_ALPHA: u8 = 50;
const POPUP_PRIORITY: usize = 2;

#[derive(Clone)]
pub enum EmojiPreview {
    Default { name: String, url: String },
    Custom(Expression),
    Sticker(Expression),
}

struct PreviewTexts {
    from_space_belong: &'static str,
    from_you: &'static str,
    from_user: &'static str,
    from_space: &'static str,
}

const CUSTOM_EMOJI_TEXTS: PreviewTexts = PreviewTexts {
    from_space_belong: "chat:expressionPreview.emojiFromSpaceBelong",
    from_you: "chat:expressionPreview.emojiFromYou",
    from_user: "chat:expressionPreview.emojiFromUser",
    from_space: "chat:expressionPreview.emojiFromSpace",
};

const STICKER_TEXTS: PreviewTexts = PreviewTexts {
    from_space_belong: "chat:expressionPreview.stickerFromSpaceBelong",
    from_you: "chat:expressionPreview.stickerFromYou",
    from_user: "chat:expressionPreview.stickerFromUser",
    from_space: "chat:expressionPreview.stickerFromSpace",
};

#[derive(Default)]
struct PreviewState {
    open: bool,
    bounds: Option<Bounds<Pixels>>,
}

fn header(
    image_url: String,
    name: &str,
    description: &str,
    sticker: bool,
    accent: gpui::Hsla,
) -> AnyElement {
    let image = if sticker {
        img(image_url)
            .size(px(STICKER_PREVIEW_SIZE))
            .object_fit(ObjectFit::Contain)
    } else {
        img(image_url).size(px(PREVIEW_IMAGE_SIZE))
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.5))
        .w_full()
        .child(div().flex().flex_none().child(image))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(accent)
                        .when(sticker, |label| label.font_weight(FontWeight::BOLD))
                        .child(if sticker {
                            name.to_owned()
                        } else {
                            format!(":{name}:")
                        }),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .child(description.to_owned()),
                ),
        )
        .into_any_element()
}

fn popup_content(preview: &EmojiPreview, rest: &RestClient, cx: &App) -> AnyElement {
    let accent = cx.theme().typography.colors.accent;
    let muted = cx.theme().typography.colors.muted;
    let surface = paper(
        PaperProps {
            variant: mutualzz_ui::PaperVariant::Elevation,
            elevation: paper::embossed(POPUP_ELEVATION_EMBOSSED, POPUP_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .gap(theme_spacing(2.5))
    .p(theme_spacing(2.5))
    .rounded(px(POPUP_RADIUS))
    .w(px(POPUP_WIDTH));
    match preview {
        EmojiPreview::Default { name, url } => surface
            .child(header(
                url.clone(),
                name,
                &t("chat:expressionPreview.defaultEmoji"),
                false,
                accent,
            ))
            .into_any_element(),
        EmojiPreview::Custom(expression) | EmojiPreview::Sticker(expression) => {
            let is_sticker = matches!(preview, EmojiPreview::Sticker(_));
            let texts = if is_sticker {
                &STICKER_TEXTS
            } else {
                &CUSTOM_EMOJI_TEXTS
            };
            let state = client_state_store::get(cx);
            let state = state.as_ref().map(|state| state.read(cx));
            let current_user_id = state
                .and_then(|state| state.current_user.as_ref())
                .map(|user| user.id.clone());
            let description = if expression.space_id.is_some() {
                t(texts.from_space_belong)
            } else if expression.author_id.is_some() && expression.author_id == current_user_id {
                t(texts.from_you)
            } else {
                t(texts.from_user)
            };
            let source = match expression.space_id.as_deref() {
                Some(space_id) => {
                    let space = state
                        .and_then(|state| state.spaces.iter().find(|space| space.id == space_id));
                    let name = space.map_or(t("chat:privateSpace").to_owned(), |space| {
                        space.name.clone()
                    });
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .child(t(texts.from_space)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(1.25))
                                .child(space_icon(
                                    SharedString::from(format!(
                                        "emoji-preview-space-{}",
                                        expression.id
                                    )),
                                    &name,
                                    space.and_then(|space| rest.space_icon_url(space)),
                                    false,
                                    SPACE_ICON_SIZE,
                                    cx,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .typography(TypographyLevel::BodySm)
                                        .font_weight(FontWeight::BOLD)
                                        .child(name),
                                ),
                        )
                }
                None => {
                    let author = expression.author_id.as_deref().and_then(|author_id| {
                        state.and_then(|state| {
                            state.users.get(author_id).cloned().or_else(|| {
                                state
                                    .current_user
                                    .clone()
                                    .filter(|user| user.id == author_id)
                            })
                        })
                    });
                    let name = author
                        .as_ref()
                        .map_or(t("chat:unknownUser").to_owned(), |user| {
                            user.display_name().to_owned()
                        });
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .child(t(texts.from_user)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(1.25))
                                .child(user_avatar(author.as_ref(), rest, AVATAR_SIZE, false, cx))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .typography(TypographyLevel::BodySm)
                                        .font_weight(FontWeight::BOLD)
                                        .child(name),
                                ),
                        )
                }
            };
            surface
                .child(header(
                    rest.expression_url(expression),
                    &expression.name,
                    &description,
                    is_sticker,
                    accent,
                ))
                .child(
                    div()
                        .h(px(1.0))
                        .w_full()
                        .bg(with_alpha(muted, DIVIDER_ALPHA)),
                )
                .child(source)
                .into_any_element()
        }
    }
}

pub fn emoji_with_preview(
    id: SharedString,
    image: AnyElement,
    preview: Option<EmojiPreview>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(preview) = preview else {
        return image;
    };
    let state = window.use_keyed_state(id.clone(), cx, |_window, _cx| PreviewState::default());
    let open = state.read(cx).open;
    let bounds_state = state.clone();
    let toggle_state = state.clone();
    let close_state = state.clone();
    let (offset_x, offset_y) = match preview {
        EmojiPreview::Default { .. } => (POPUP_OFFSET_X, DEFAULT_POPUP_OFFSET_Y),
        EmojiPreview::Custom(_) => (POPUP_OFFSET_X, CUSTOM_POPUP_OFFSET_Y),
        EmojiPreview::Sticker(_) => (0.0, STICKER_POPUP_OFFSET_Y),
    };
    let popup = open.then(|| state.read(cx).bounds).flatten().map(|bounds| {
        let content = popup_content(&preview, rest, cx);
        deferred(
            anchored()
                .position(point(
                    bounds.left() - px(offset_x),
                    bounds.bottom() - px(offset_y),
                ))
                .snap_to_window()
                .child(
                    div()
                        .relative()
                        .on_mouse_down_out(move |_event, _window, cx| {
                            close_state.update(cx, |state, cx| {
                                state.open = false;
                                cx.notify();
                            });
                        })
                        .child(content)
                        .child(mutualzz_ui::occluder()),
                ),
        )
        .with_priority(POPUP_PRIORITY)
    });
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .cursor_pointer()
        .child(
            canvas(
                move |bounds, _window, cx| {
                    bounds_state.update(cx, |state, _cx| state.bounds = Some(bounds));
                },
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .inset_0(),
        )
        .on_click(move |_event, _window, cx| {
            toggle_state.update(cx, |state, cx| {
                state.open = !state.open;
                cx.notify();
            });
        })
        .child(image)
        .children(popup)
        .into_any_element()
}
