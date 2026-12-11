use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*};
use mutualzz_client::cosmetics::creator::equipped_state;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::{COSMETIC_KINDS, CosmeticKind, CosmeticSpec};
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue, theme_spacing};

use super::cosmetic_row::{CosmeticRow, cosmetic_row};
use crate::components::button;
use crate::stores::cosmetic_store;

pub type OpenCosmeticCreator = Rc<dyn Fn(Option<CosmeticKind>, &mut Window, &mut App)>;

fn kind_label_key(kind: CosmeticKind) -> Option<&'static str> {
    match kind {
        CosmeticKind::Decoration => Some("settings:profile.inspector.appearance.avatarDecoration"),
        CosmeticKind::Nameplate => Some("settings:profile.inspector.appearance.nameplate"),
        CosmeticKind::ProfileEffect => Some("settings:profile.inspector.appearance.profileEffect"),
        CosmeticKind::ProfileFrame => Some("settings:profile.inspector.appearance.profileFrame"),
        CosmeticKind::Unknown => None,
    }
}

#[derive(IntoElement)]
pub struct CosmeticsField {
    pub id: SharedString,
    pub space_id: Option<String>,
    pub client_state: Entity<ClientState>,
    pub rest: RestClient,
    pub on_open: OpenCosmeticCreator,
}

impl RenderOnce for CosmeticsField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        cosmetics_field(self, window, cx)
    }
}

fn cosmetics_field(field: CosmeticsField, window: &mut Window, cx: &mut App) -> AnyElement {
    let CosmeticsField {
        id,
        space_id,
        client_state,
        rest,
        on_open,
    } = field;
    let account_user = client_state.read(cx).current_user.clone();
    let member_cosmetics =
        space_id
            .as_deref()
            .zip(account_user.as_ref())
            .and_then(|(space_id, user)| {
                client_state
                    .read(cx)
                    .known_member_cosmetics(space_id, &user.id)
                    .cloned()
            });
    let mut rows: Vec<AnyElement> = COSMETIC_KINDS
        .iter()
        .copied()
        .filter_map(|kind| {
            let label_key = kind_label_key(kind)?;
            let equipped = equipped_state(
                kind,
                account_user
                    .as_ref()
                    .and_then(|user| user.equipped_cosmetics.as_ref()),
                member_cosmetics.as_ref(),
            );
            let cosmetic = equipped
                .effective_id
                .as_deref()
                .and_then(|cosmetic_id| cosmetic_store::get(cosmetic_id, &rest, cx));
            let detail = cosmetic.as_ref().map_or_else(
                || {
                    t(&format!(
                        "settings:cosmeticCreator.kindText.{}.none",
                        kind.value()
                    ))
                },
                |cosmetic| cosmetic.name.clone(),
            );
            let on_open = on_open.clone();
            Some(cosmetic_row(
                CosmeticRow {
                    id: SharedString::from(format!("{id}-{}", kind.value())),
                    kind,
                    name: t(label_key).into(),
                    detail: Some(detail.into()),
                    spec: cosmetic.map_or_else(CosmeticSpec::default, |cosmetic| cosmetic.spec),
                    selected: false,
                    disabled: false,
                    actions: Vec::new(),
                    on_select: Some(Rc::new(move |window, cx| on_open(Some(kind), window, cx))),
                },
                account_user.as_ref(),
                &rest,
                window,
                cx,
            ))
        })
        .collect();
    rows.push(
        div()
            .flex()
            .child(
                Button::new(
                    SharedString::from(format!("{id}-open")),
                    t("settings:profile.inspector.appearance.openCosmeticCreator"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        ..button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| on_open(None, window, cx)),
            )
            .into_any_element(),
    );
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .children(rows)
        .into_any_element()
}
