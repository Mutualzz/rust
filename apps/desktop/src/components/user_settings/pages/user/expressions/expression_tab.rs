use mutualzz_i18n::{t, t_count};
use std::sync::Arc;

use gpui::{
    AnyElement, App, Entity, PathPromptOptions, SharedString, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::expressions::{EXPRESSION_LIMIT, default_expression_name, own_expressions};
use mutualzz_client::generate_snowflake;
use mutualzz_protocol::{EXPRESSION_TYPE_STICKER, Expression};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerColor, DividerProps, IconButton, IconButtonProps,
    StyledTypography, Tooltip, divider,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyColor, TypographyLevel, dynamic_elevation, theme_spacing,
    with_alpha,
};

use crate::components::button;
use crate::components::expression::expression_editor::PendingExpression;
use crate::components::icon_button;
use crate::components::settings::settings_card::{CARD_INNER_RADIUS, flush_settings_card};
use crate::components::settings::state::SettingsState;
use crate::components::settings::virtual_rows::{VirtualRowsProps, virtual_rows};
use crate::components::tooltip;
use crate::components::user_settings::pages::user::expressions::user_expressions_settings::ExpressionsPageState;

const ITEM_PADDING: f32 = 16.0;
const ITEM_IMAGE_SIZE: f32 = 32.0;
const ITEM_HOVER_ELEVATION: i8 = 5;
const ITEM_HEIGHT: f32 = 64.0;
const DIVIDER_OPACITY: f32 = 0.5;
const UPLOAD_MARGIN_RIGHT: f32 = 16.0;
const EMPTY_PADDING_Y: f32 = 64.0;
const SPACE_EMOJI_HOVER_ALPHA: u8 = 50;

#[derive(Clone)]
pub enum ExpressionScope {
    User {
        author_id: Option<String>,
    },
    Space {
        space_id: String,
        current_user_id: Option<String>,
        can_manage: bool,
    },
}

impl ExpressionScope {
    fn space_id(&self) -> Option<String> {
        match self {
            ExpressionScope::User { .. } => None,
            ExpressionScope::Space { space_id, .. } => Some(space_id.clone()),
        }
    }

    fn is_space(&self) -> bool {
        matches!(self, ExpressionScope::Space { .. })
    }

    fn can_delete(&self, expression: &Expression) -> bool {
        match self {
            ExpressionScope::User { .. } => true,
            ExpressionScope::Space {
                current_user_id,
                can_manage,
                ..
            } => {
                *can_manage
                    || expression.author_id.is_some() && expression.author_id == *current_user_id
            }
        }
    }
}
const ACCEPTED_TYPES: [(&str, &str); 5] = [
    ("gif", "image/gif"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
];

struct TabText {
    limit: String,
    upload: String,
    static_title: String,
    animated_title: String,
    empty: String,
}

fn tab_text(expression_type: u8, space: bool) -> TabText {
    let pick = |space_key: &str, user_key: &str| t(if space { space_key } else { user_key });
    if expression_type == EXPRESSION_TYPE_STICKER {
        TabText {
            limit: pick(
                "space:expressions.stickerLimit",
                "settings:expressions.stickerLimitDesktop",
            ),
            upload: t("settings:expressions.uploadSticker"),
            static_title: t("settings:expressions.stickers"),
            animated_title: t("settings:expressions.animatedStickers"),
            empty: pick(
                "space:expressions.emptyStickers",
                "settings:expressions.noStickers",
            ),
        }
    } else {
        TabText {
            limit: pick(
                "space:expressions.emojiLimit",
                "settings:expressions.emojiLimitDesktop",
            ),
            upload: t("settings:expressions.uploadEmoji"),
            static_title: t("settings:expressions.emojis"),
            animated_title: t("settings:expressions.animatedEmojis"),
            empty: pick(
                "space:expressions.emptyEmojis",
                "settings:expressions.noEmojis",
            ),
        }
    }
}

fn slots_text(count: usize) -> SharedString {
    t_count("settings:expressions.slotsAvailable", count as i64, &[]).into()
}

fn content_type(path: &std::path::Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_lowercase();
    ACCEPTED_TYPES
        .iter()
        .find(|(accepted, _content_type)| *accepted == extension)
        .map(|(_accepted, content_type)| *content_type)
}

fn pick_file(
    state: Entity<ExpressionsPageState>,
    expression_type: u8,
    space_id: Option<String>,
    cx: &mut App,
) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let Some(content_type) = content_type(&path) else {
            return;
        };
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let Ok(bytes) = cx
            .background_spawn(async move { std::fs::read(&path) })
            .await
        else {
            return;
        };
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.editor = Some(PendingExpression {
                    id: generate_snowflake(),
                    bytes: Arc::new(bytes),
                    name: default_expression_name(&filename).to_owned(),
                    filename,
                    content_type: content_type.to_owned(),
                    expression_type,
                    space_id,
                });
                cx.notify();
            });
        });
    })
    .detach();
}

