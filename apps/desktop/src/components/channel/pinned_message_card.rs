use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, SharedString, Stateful, Window, div, prelude::*,
};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::message::blocked_messages_notice::BlockedMessagesNotice;
use crate::components::user::user_avatar::user_avatar;

const CARD_PADDING_BLOCK: f32 = 3.0;
const CARD_PADDING_INLINE: f32 = 4.0;
const CARD_GAP: f32 = 2.0;
const JUMP_TOP: f32 = 2.5;
const JUMP_RIGHT: f32 = 3.0;
const AVATAR_SIZE: f32 = 36.0;

pub type JumpHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct PinnedMessageCardProps {
    pub id: SharedString,
    pub author: Option<User>,
    pub display_name: String,
    pub author_color: Option<Hsla>,
    pub created_label: String,
    pub content: AnyElement,
    pub on_jump: JumpHandler,
}

fn pin_card(id: SharedString) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .max_w_full()
        .overflow_hidden()
        .py(theme_spacing(CARD_PADDING_BLOCK))
        .px(theme_spacing(CARD_PADDING_INLINE))
        .gap(theme_spacing(CARD_GAP))
}

pub fn blocked_pinned_card(
    id: SharedString,
    on_show: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let notice_id = SharedString::from(format!("{id}-blocked"));
    pin_card(id)
        .child(BlockedMessagesNotice::new(notice_id, on_show))
        .into_any_element()
}

pub fn pinned_message_card(
    props: PinnedMessageCardProps,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let PinnedMessageCardProps {
        id,
        author,
        display_name,
        author_color,
        created_label,
        content,
        on_jump,
    } = props;
    let username = author
        .as_ref()
        .map(|author| author.username.clone())
        .filter(|username| username.to_lowercase() != display_name.to_lowercase());
    let group = SharedString::from(format!("{id}-group"));
    pin_card(id.clone())
        .group(group.clone())
        .child(
            div()
                .absolute()
                .top(theme_spacing(JUMP_TOP))
                .right(theme_spacing(JUMP_RIGHT))
                .id("pinned-jump")
                .transition_properties(
                    &[gpui::TransitionProperty::Opacity],
                    std::time::Duration::from_millis(120),
                    gpui::css_ease,
                )
                .opacity(0.0)
                .group_hover(group, |style| style.opacity(1.0))
                .child(
                    Button::new(
                        SharedString::from(format!("{id}-jump")),
                        t("chat:pins.jump"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Solid,
                            color: Color::Neutral.into(),
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        cx.stop_propagation();
                        on_jump(window, cx);
                    }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(theme_spacing(1.25))
                .pr(theme_spacing(6.0))
                .min_w_0()
                .child(user_avatar(author.as_ref(), rest, AVATAR_SIZE, false, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(theme_spacing(0.75))
                        .min_w_0()
                        .max_w_full()
                        .overflow_hidden()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_baseline()
                                .justify_between()
                                .gap(theme_spacing(1.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_baseline()
                                        .gap(theme_spacing(0.5))
                                        .min_w_0()
                                        .flex_1()
                                        .child(
                                            div()
                                                .typography(TypographyLevel::LabelSm)
                                                .font_weight(FontWeight::BOLD)
                                                .when_some(author_color, |name, color| {
                                                    name.text_color(color)
                                                })
                                                .truncate()
                                                .child(display_name),
                                        )
                                        .children(username.map(|username| {
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_color(muted)
                                                .truncate()
                                                .child(format!("({username})"))
                                        })),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(created_label),
                                ),
                        )
                        .child(content),
                ),
        )
        .into_any_element()
}
