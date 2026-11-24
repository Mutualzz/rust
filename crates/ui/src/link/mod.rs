use gpui::{App, ClickEvent, ElementId, SharedString, Window, div, prelude::*};
use mutualzz_ui_core::{Color, ColorValue, TypographyLevel};

use crate::typography::{StyledTypography, TypographyVariant, resolve_typography_variant};
use crate::use_theme::ActiveTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkUnderline {
    #[default]
    Hover,
    Always,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkProps {
    pub color: ColorValue,
    pub variant: TypographyVariant,
    pub underline: LinkUnderline,
    pub level: Option<TypographyLevel>,
}

impl Default for LinkProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Primary),
            variant: TypographyVariant::None,
            underline: LinkUnderline::Hover,
            level: None,
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    label: SharedString,
    props: LinkProps,
    on_click: Option<ClickHandler>,
}

impl Link {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, props: LinkProps) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            props,
            on_click: None,
        }
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Link {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let color = (props.variant != TypographyVariant::None).then_some(props.color);
        let styles = resolve_typography_variant(cx.theme(), props.variant, color);
        div()
            .id(self.id)
            .transition(crate::CONTROL_TRANSITION, gpui::css_ease)
            .when_some(props.level, |link, level| link.typography(level))
            .cursor_pointer()
            .text_color(styles.text_color)
            .when_some(styles.background, |link, background| link.bg(background))
            .when_some(styles.border_color, |link, border_color| {
                link.border_1().border_color(border_color)
            })
            .map(|link| match props.underline {
                LinkUnderline::Always => link.underline(),
                LinkUnderline::Hover => link.hover(|style| style.underline()),
                LinkUnderline::None => link,
            })
            .when_some(self.on_click, |link, handler| link.on_click(handler))
            .child(self.label)
    }
}
