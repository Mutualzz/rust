use std::rc::Rc;

use gpui::{App, ElementId, SharedString, Window, div, prelude::*, px};
use mutualzz_ui_core::{Color, ColorValue, Orientation, Size, SizeValue, Variant};

use crate::checkbox::{Checkbox, CheckboxProps};

type ChangeHandler = Rc<dyn Fn(Vec<SharedString>, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckboxGroupProps {
    pub color: Option<ColorValue>,
    pub variant: Option<Variant>,
    pub size: Option<SizeValue>,
    pub orientation: Orientation,
    pub disabled: Option<bool>,
    pub spacing: f32,
}

impl Default for CheckboxGroupProps {
    fn default() -> Self {
        Self {
            color: None,
            variant: None,
            size: None,
            orientation: Orientation::Vertical,
            disabled: None,
            spacing: 0.0,
        }
    }
}

pub fn toggle_group_value(
    values: &[SharedString],
    value: &SharedString,
    checked: bool,
) -> Vec<SharedString> {
    if checked {
        let mut next: Vec<SharedString> = values.to_vec();
        if !next.contains(value) {
            next.push(value.clone());
        }
        next
    } else {
        values
            .iter()
            .filter(|existing| *existing != value)
            .cloned()
            .collect()
    }
}

#[derive(IntoElement)]
pub struct CheckboxGroup {
    id: ElementId,
    props: CheckboxGroupProps,
    value: Vec<SharedString>,
    options: Vec<(SharedString, SharedString)>,
    on_change: Option<ChangeHandler>,
}

impl CheckboxGroup {
    pub fn new(
        id: impl Into<ElementId>,
        props: CheckboxGroupProps,
        value: Vec<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            props,
            value,
            options: Vec::new(),
            on_change: None,
        }
    }

    pub fn option(
        mut self,
        value: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        self.options.push((value.into(), label.into()));
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(Vec<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CheckboxGroup {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let values = Rc::new(self.value);
        let group_id = self.id;
        let checkboxes = self.options.into_iter().map(|(value, label)| {
            let checked = values.contains(&value);
            let on_change = self.on_change.clone();
            let current = values.clone();
            Checkbox::new(
                ElementId::NamedChild(std::sync::Arc::new(group_id.clone()), value.clone()),
                CheckboxProps {
                    color: props.color.unwrap_or(ColorValue::Theme(Color::Neutral)),
                    variant: props.variant.unwrap_or(Variant::Solid),
                    size: props.size.unwrap_or(SizeValue::Size(Size::Md)),
                    checked,
                    disabled: props.disabled.unwrap_or(false),
                    ..CheckboxProps::default()
                },
            )
            .label(label)
            .on_change(move |checked, window, cx| {
                if let Some(on_change) = &on_change {
                    on_change(toggle_group_value(&current, &value, checked), window, cx);
                }
            })
        });
        div()
            .flex()
            .flex_wrap()
            .items_stretch()
            .map(|group| match props.orientation {
                Orientation::Horizontal => group.flex_row(),
                Orientation::Vertical => group.flex_col(),
            })
            .when(props.spacing > 0.0, |group| group.gap(px(props.spacing)))
            .children(checkboxes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checking_adds_once_and_unchecking_removes() {
        let values = vec![SharedString::from("Email")];
        let push = SharedString::from("Push");
        let added = toggle_group_value(&values, &push, true);
        assert_eq!(added, vec![SharedString::from("Email"), push.clone()]);
        assert_eq!(toggle_group_value(&added, &push, true), added);
        assert_eq!(toggle_group_value(&added, &push, false), values);
    }
}
