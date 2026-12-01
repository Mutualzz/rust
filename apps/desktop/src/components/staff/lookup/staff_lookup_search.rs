use std::rc::Rc;

use gpui::{App, Entity, KeyDownEvent, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::staff::ANY_FLAG;
use mutualzz_i18n::t;
use mutualzz_ui::{
    Input, InputProps, InputState, PaperProps, PaperVariant, Select, SelectOption, SelectProps,
    StyledTypography, Surface,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper;
use crate::components::staff::shadowless_paper;

const CARD_RADIUS: f32 = 12.0;
const DESCRIPTION_OPACITY: f32 = 0.75;

pub type LookupFlagChange = Rc<dyn Fn(SharedString, &mut App)>;
pub type LookupSubmit = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct StaffLookupSearchProps<'search> {
    pub id: &'static str,
    pub description: String,
    pub query_input: &'search Entity<InputState>,
    pub flag: SharedString,
    pub flag_options: Vec<&'static str>,
    pub on_flag_change: LookupFlagChange,
    pub on_submit: Option<LookupSubmit>,
}

pub fn staff_lookup_search(props: StaffLookupSearchProps<'_>, cx: &App) -> Surface {
    let options: Vec<SelectOption> = std::iter::once(SelectOption {
        value: SharedString::new_static(ANY_FLAG),
        label: t("staff:home.anyFlag").into(),
        variant: None,
        content: None,
    })
    .chain(props.flag_options.into_iter().map(|flag| SelectOption {
        value: SharedString::new_static(flag),
        label: SharedString::new_static(flag),
        variant: None,
        content: None,
    }))
    .collect();
    let on_flag_change = props.on_flag_change;
    let on_submit = props.on_submit;
    shadowless_paper(
        PaperProps {
            variant: PaperVariant::Soft,
            elevation: paper::embossed(2, 0),
            ..PaperProps::default()
        },
        cx,
    )
    .rounded(px(CARD_RADIUS))
    .p(theme_spacing(2.0))
    .flex_col()
    .gap(theme_spacing(1.25))
    .child(
        div()
            .typography(TypographyLevel::BodySm)
            .opacity(DESCRIPTION_OPACITY)
            .child(props.description),
    )
    .child(
        div()
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter"
                    && let Some(on_submit) = &on_submit
                {
                    on_submit(window, cx);
                }
            })
            .child(
                Input::new(
                    SharedString::from(format!("{}-query", props.id)),
                    props.query_input,
                    InputProps::default(),
                )
                .start_decorator(Icon::new(IconName::MagnifyingGlass)),
            ),
    )
    .child(
        Select::new(
            SharedString::from(format!("{}-flag", props.id)),
            SelectProps::default(),
            options,
            Some(props.flag),
        )
        .on_change(move |flag, _window, cx| on_flag_change(flag, cx)),
    )
}
