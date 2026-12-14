use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use chrono::{Local, TimeZone, Timelike};
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{MarkdownRole, parse_markdown_with_role};
use mutualzz_client::posts::Post;
use mutualzz_protocol::EXPRESSION_TYPE_STICKER;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DateTimeInputState, IconButton, IconButtonProps,
    Input, InputProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::message::message_attachment::message_attachment;
use crate::components::message::message_embed::{EmbedProps, message_embed};
use crate::components::message::message_preview_content::PreviewHandlers;
use crate::components::message::message_sticker::message_sticker;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;
use crate::stores::{account_settings_store, post_store};

const AVATAR_SIZE: f32 = 36.0;
const SCHEDULE_INPUT_PADDING_Y: f32 = 6.0;
const SCHEDULE_INPUT_PADDING_X: f32 = 10.0;
const SCHEDULE_INPUT_RADIUS: f32 = 6.0;

struct ScheduledPostState {
    rescheduling: bool,
    date: Entity<DateTimeInputState>,
    publishing: bool,
    saving: bool,
    deleting: bool,
}

impl ScheduledPostState {
    fn update_schedule(
        &mut self,
        post_id: String,
        scheduled_for: Option<String>,
        rest: RestClient,
        cx: &mut Context<Self>,
    ) {
        let publishing = scheduled_for.is_none();
        if publishing {
            self.publishing = true;
        } else {
            self.saving = true;
        }
        cx.notify();
        let state = cx.weak_entity();
        post_store::update_schedule(
            &post_id,
            scheduled_for,
            &rest,
            Box::new(move |succeeded, cx| {
                let _ = state.update(cx, |state, cx| {
                    state.publishing = false;
                    state.saving = false;
                    if succeeded && !publishing {
                        state.rescheduling = false;
                    }
                    cx.notify();
                });
            }),
            cx,
        );
    }
}

fn minute_now() -> chrono::NaiveDateTime {
    let now = Local::now().naive_local();
    now.with_second(0)
        .and_then(|now| now.with_nanosecond(0))
        .unwrap_or(now)
}

