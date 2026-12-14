use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_profile::{SPACE_LINK_LIMIT, space_link_display};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Input, InputProps,
    StyledTypography, Switch, SwitchProps, Tooltip,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::space_profile_field::{SpaceProfileFieldProps, space_profile_field};
use super::{SpaceProfileSettings, slot_key};
use crate::components::profile::blocks::links::kind_icon;

const DETECTED_ICON_SIZE: f32 = 14.0;

impl SpaceProfileSettings {
    fn add_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.links.len() >= SPACE_LINK_LIMIT {
            return;
        }
        let row = self.make_link_row("", window, cx);
        self.links.push(row);
        cx.notify();
    }

    fn link_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let row = &self.links[index];
        let row_id = row.id;
        let disabled = self.saving;
        let theme = cx.theme();
        let danger = theme.colors.danger;
        let muted = theme.typography.colors.muted;
        let trimmed = row.input.read(cx).text().trim().to_owned();
        let detected = space_link_display(&trimmed);
        let remove_label = t("space:profile.removeLink");
        let note = if detected.is_none() && !trimmed.is_empty() {
            Some(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(danger)
                    .child(t("space:profile.httpsOnly"))
                    .into_any_element(),
            )
        } else {
            detected.map(|detected| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(0.75))
                    .child(Icon::new(kind_icon(detected.kind)).size(px(DETECTED_ICON_SIZE)))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(detected.label),
                    )
                    .into_any_element()
            })
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .child(div().flex_1().child(Input::new(
                        slot_key("space-link-input", row_id),
                        &row.input,
                        InputProps {
                            full_width: true,
                            disabled,
                            ..InputProps::default()
                        },
                    )))
                    .child(
                        Tooltip::new(
                            slot_key("space-link-remove-tooltip", row_id),
                            crate::components::tooltip::props(remove_label.clone()),
                        )
                        .child(
                            IconButton::new(
                                slot_key("space-link-remove", row_id),
                                Icon::new(IconName::Trash).weight(Weight::Fill),
                                IconButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Soft,
                                    color: Color::Danger.into(),
                                    disabled,
                                    ..crate::components::icon_button::default_props(cx)
                                },
                            )
                            .aria_label(remove_label)
                            .on_click(cx.listener(
                                move |settings, _event, _window, cx| {
                                    settings.links.retain(|row| row.id != row_id);
                                    cx.notify();
                                },
                            )),
                        ),
                    ),
            )
            .children(note)
            .into_any_element()
    }

    pub(super) fn links_field(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let disabled = self.saving;
        let switch = Tooltip::new(
            "space-links-show-tooltip",
            crate::components::tooltip::props(t("space:profile.showLinksHint")),
        )
        .child(
            Switch::new(
                "space-links-show",
                SwitchProps {
                    checked: self.show_links,
                    disabled,
                    ..SwitchProps::default()
                },
            )
            .on_change({
                let settings = cx.weak_entity();
                move |checked, _window, cx| {
                    let _ = settings.update(cx, |settings, cx| {
                        settings.show_links = checked;
                        cx.notify();
                    });
                }
            }),
        )
        .into_any_element();
        let mut children: Vec<AnyElement> = (0..self.links.len())
            .map(|index| self.link_row(index, cx))
            .collect();
        children.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(
                    Button::new(
                        "space-link-add",
                        t("space:profile.addLink"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            disabled: disabled || self.links.len() >= SPACE_LINK_LIMIT,
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::Plus).weight(Weight::Bold))
                    .on_click(
                        cx.listener(|settings, _event, window, cx| settings.add_link(window, cx)),
                    ),
                )
                .into_any_element(),
        );
        space_profile_field(
            SpaceProfileFieldProps {
                label: div().child(t("space:profile.links")).into_any_element(),
                description: Some(t("space:profile.linksHint")),
                count: Some((self.links.len(), SPACE_LINK_LIMIT)),
                header_action: Some(switch),
            },
            children,
            cx,
        )
    }
}
