use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Context, Focusable, ObjectFit, Pixels, Window, anchored, deferred, div,
    img, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_profile::{SPACE_TRAIT_LIMIT, is_duplicate_trait};
use mutualzz_client::typing_emojis::{PickableEmoji, can_pick_typing_emoji};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{EXPRESSION_TYPE_EMOJI, TypingEmoji};
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, Input, InputProps, PaperProps, PaperVariant,
    StyledTypography, Tooltip, paper,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing, with_alpha,
};

use super::space_profile_field::{SpaceProfileFieldProps, space_profile_field};
use super::{BoundsCell, OpenTraitEmojiPicker, SpaceProfileSettings, slot_key};
use crate::components::expression::emoji_picker::{
    EmojiPicker, EmojiPickerEvent, PICKER_HEIGHT, PICKER_WIDTH, PickerTab,
};
use crate::components::space::space_trait_pill::trait_emoji_url;
use crate::utils::emojis::{unified_for, unified_to_emoji};

const SLOT_HEIGHT: f32 = 40.0;
const SLOT_MIN_WIDTH: f32 = 200.0;
const SLOT_BORDER_ALPHA: u8 = 12;
const SLOT_BACKGROUND_ALPHA: u8 = 4;
const EMOJI_BUTTON_SIZE: f32 = 32.0;
const EMOJI_IMAGE_SIZE: f32 = 22.0;
const EMOJI_ICON_SIZE: f32 = 20.0;
const REMOVE_ICON_SIZE: f32 = 12.0;
const POPOVER_OFFSET: f32 = 8.0;
const POPOVER_RADIUS: f32 = 4.0;
const POPOVER_PRIORITY: usize = 3;

pub fn auto_fill_columns(width: f32, min_width: f32, gap: f32) -> u16 {
    if width <= 0.0 {
        return 1;
    }
    (((width + gap) / (min_width + gap)).floor() as u16).max(1)
}

pub fn measured_grid(
    width: Rc<Cell<f32>>,
    min_width: f32,
    gap: f32,
    children: Vec<AnyElement>,
) -> AnyElement {
    let columns = auto_fill_columns(width.get(), min_width, f32::from(theme_spacing(gap)));
    div()
        .w_full()
        .on_children_prepainted(move |bounds, window, _cx| {
            if let Some(bounds) = bounds.first() {
                let measured = f32::from(bounds.size.width);
                if (measured - width.get()).abs() > 0.5 {
                    width.set(measured);
                    window.refresh();
                }
            }
        })
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(columns)
                .gap(theme_spacing(gap))
                .children(children),
        )
        .into_any_element()
}

fn picker_position(trigger: Bounds<Pixels>, window: &Window) -> gpui::Point<Pixels> {
    let viewport = window.viewport_size();
    let left = f32::from(trigger.left());
    let top = f32::from(trigger.bottom()) + POPOVER_OFFSET;
    let max_left = (f32::from(viewport.width) - PICKER_WIDTH).max(0.0);
    let max_top = (f32::from(viewport.height) - PICKER_HEIGHT).max(0.0);
    point(px(left.clamp(0.0, max_left)), px(top.clamp(0.0, max_top)))
}

impl SpaceProfileSettings {
    pub(super) fn commit_trait(
        &mut self,
        slot_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.new_trait.id == slot_id {
            let text = self.new_trait.input.read(cx).text().trim().to_owned();
            let duplicates = self.duplicate_texts(cx);
            if text.is_empty()
                || is_duplicate_trait(&duplicates, &text)
                || self.traits.len() >= SPACE_TRAIT_LIMIT
            {
                return;
            }
            let mut next_id = self.next_id;
            let fresh = Self::make_trait_slot(&mut next_id, None, window, cx);
            self.next_id = next_id;
            let committed = std::mem::replace(&mut self.new_trait, fresh);
            committed
                .input
                .update(cx, |input, cx| input.set_content(text, window, cx));
            self.traits.push(committed);
            cx.notify();
            return;
        }
        let is_empty = self
            .traits
            .iter()
            .find(|slot| slot.id == slot_id)
            .is_some_and(|slot| slot.input.read(cx).text().trim().is_empty());
        if is_empty {
            self.remove_trait(slot_id, cx);
        }
    }

    fn remove_trait(&mut self, slot_id: u64, cx: &mut Context<Self>) {
        self.traits.retain(|slot| slot.id != slot_id);
        if self
            .trait_emoji_picker
            .as_ref()
            .is_some_and(|open| open.slot_id == slot_id)
        {
            self.trait_emoji_picker = None;
        }
        cx.notify();
    }