fn expression_item(
    state: &Entity<ExpressionsPageState>,
    expression: &Expression,
    hovered: bool,
    last: bool,
    scope: &ExpressionScope,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let sticker = expression.expression_type == EXPRESSION_TYPE_STICKER;
    let space_emoji = scope.is_space() && !sticker;
    let elevated = dynamic_elevation(theme.colors.surface.solid(), ITEM_HOVER_ELEVATION);
    let hover_background = if space_emoji {
        with_alpha(elevated, SPACE_EMOJI_HOVER_ALPHA)
    } else {
        elevated
    };
    let show_delete = hovered && scope.can_delete(expression);
    let hover_state = state.clone();
    let hover_id = expression.id.clone();
    let delete_id = expression.id.clone();
    let delete_rest = rest.clone();
    let label: SharedString = format!(":{}:", expression.name).into();
    div()
        .id(SharedString::from(format!(
            "expression-item-{}",
            expression.id
        )))
        .flex()
        .flex_row()
        .w_full()
        .h(px(ITEM_HEIGHT))
        .items_center()
        .px(px(ITEM_PADDING))
        .when(last, |item| item.rounded_b(px(CARD_INNER_RADIUS)))
        .hover(move |style| style.bg(hover_background))
        .on_hover(move |hovered, _window, cx| {
            let hover_id = hover_id.clone();
            hover_state.update(cx, |state, cx| {
                if *hovered {
                    state.hovered = Some(hover_id);
                } else if state.hovered.as_ref() == Some(&hover_id) {
                    state.hovered = None;
                }
                cx.notify();
            });
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(6.5))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .size(px(ITEM_IMAGE_SIZE))
                        .child(img(rest.expression_url(expression)).size_full()),
                )
                .child(if sticker {
                    div().child(label)
                } else {
                    div().typography(TypographyLevel::LabelSm).child(label)
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .justify_end()
                .when(show_delete, |actions| {
                    let tooltip_id =
                        SharedString::from(format!("expression-delete-tip-{delete_id}"));
                    let button = IconButton::new(
                        SharedString::from(format!("expression-delete-{delete_id}")),
                        Icon::new(IconName::Trash).weight(Weight::Fill),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Danger.into(),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        let rest = delete_rest.clone();
                        let id = delete_id.clone();
                        Tokio::spawn_result(cx, async move { rest.delete_expression(&id).await })
                            .detach();
                    });
                    if space_emoji {
                        actions.child(button)
                    } else {
                        actions.child(
                            div().flex().gap(theme_spacing(1.25)).child(
                                Tooltip::new(
                                    tooltip_id,
                                    tooltip::props(t("settings:expressions.delete")),
                                )
                                .child(button),
                            ),
                        )
                    }
                }),
        )
        .into_any_element()
}

