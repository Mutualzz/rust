use std::rc::Rc;

use gpui::{AnyElement, App, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, Checkbox, CheckboxProps, InputState, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, dynamic_elevation, theme_spacing};

use crate::components::user::user_avatar::user_avatar;

pub const DIALOG_WIDTH_FRACTION: f32 = 0.25;
pub const DIALOG_MIN_WIDTH: f32 = 352.0;
pub const DIALOG_HEIGHT_FRACTION: f32 = 0.75;
const ROW_RADIUS: f32 = 8.0;
const ROW_ACTIVE_ELEVATION: i8 = 6;
const AVATAR_SIZE: f32 = 36.0;

pub type RecipientToggle = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn recipient_matches(user: &User, search: &str) -> bool {
    let query = search.trim().to_lowercase();
    user.display_name().to_lowercase().contains(&query)
        || user.username.to_lowercase().contains(&query)
}

pub fn clear_blank_search(input: &Entity<InputState>, cx: &mut App) {
    let text = input.read(cx).text();
    if !text.is_empty() && text.trim().is_empty() {
        input.update(cx, |input, cx| input.clear_content(cx));
    }
}

pub fn recipient_row(
    id_prefix: &str,
    user: &User,
    selected: bool,
    rest: &RestClient,
    on_toggle: RecipientToggle,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let secondary = theme.typography.colors.secondary;
    let active = dynamic_elevation(theme.colors.surface.solid(), ROW_ACTIVE_ELEVATION);
    let avatar = user_avatar(Some(user), rest, AVATAR_SIZE, false, cx);
    let on_check = on_toggle.clone();
    div()
        .id(SharedString::from(format!("{id_prefix}-user-{}", user.id)))
        .flex()
        .flex_row()
        .flex_none()
        .justify_between()
        .items_center()
        .p(theme_spacing(2.0))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .when(selected, |row| row.bg(active))
        .hover(move |row| row.bg(active))
        .on_click(move |_event, window, cx| on_toggle(window, cx))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.5))
                .child(avatar)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.25))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::MEDIUM)
                                .child(user.display_name().to_owned()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(secondary)
                                .child(format!("@{}", user.username)),
                        ),
                ),
        )
        .child(
            Checkbox::new(
                SharedString::from(format!("{id_prefix}-check-{}", user.id)),
                CheckboxProps {
                    checked: selected,
                    size: SizeValue::Size(Size::Lg),
                    ..CheckboxProps::default()
                },
            )
            .on_change(move |_checked, window, cx| {
                cx.stop_propagation();
                on_check(window, cx);
            }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipient_search_ignores_case_and_outer_spaces() {
        let user: User = serde_json::from_value(serde_json::json!({
            "id": "1",
            "username": "azrael",
            "globalName": "Azzy",
        }))
        .expect("user");
        assert!(recipient_matches(&user, "AZZ"));
        assert!(recipient_matches(&user, " Zra "));
        assert!(recipient_matches(&user, ""));
        assert!(!recipient_matches(&user, "bob"));
    }
}
