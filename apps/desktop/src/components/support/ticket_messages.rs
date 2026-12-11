use gpui::{
    AnyElement, App, FontWeight, ScrollHandle, SharedString, StyledText, div, prelude::*, px,
    relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::staff::format_staff_date;
use mutualzz_client::support::{SupportMessage, continues_message_group};
use mutualzz_ui::{ActiveTheme, Avatar, AvatarProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{SizeValue, TypographyLevel, theme_spacing};

const MESSAGE_DATE_FORMAT: &str = "MMM D, h:mm A";
const AVATAR_SIZE: f32 = 34.0;
const SUPPORT_ICON_SIZE: f32 = 19.0;
const SUPPORT_ICON_ALPHA: f32 = 0.22;
const PADDING_Y: f32 = 4.5;
const PADDING_X: f32 = 5.0;
const ROW_GAP: f32 = 2.5;
const GROUP_SPACING: f32 = 4.5;
const GROUPED_SPACING: f32 = 1.0;
const COLUMN_GAP: f32 = 1.0;
const COLUMN_WIDTH_RATIO: f32 = 0.8;
const BUBBLE_MAX_WIDTH: f32 = 560.0;
const BUBBLE_PADDING_Y: f32 = 2.25;
const BUBBLE_PADDING_X: f32 = 3.25;
const BUBBLE_RADIUS: f32 = 14.0;
const OWN_ALPHA: f32 = 0.20;
const OTHER_ALPHA: f32 = 0.08;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketViewer {
    User,
    Staff,
}

pub struct TicketMessagesProps<'messages> {
    pub id: &'static str,
    pub messages: &'messages [SupportMessage],
    pub viewer: TicketViewer,
    pub rest: &'messages RestClient,
    pub scroll: &'messages ScrollHandle,
}

impl TicketViewer {
    fn is_own(self, message: &SupportMessage) -> bool {
        message.is_staff == (self == Self::Staff)
    }

    fn shows_support_identity(self, message: &SupportMessage) -> bool {
        message.is_staff && self == Self::User
    }
}

fn support_avatar(cx: &App) -> AnyElement {
    let primary = cx.theme().colors.primary;
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(AVATAR_SIZE))
        .rounded_full()
        .bg(primary.opacity(SUPPORT_ICON_ALPHA))
        .child(
            Icon::new(IconName::Lifebuoy)
                .weight(Weight::Fill)
                .size(px(SUPPORT_ICON_SIZE))
                .color(primary),
        )
        .into_any_element()
}

fn author_avatar(message: &SupportMessage, props: &TicketMessagesProps, cx: &App) -> AnyElement {
    if props.viewer.shows_support_identity(message) {
        return support_avatar(cx);
    }
    Avatar::new(
        SharedString::from(format!("{}-avatar-{}", props.id, message.id)),
        AvatarProps {
            size: SizeValue::Pixels(AVATAR_SIZE),
            variant: PaperVariant::Soft,
            ..AvatarProps::default()
        },
    )
    .src(props.rest.support_avatar_url(&message.author))
    .alt(message.author.display_name().to_owned())
    .into_any_element()
}

fn message_row(
    index: usize,
    message: &SupportMessage,
    props: &TicketMessagesProps,
    author_name: &dyn Fn(&SupportMessage) -> String,
    cx: &App,
) -> AnyElement {
    let grouped = index > 0 && continues_message_group(message, &props.messages[index - 1]);
    let own = props.viewer.is_own(message);
    let text_colors = cx.theme().typography.colors;
    let spacing = match (index, grouped) {
        (0, _) => 0.0,
        (_, true) => GROUPED_SPACING,
        (_, false) => GROUP_SPACING,
    };
    let caption = (!grouped).then(|| {
        let name = author_name(message);
        let bold = 0..name.len();
        let text = format!(
            "{name} · {}",
            format_staff_date(&message.created_at, MESSAGE_DATE_FORMAT)
        );
        div()
            .max_w(px(BUBBLE_MAX_WIDTH))
            .typography(TypographyLevel::BodyXs)
            .text_color(text_colors.muted)
            .child(StyledText::new(text).with_highlights([(bold, FontWeight::BOLD.into())]))
    });
    let avatar = (!grouped).then(|| author_avatar(message, props, cx));
    div()
        .flex()
        .map(|row| {
            if own {
                row.flex_row_reverse()
            } else {
                row.flex_row()
            }
        })
        .flex_none()
        .items_start()
        .w_full()
        .gap(theme_spacing(ROW_GAP))
        .mt(theme_spacing(spacing))
        .child(div().flex_none().w(px(AVATAR_SIZE)).children(avatar))
        .child(
            div()
                .flex()
                .flex_col()
                .map(|column| {
                    if own {
                        column.items_end()
                    } else {
                        column.items_start()
                    }
                })
                .gap(theme_spacing(COLUMN_GAP))
                .min_w_0()
                .max_w(relative(COLUMN_WIDTH_RATIO))
                .children(caption)
                .child(
                    div()
                        .max_w(px(BUBBLE_MAX_WIDTH))
                        .px(theme_spacing(BUBBLE_PADDING_X))
                        .py(theme_spacing(BUBBLE_PADDING_Y))
                        .rounded(px(BUBBLE_RADIUS))
                        .bg(if own {
                            cx.theme().colors.primary.opacity(OWN_ALPHA)
                        } else {
                            text_colors.primary.opacity(OTHER_ALPHA)
                        })
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .child(message.body.clone()),
                        ),
                ),
        )
        .into_any_element()
}

pub fn ticket_messages(
    props: TicketMessagesProps,
    author_name: &dyn Fn(&SupportMessage) -> String,
    cx: &App,
) -> AnyElement {
    let rows: Vec<AnyElement> = props
        .messages
        .iter()
        .enumerate()
        .map(|(index, message)| message_row(index, message, &props, author_name, cx))
        .collect();
    div()
        .id(props.id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(props.scroll)
        .px(theme_spacing(PADDING_X))
        .py(theme_spacing(PADDING_Y))
        .children(rows)
        .into_any_element()
}

#[derive(Default)]
pub struct TicketScroll {
    pub handle: ScrollHandle,
    shown: usize,
}

impl TicketScroll {
    pub fn follow(&mut self, message_count: usize) {
        if self.shown != message_count {
            self.shown = message_count;
            self.handle.scroll_to_bottom();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(is_staff: bool) -> SupportMessage {
        serde_json::from_value(serde_json::json!({
            "id": "3",
            "body": "help",
            "isStaff": is_staff,
            "createdAt": "2025-01-01T00:00:00.000Z",
            "author": { "id": "2", "username": "bob" },
        }))
        .expect("message")
    }

    #[test]
    fn each_side_sees_its_own_messages_as_own() {
        assert!(TicketViewer::User.is_own(&message(false)));
        assert!(!TicketViewer::User.is_own(&message(true)));
        assert!(TicketViewer::Staff.is_own(&message(true)));
        assert!(!TicketViewer::Staff.is_own(&message(false)));
    }

    #[test]
    fn only_users_see_staff_as_support() {
        assert!(TicketViewer::User.shows_support_identity(&message(true)));
        assert!(!TicketViewer::User.shows_support_identity(&message(false)));
        assert!(!TicketViewer::Staff.shows_support_identity(&message(true)));
    }
}
