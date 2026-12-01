use std::rc::Rc;

use gpui::{AnyElement, App, Entity, FontWeight, SharedString, Window, div, prelude::*};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::settings::settings_card::settings_card;
use crate::components::space::space_icon::space_icon;

const SPACE_ICON_SIZE: f32 = 32.0;

pub type OpenSpaceProfile = Rc<dyn Fn(String, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct SpaceProfilesData {
    pub state: Entity<ClientState>,
    pub rest: RestClient,
    pub on_open: OpenSpaceProfile,
}

pub fn space_profiles_settings(data: SpaceProfilesData, cx: &App) -> AnyElement {
    let spaces: Vec<(String, String, Option<String>)> = {
        let client = data.state.read(cx);
        client
            .positioned_spaces()
            .into_iter()
            .map(|space| {
                (
                    space.id.clone(),
                    space.name.clone(),
                    data.rest.space_icon_url(space),
                )
            })
            .collect()
    };
    let muted = cx.theme().typography.colors.muted;
    let body = if spaces.is_empty() {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(t("space:spaceProfile.noSpaces"))
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .children(spaces.into_iter().map(|(space_id, name, icon_url)| {
                let open = data.on_open.clone();
                let open_space_id = space_id.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(3.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(3.0))
                            .min_w_0()
                            .child(space_icon(
                                format!("space-profiles-icon-{space_id}"),
                                &name,
                                icon_url,
                                false,
                                SPACE_ICON_SIZE,
                                cx,
                            ))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .font_weight(FontWeight::MEDIUM)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(name),
                            ),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("space-profiles-edit-{space_id}")),
                            t("space:spaceProfile.openInEditor"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Neutral.into(),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| {
                            open(open_space_id.clone(), window, cx)
                        }),
                    )
            }))
            .into_any_element()
    };

    settings_card(cx).child(body).into_any_element()
}