pub fn scheduled_post_card(
    post: &Post,
    handlers: &PreviewHandlers,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let key = format!("scheduled-post-{}", post.id);
    let scheduled_local = post
        .scheduled_for
        .as_deref()
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
        .map(|time| time.with_timezone(&Local));
    let date_id = SharedString::from(format!("{key}-date"));
    let state = window.use_keyed_state(SharedString::from(key.clone()), cx, move |_window, cx| {
        let date = cx.new(|cx| {
            let mut date = DateTimeInputState::new(date_id, cx).with_min(Some(minute_now()));
            date.set_value(
                scheduled_local.map(|time| {
                    time.naive_local()
                        .with_second(0)
                        .unwrap_or(time.naive_local())
                }),
                cx,
            );
            date
        });
        cx.observe(&date, |_state, _date, cx| cx.notify()).detach();
        ScheduledPostState {
            rescheduling: false,
            date,
            publishing: false,
            saving: false,
            deleting: false,
        }
    });
    let snapshot = state.read(cx);
    let rescheduling = snapshot.rescheduling;
    let date = snapshot.date.clone();
    let publishing = snapshot.publishing;
    let saving = snapshot.saving;
    let deleting = snapshot.deleting;
    let next_date = date
        .read(cx)
        .value()
        .and_then(|value| Local.from_local_datetime(&value).earliest());
    let preferences = account_settings_store::messages(cx).clone();
    let theme = cx.theme().clone();
    let surface = theme.colors.surface.solid();

    let stickers: Vec<AnyElement> = post
        .expressions
        .iter()
        .filter(|expression| expression.expression_type == EXPRESSION_TYPE_STICKER)
        .map(|sticker| message_sticker(&key, sticker, rest, window, cx))
        .collect();
    let markdown = post
        .content
        .as_deref()
        .filter(|content| !content.is_empty())
        .map(|content| {
            let blocks = parse_markdown_with_role(content, MarkdownRole::Profile);
            markdown_renderer(
                &blocks,
                MarkdownContext {
                    line_clamp: None,
                    line_height: None,
                    key: &format!("{key}-markdown"),
                    rest,
                    users: &handlers.users,
                    member_names: None,
                    member_cosmetics: None,
                    roles: &handlers.roles,
                    text_color: theme.typography.colors.primary,
                    font_weight: None,
                    level: None,
                    emoji_only: false,
                    font_scale: preferences.chat_font_scale,
                    on_open_profile: None,
                    block_effect: None,
                    block_fill: None,
                },
                window,
                cx,
            )
        });
    let embeds: Vec<AnyElement> = post
        .embeds
        .iter()
        .enumerate()
        .filter_map(|(index, embed)| {
            let embed_key = format!("{key}-embed-{index}");
            let reveal_key = embed_key.clone();
            let on_reveal = handlers.on_reveal.clone();
            message_embed(
                embed,
                EmbedProps {
                    revealed: preferences.reveal_all_spoilers
                        || handlers.revealed.contains(&embed_key),
                    key: embed_key,
                    on_reveal: Rc::new(move |_window, cx| on_reveal(reveal_key.clone(), cx)),
                    autoplay: preferences.gif_autoplay,
                    favorite_gifs: &preferences.favorite_gifs,
                    on_toggle_favorite: handlers.on_toggle_favorite.clone(),
                    compact: false,
                    nsfw_blur: false,
                },
                window,
                cx,
            )
        })
        .collect();
    let attachments: Vec<AnyElement> = post
        .attachments
        .iter()
        .map(|attachment| {
            message_attachment(
                attachment,
                preferences.reveal_all_spoilers || handlers.revealed.contains(&attachment.id),
                post.nsfw,
                handlers.attachments.clone(),
                window,
                cx,
            )
        })
        .collect();

    let delete_state = state.clone();
    let delete_rest = rest.clone();
    let delete_id = post.id.clone();
    let close_state = state.clone();
    let toggle_state = state.clone();
    let save_state = state.clone();
    let save_rest = rest.clone();
    let save_id = post.id.clone();
    let publish_state = state.clone();
    let publish_rest = rest.clone();
    let publish_id = post.id.clone();
    let can_save = next_date.is_some_and(|time| time > Local::now()) && !saving;

    paper(paper::default_props(), cx)
        .flex_col()
        .p(theme_spacing(3.0))
        .gap(theme_spacing(2.0))
        .w_full()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(user_avatar(
                            post.author.as_ref(),
                            rest,
                            AVATAR_SIZE,
                            false,
                            cx,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyMd)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(
                                            post.author
                                                .as_ref()
                                                .map(|author| author.display_name().to_owned())
                                                .unwrap_or_else(|| {
                                                    t("chat:unknownUser").to_owned()
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .text_color(theme.typography.colors.secondary)
                                        .child(match scheduled_local {
                                            Some(time) => t_args(
                                                "chat:feed.scheduled.scheduledFor",
                                                &[(
                                                    "datetime",
                                                    &mutualzz_client::date_format::format_date(
                                                        "dddd, MMMM D, YYYY h:mm A",
                                                        &time,
                                                    ),
                                                )],
                                            ),
                                            None => t("chat:feed.scheduled.scheduledForUnknown")
                                                .to_owned(),
                                        }),
                                ),
                        ),
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("{key}-delete")),
                        Icon::new(IconName::Trash),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: ButtonColor::from(Color::Danger),
                            disabled: deleting,
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        cx.stop_propagation();
                        delete_state.update(cx, |state, cx| {
                            state.deleting = true;
                            cx.notify();
                        });
                        post_store::delete(&delete_id, &delete_rest, cx).detach();
                    }),
                ),
        )
        .when(!stickers.is_empty(), |card| {
            card.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.0))
                    .children(stickers),
            )
        })
        .children(markdown)
        .when(!embeds.is_empty(), |card| {
            card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .children(embeds),
            )
        })
        .when(!attachments.is_empty(), |card| {
            card.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.5))
                    .children(attachments),
            )
        })
        .when(!post.hashtags.is_empty(), |card| {
            card.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.5))
                    .children(post.hashtags.iter().map(|hashtag| {
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(theme.colors.info)
                            .child(format!("#{}", hashtag.tag))
                    })),
            )
        })
        .when(rescheduling, |card| {
            card.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .py(px(SCHEDULE_INPUT_PADDING_Y))
                            .px(px(SCHEDULE_INPUT_PADDING_X))
                            .rounded(px(SCHEDULE_INPUT_RADIUS))
                            .border_1()
                            .border_color(surface)
                            .child(Input::date_time(
                                SharedString::from(format!("{key}-date-field")),
                                &date,
                                InputProps {
                                    variant: Variant::Plain,
                                    full_width: true,
                                    ..InputProps::default()
                                },
                            )),
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("{key}-close-reschedule")),
                            Icon::new(IconName::X),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            cx.stop_propagation();
                            close_state.update(cx, |state, cx| {
                                state.rescheduling = false;
                                cx.notify();
                            });
                        }),
                    ),
            )
        })
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(theme_spacing(2.0))
                .child(if rescheduling {
                    Button::new(
                        SharedString::from(format!("{key}-save-time")),
                        t("chat:feed.scheduled.saveTime"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            disabled: !can_save,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        cx.stop_propagation();
                        let Some(time) = next_date else {
                            return;
                        };
                        let iso = mutualzz_client::datetime_local::iso_string(
                            time.with_timezone(&chrono::Utc),
                        );
                        let rest = save_rest.clone();
                        let post_id = save_id.clone();
                        save_state.update(cx, |state, cx| {
                            state.update_schedule(post_id, Some(iso), rest, cx)
                        });
                    })
                } else {
                    Button::new(
                        SharedString::from(format!("{key}-reschedule")),
                        t("chat:feed.scheduled.reschedule"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Soft,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        cx.stop_propagation();
                        toggle_state.update(cx, |state, cx| {
                            state.rescheduling = true;
                            cx.notify();
                        });
                    })
                })
                .child(
                    Button::new(
                        SharedString::from(format!("{key}-publish")),
                        t("chat:feed.scheduled.publishNow"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            disabled: publishing,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        cx.stop_propagation();
                        let rest = publish_rest.clone();
                        let post_id = publish_id.clone();
                        publish_state.update(cx, |state, cx| {
                            state.update_schedule(post_id, None, rest, cx)
                        });
                    }),
                ),
        )
        .into_any_element()
}