    fn set_trait_emoji(&mut self, slot_id: u64, emoji: TypingEmoji, cx: &mut Context<Self>) {
        if self.new_trait.id == slot_id {
            self.new_trait.emoji = Some(emoji);
        } else if let Some(slot) = self.traits.iter_mut().find(|slot| slot.id == slot_id) {
            slot.emoji = Some(emoji);
        }
        self.trait_emoji_picker = None;
        cx.notify();
    }

    fn toggle_trait_emoji_picker(
        &mut self,
        slot_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .trait_emoji_picker
            .as_ref()
            .is_some_and(|open| open.slot_id == slot_id)
        {
            self.trait_emoji_picker = None;
            cx.notify();
            return;
        }
        let space_id = self.space_id.clone();
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let picker = cx.new(|cx| {
            EmojiPicker::new(PickerTab::Emoji, window, cx)
                .emoji_only()
                .with_custom_emojis(rest, client_state, None, cx)
                .with_custom_emoji_filter(Rc::new(move |expression, state| {
                    let me_id = state
                        .current_user
                        .as_ref()
                        .map(|user| user.id.as_str())
                        .unwrap_or_default();
                    can_pick_typing_emoji(
                        state,
                        me_id,
                        PickableEmoji {
                            is_emoji: expression.expression_type == EXPRESSION_TYPE_EMOJI,
                            space_id: expression.space_id.as_deref(),
                            author_id: expression.author_id.as_deref(),
                        },
                        Some(space_id.as_str()),
                    )
                }))
        });
        let subscription = cx.subscribe(&picker, move |settings, _picker, event, cx| {
            let emoji = match event {
                EmojiPickerEvent::Selected { emoji, tone } => TypingEmoji::Unicode {
                    value: unified_to_emoji(unified_for(emoji, *tone)),
                },
                EmojiPickerEvent::SelectedCustom(expression) => TypingEmoji::Expression {
                    id: expression.id.clone(),
                    name: expression.name.clone(),
                    animated: expression.animated,
                    asset_hash: expression.asset_hash.clone(),
                    space_id: expression.space_id.clone(),
                },
                _ => return,
            };
            settings.set_trait_emoji(slot_id, emoji, cx);
        });
        self.trait_emoji_picker = Some(OpenTraitEmojiPicker {
            slot_id,
            picker,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn trait_slot(
        &self,
        slot_id: u64,
        is_new: bool,
        invalid: bool,
        bounds_cell: BoundsCell,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let slot = if is_new {
            &self.new_trait
        } else {
            match self.traits.iter().find(|slot| slot.id == slot_id) {
                Some(slot) => slot,
                None => return div().into_any_element(),
            }
        };
        let theme = cx.theme();
        let neutral = theme.colors.neutral;
        let danger = theme.colors.danger;
        let primary = theme.colors.primary;
        let focused = slot.input.read(cx).focus_handle(cx).is_focused(window);
        let border_color = match (invalid, focused) {
            (true, _) => danger,
            (false, true) => primary,
            (false, false) => with_alpha(neutral, SLOT_BORDER_ALPHA),
        };
        let disabled = self.saving;
        let emoji_label = t("space:profile.traitEmoji");
        let emoji_content = match &slot.emoji {
            Some(emoji) => img(trait_emoji_url(emoji, &self.rest))
                .size(px(EMOJI_IMAGE_SIZE))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => Icon::new(IconName::Smiley)
                .weight(Weight::Fill)
                .size(px(EMOJI_ICON_SIZE))
                .into_any_element(),
        };
        let emoji_button = div()
            .flex_none()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                bounds_cell.set(children_bounds.first().copied());
            })
            .child(
                Tooltip::new(
                    slot_key("space-trait-emoji-tooltip", slot_id),
                    crate::components::tooltip::props(emoji_label.clone()),
                )
                .child(
                    IconButton::with_content(
                        slot_key("space-trait-emoji", slot_id),
                        emoji_content,
                        IconButtonProps {
                            variant: Variant::Plain,
                            color: Color::Neutral.into(),
                            ..crate::components::icon_button::default_props(cx)
                        },
                    )
                    .aria_label(emoji_label)
                    .fixed_size(px(EMOJI_BUTTON_SIZE))
                    .on_click(cx.listener(
                        move |settings, _event, window, cx| {
                            settings.toggle_trait_emoji_picker(slot_id, window, cx)
                        },
                    )),
                ),
            );
        let text = slot.input.read(cx).text().to_owned();
        let remove = (!is_new).then(|| {
            let label = t_args("space:profile.removeTrait", &[("text", &text)]);
            Tooltip::new(
                slot_key("space-trait-remove-tooltip", slot_id),
                crate::components::tooltip::props(label.clone()),
            )
            .child(
                IconButton::new(
                    slot_key("space-trait-remove", slot_id),
                    Icon::new(IconName::X)
                        .weight(Weight::Bold)
                        .size(px(REMOVE_ICON_SIZE)),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Plain,
                        color: Color::Neutral.into(),
                        disabled,
                        ..crate::components::icon_button::default_props(cx)
                    },
                )
                .aria_label(label)
                .on_click(cx.listener(move |settings, _event, _window, cx| {
                    settings.remove_trait(slot_id, cx)
                })),
            )
        });
        div()
            .id(slot_key("space-trait-slot", slot_id))
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.5))
            .h(px(SLOT_HEIGHT))
            .pl(theme_spacing(0.5))
            .pr(theme_spacing(if is_new { 2.0 } else { 0.5 }))
            .rounded_full()
            .border_1()
            .border_color(border_color)
            .bg(with_alpha(neutral, SLOT_BACKGROUND_ALPHA))
            .on_key_down(
                cx.listener(move |settings, event: &gpui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" {
                        settings.commit_trait(slot_id, window, cx);
                    }
                }),
            )
            .child(emoji_button)
            .child(div().flex_1().min_w_0().child(Input::new(
                slot_key("space-trait-input", slot_id),
                &slot.input,
                InputProps {
                    variant: Variant::Plain,
                    size: SizeValue::Size(Size::Sm),
                    full_width: true,
                    disabled,
                    ..InputProps::default()
                },
            )))
            .children(remove)
            .into_any_element()
    }

    pub(super) fn traits_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let duplicates = self.duplicate_texts(cx);
        let mut slot_bounds: Vec<(u64, BoundsCell)> = Vec::new();
        let existing: Vec<(u64, bool)> = self
            .traits
            .iter()
            .map(|slot| {
                (
                    slot.id,
                    is_duplicate_trait(&duplicates, slot.input.read(cx).text()),
                )
            })
            .collect();
        let mut children: Vec<AnyElement> = Vec::new();
        for (slot_id, invalid) in existing {
            let cell = self.trait_bounds(slot_id);
            slot_bounds.push((slot_id, cell.clone()));
            children.push(self.trait_slot(slot_id, false, invalid, cell, window, cx));
        }
        if self.traits.len() < SPACE_TRAIT_LIMIT {
            let new_id = self.new_trait.id;
            let invalid = is_duplicate_trait(&duplicates, self.new_trait.input.read(cx).text());
            let cell = self.trait_bounds(new_id);
            slot_bounds.push((new_id, cell.clone()));
            children.push(self.trait_slot(new_id, true, invalid, cell, window, cx));
        }
        let grid = measured_grid(
            self.traits_grid_width.clone(),
            SLOT_MIN_WIDTH,
            1.5,
            children,
        );
        let danger = cx.theme().colors.danger;
        let duplicate_note = (!duplicates.is_empty()).then(|| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(danger)
                .child(t("space:profile.traitDuplicate"))
                .into_any_element()
        });
        let popover = self.trait_emoji_picker.as_ref().and_then(|open| {
            let trigger = slot_bounds
                .iter()
                .find(|(slot_id, _cell)| *slot_id == open.slot_id)?
                .1
                .get()?;
            let position = picker_position(trigger, window);
            let dismiss = cx.weak_entity();
            Some(
                deferred(
                    anchored().position(position).child(
                        paper(
                            PaperProps {
                                variant: PaperVariant::Elevation,
                                elevation: 0,
                                color: ColorValue::Theme(Color::Primary),
                                surface_role: Some(SurfaceRole::Overlay(
                                    OverlaySurfaceRole::Popover,
                                )),
                                ..PaperProps::default()
                            },
                            cx,
                        )
                        .rounded(px(POPOVER_RADIUS))
                        .occlude()
                        .child(mutualzz_ui::occluder())
                        .on_mouse_down_out(move |_event, _window, cx| {
                            let _ = dismiss.update(cx, |settings, cx| {
                                settings.trait_emoji_picker = None;
                                cx.notify();
                            });
                        })
                        .child(open.picker.clone()),
                    ),
                )
                .with_priority(POPOVER_PRIORITY)
                .into_any_element(),
            )
        });
        let mut field_children = vec![grid];
        field_children.extend(duplicate_note);
        field_children.extend(popover);
        space_profile_field(
            SpaceProfileFieldProps {
                label: div().child(t("space:profile.traits")).into_any_element(),
                description: Some(t("space:profile.traitsHint")),
                count: Some((self.traits.len(), SPACE_TRAIT_LIMIT)),
                header_action: None,
            },
            field_children,
            cx,
        )
    }

    fn trait_bounds(&mut self, slot_id: u64) -> BoundsCell {
        self.trait_slot_bounds
            .entry(slot_id)
            .or_insert_with(|| Rc::new(Cell::new(None)))
            .clone()
    }
}