fn expression_list(
    props: &ExpressionTabProps,
    title: &str,
    expressions: &[&Expression],
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let hovered = props.state.read(cx).hovered.clone();
    let scroll = props.settings.read(cx).scroll().clone();
    let rows = virtual_rows(
        VirtualRowsProps {
            id: SharedString::from(format!("expression-rows-{title}")).into(),
            scroll: &scroll,
            row_count: expressions.len(),
            row_height: ITEM_HEIGHT,
            row_gap: 0.0,
        },
        |index, _window, cx| {
            let expression = expressions[index];
            expression_item(
                props.state,
                expression,
                hovered.as_ref() == Some(&expression.id),
                index + 1 == expressions.len(),
                &props.scope,
                props.rest,
                cx,
            )
        },
        window,
        cx,
    );
    flush_settings_card(cx)
        .child(
            div()
                .typography(TypographyLevel::BodyLg)
                .ml(theme_spacing(2.5))
                .my(theme_spacing(2.5))
                .child(title.to_owned()),
        )
        .child(
            divider(
                DividerProps {
                    line_color: DividerColor::Typography(TypographyColor::Muted),
                    ..DividerProps::default()
                },
                cx,
            )
            .opacity(DIVIDER_OPACITY),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(5.0))
                .mb(theme_spacing(2.5))
                .mt(theme_spacing(2.5))
                .pl(theme_spacing(2.5))
                .child(t("settings:expressions.image"))
                .child(div().flex_1().child(t("settings:expressions.name"))),
        )
        .child(rows)
        .into_any_element()
}

pub struct ExpressionTabProps<'a> {
    pub state: &'a Entity<ExpressionsPageState>,
    pub expression_type: u8,
    pub expressions: &'a [Expression],
    pub scope: ExpressionScope,
    pub rest: &'a RestClient,
    pub settings: &'a Entity<SettingsState>,
}

pub fn expression_tab(props: ExpressionTabProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let ExpressionTabProps {
        state,
        expression_type,
        expressions,
        ref scope,
        ..
    } = props;
    let space = scope.is_space();
    let sticker = expression_type == EXPRESSION_TYPE_STICKER;
    let text = tab_text(expression_type, space);
    let own: Vec<&Expression> = match scope {
        ExpressionScope::User { author_id } => {
            own_expressions(expressions, author_id.as_deref(), expression_type).collect()
        }
        ExpressionScope::Space { space_id, .. } => expressions
            .iter()
            .filter(|expression| {
                expression.expression_type == expression_type
                    && expression.space_id.as_deref() == Some(space_id.as_str())
            })
            .collect(),
    };
    let show_slots = !space || sticker;
    let upload_space = scope.space_id();
    let static_expressions: Vec<&Expression> = own
        .iter()
        .copied()
        .filter(|expression| !expression.animated)
        .collect();
    let animated_expressions: Vec<&Expression> = own
        .iter()
        .copied()
        .filter(|expression| expression.animated)
        .collect();
    let static_list = (!static_expressions.is_empty())
        .then(|| expression_list(&props, &text.static_title, &static_expressions, window, cx));
    let animated_list = (!animated_expressions.is_empty()).then(|| {
        expression_list(
            &props,
            &text.animated_title,
            &animated_expressions,
            window,
            cx,
        )
    });
    let theme = cx.theme();
    let warning = theme.colors.warning;
    let muted = theme.typography.colors.muted;
    let upload_state = state.clone();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.5))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().text_color(warning).child(text.limit))
                        .when(show_slots, |column| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(muted)
                                    .mb(theme_spacing(1.25))
                                    .child(slots_text(EXPRESSION_LIMIT.saturating_sub(own.len()))),
                            )
                        }),
                )
                .child(
                    div().mr(px(UPLOAD_MARGIN_RIGHT)).child(
                        Button::new(
                            SharedString::from(format!("expression-upload-{expression_type}")),
                            text.upload,
                            ButtonProps {
                                color: Color::Success.into(),
                                disabled: show_slots && own.len() == EXPRESSION_LIMIT,
                                ..button::default_props()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            pick_file(
                                upload_state.clone(),
                                expression_type,
                                upload_space.clone(),
                                cx,
                            );
                        }),
                    ),
                ),
        )
        .children(static_list)
        .children(animated_list)
        .when(own.is_empty(), |tab| {
            tab.child(
                div()
                    .flex()
                    .justify_center()
                    .items_center()
                    .py(px(EMPTY_PADDING_Y))
                    .child(div().text_center().text_color(muted).child(text.empty)),
            )
        })
        .into_any_element()
}
