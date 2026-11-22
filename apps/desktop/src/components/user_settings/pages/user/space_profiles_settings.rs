use gpui::{AnyElement, App, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, PaperProps, PaperVariant, Select, SelectOption, SelectProps, StyledTypography,
    paper,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::space::space_profile_editor::{
    SaveSpaceProfile, SpaceProfileEditorProps, space_profile_editor,
};
use crate::components::user_settings::ToastHandler;

const CARD_RADIUS: f32 = 12.0;
const DESCRIPTION_OPACITY: f32 = 0.75;

#[derive(Clone)]
pub struct SpaceProfilesData {
    pub state: Entity<ClientState>,
    pub rest: RestClient,
    pub toast: ToastHandler,
    pub on_save: SaveSpaceProfile,
}

pub fn space_profiles_settings(
    data: SpaceProfilesData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let client = data.state.read(cx);
    let spaces: Vec<(String, String)> = client
        .spaces
        .iter()
        .map(|space| (space.id.clone(), space.name.clone()))
        .collect();
    let first_space = spaces.first().map(|(id, _name)| id.clone());
    let selected_state =
        window.use_keyed_state("space-profiles-selected", cx, move |_window, _cx| {
            first_space
        });
    let selected = selected_state.read(cx).clone();
    let client = data.state.read(cx);
    let selected_space = selected
        .as_ref()
        .filter(|selected| spaces.iter().any(|(id, _name)| id == *selected))
        .cloned();
    let editor_input = selected_space.map(|space_id| {
        let member = client.own_space_member(&space_id).cloned();
        let permissions = client.own_space_permissions(&space_id);
        let user = client.current_user.as_ref();
        (
            space_id,
            member,
            permissions,
            user.map(|user| user.id.clone()),
            SharedString::from(
                user.map(|user| user.display_name().to_owned())
                    .unwrap_or_default(),
            ),
        )
    });
    let muted = cx.theme().typography.colors.muted;

    let body: Vec<AnyElement> = if spaces.is_empty() {
        vec![
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("space:spaceProfile.noSpaces"))
                .into_any_element(),
        ]
    } else {
        let change_state = selected_state.clone();
        let select = Select::new(
            "space-profiles-select",
            SelectProps::default(),
            spaces
                .iter()
                .map(|(id, name)| SelectOption {
                    value: id.clone().into(),
                    label: name.clone().into(),
                    variant: None,
                    content: None,
                })
                .collect(),
            selected.clone().map(Into::into),
        )
        .placeholder(t("space:spaceProfile.pickSpace"))
        .on_change(move |value, _window, cx| {
            change_state.update(cx, |selected, cx| {
                *selected = Some(value.to_string());
                cx.notify();
            });
        })
        .into_any_element();
        let editor = editor_input.map(|(space_id, member, permissions, user_id, display_name)| {
            space_profile_editor(
                SpaceProfileEditorProps {
                    space_id,
                    member,
                    permissions,
                    user_id,
                    display_name,
                    rest: data.rest.clone(),
                    toast: data.toast.clone(),
                    on_save: data.on_save.clone(),
                    on_saved: None,
                },
                window,
                cx,
            )
        });
        std::iter::once(select).chain(editor).collect()
    };

    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..PaperProps::default()
        },
        cx,
    )
    .flex_col()
    .gap(theme_spacing(1.75))
    .p(theme_spacing(2.0))
    .rounded(px(CARD_RADIUS))
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .child(
                div()
                    .typography(TypographyLevel::TitleSm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("space:spaceProfile.settingsTitle")),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .opacity(DESCRIPTION_OPACITY)
                    .child(t("space:spaceProfile.description")),
            ),
    )
    .children(body)
    .into_any_element()
}
