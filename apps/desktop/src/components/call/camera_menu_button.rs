use std::rc::Rc;

use gpui::{AnyElement, App, Pixels, Point, Window, point, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{IconButton, IconButtonProps, Tooltip, TooltipPlacement, TooltipProps};
use mutualzz_ui_core::{Size, SizeValue, Variant};

use crate::components::icon_button;
use crate::components::trigger_bounds::{track_trigger_bounds, trigger_bounds};
use crate::stores::voice_store::VoiceStore;

const MENU_GAP: f32 = 8.0;

pub type CameraMenuOpener = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

pub fn camera_menu_button(
    id: &'static str,
    variant: Variant,
    on_open: CameraMenuOpener,
    cx: &App,
) -> Option<AnyElement> {
    if cx.global::<VoiceStore>().cameras.len() < 2 {
        return None;
    }
    let label = t("chat:voice.controls.cameraOptions");
    let bounds = trigger_bounds();
    let click_bounds = bounds.clone();
    let button = IconButton::new(
        id,
        Icon::new(IconName::CaretUp).weight(Weight::Bold),
        IconButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant,
            ..icon_button::default_props(cx)
        },
    )
    .aria_label(label.clone())
    .on_click(move |_event, window, cx| {
        let Some(trigger) = click_bounds.get() else {
            return;
        };
        on_open(
            point(trigger.origin.x, trigger.origin.y - px(MENU_GAP)),
            window,
            cx,
        );
    });
    Some(
        Tooltip::new(
            format!("{id}-tooltip"),
            TooltipProps {
                placement: TooltipPlacement::Top,
                ..crate::components::tooltip::props(&label)
            },
        )
        .child(track_trigger_bounds(&bounds, button))
        .into_any_element(),
    )
}
