use gpui::{AnyElement, App, ObjectFit, Pixels, SharedString, StyledImage, div, img, prelude::*};
use mutualzz_client::{role_has_icon, role_name_plain};
use mutualzz_protocol::Role;
use mutualzz_ui::Tooltip;

use crate::stores::{account_settings_store, rest_client_store};

pub struct RoleIconProps {
    pub id: SharedString,
    pub size: Pixels,
    pub respect_setting: bool,
    pub with_tooltip: bool,
}

impl RoleIconProps {
    pub fn new(id: impl Into<SharedString>, size: Pixels) -> Self {
        Self {
            id: id.into(),
            size,
            respect_setting: true,
            with_tooltip: true,
        }
    }
}

pub fn role_icon_source(role: &Role, cx: &App) -> Option<String> {
    let rest = rest_client_store::get(cx)?;
    rest.role_icon_source(role)
}

pub fn role_icon(role: Option<&Role>, props: RoleIconProps, cx: &App) -> Option<AnyElement> {
    let role = role.filter(|role| role_has_icon(role))?;
    if props.respect_setting && !account_settings_store::messages(cx).show_role_icons {
        return None;
    }
    let source = role_icon_source(role, cx)?;
    let image = div().flex_none().child(
        img(SharedString::from(source))
            .size(props.size)
            .object_fit(ObjectFit::Contain),
    );
    if !props.with_tooltip {
        return Some(image.into_any_element());
    }
    Some(
        Tooltip::new(
            props.id,
            crate::components::tooltip::props(role_name_plain(&role.name)),
        )
        .child(image)
        .into_any_element(),
    )
}
