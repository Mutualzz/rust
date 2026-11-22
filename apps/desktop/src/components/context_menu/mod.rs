pub mod comment_context_menu;
pub mod editable_context_menu;
pub mod message_context_menu;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Context, FocusHandle, KeyDownEvent, Pixels, Point, SharedString,
    Window, anchored, deferred, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DividerColor, DividerProps, HorizontalAlign,
    PaperProps, PaperVariant, StyledTypography, divider, paper,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, ShapeValue, Size, SizeValue, SurfaceRole,
    TypographyColor, TypographyColorValue, Variant, theme_spacing,
};

use crate::components::context_item::{ContextItem, context_item};

const MENU_PRIORITY: usize = 3;
const SUBMENU_PRIORITY: usize = 4;
const MENU_MIN_WIDTH: f32 = 160.0;
const MENU_RADIUS: f32 = 8.0;
const MENU_SHADOW: usize = 2;
const DIVIDER_OPACITY: f32 = 0.5;
const SUBMENU_ITEM_RADIUS: f32 = 6.0;
const SUBMENU_ARROW_SIZE: f32 = 12.0;
const SUBMENU_SIDE_OFFSET: f32 = 3.0;
const SUBMENU_TOP_OFFSET: f32 = 2.0;
const SUBMENU_CLOSE_DELAY: Duration = Duration::from_millis(140);

pub type ContextMenuElement =
    std::rc::Rc<dyn Fn(gpui::Entity<ContextMenu>, &mut App) -> AnyElement>;

pub struct ContextSubmenu {
    pub label: SharedString,
    pub arrow: (IconName, Weight),
    pub items: Vec<ContextItem>,
    pub elements: Vec<ContextMenuElement>,
    pub disabled: bool,
    pub max_height: Option<f32>,
    pub empty_text: Option<SharedString>,
    pub start_icon: Option<(IconName, Weight)>,
    pub on_click: Option<crate::components::context_item::ContextItemAction>,
    pub divider_before: Option<usize>,
}

pub enum ContextMenuEntry {
    Item(ContextItem),
    Element(ContextMenuElement),
    Submenu(ContextSubmenu),
    Divider,
    MutedDivider,
}

pub struct ContextMenu {
    focus_handle: FocusHandle,
    previous_focus: Option<FocusHandle>,
    open: bool,
    position: Point<Pixels>,
    anchor_bottom: bool,
    hidden_at: Option<Instant>,
    elevation: u8,
    entries: Vec<ContextMenuEntry>,
    open_submenu: Option<usize>,
    submenu_close_generation: usize,
    submenu_anchors: Vec<Rc<Cell<Option<Bounds<Pixels>>>>>,
    submenu_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl ContextMenu {
    pub fn entity<View: 'static>(cx: &mut Context<View>) -> gpui::Entity<Self> {
        cx.new(|cx| Self {
            focus_handle: cx.focus_handle(),
            previous_focus: None,
            open: false,
            position: Point::default(),
            anchor_bottom: false,
            hidden_at: None,
            elevation: 0,
            entries: Vec::new(),
            open_submenu: None,
            submenu_close_generation: 0,
            submenu_anchors: Vec::new(),
            submenu_bounds: Rc::new(Cell::new(None)),
        })
    }

    pub fn show_above(
        &mut self,
        position: Point<Pixels>,
        elevation: u8,
        entries: Vec<ContextMenuEntry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show(position, elevation, entries, window, cx);
        self.anchor_bottom = true;
    }

    pub fn show(
        &mut self,
        position: Point<Pixels>,
        elevation: u8,
        entries: Vec<ContextMenuEntry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open {
            self.previous_focus = window.focused(cx);
        }
        self.anchor_bottom = false;
        self.position = position;
        self.elevation = elevation;
        self.submenu_anchors = entries.iter().map(|_| Rc::new(Cell::new(None))).collect();
        self.entries = entries;
        self.open_submenu = None;
        self.submenu_bounds.set(None);
        self.open = true;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub fn refresh(&mut self, entries: Vec<ContextMenuEntry>, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        if entries.len() != self.submenu_anchors.len() {
            self.submenu_anchors = entries.iter().map(|_| Rc::new(Cell::new(None))).collect();
            self.open_submenu = None;
        }
        self.entries = entries;
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn hidden_within(&self, duration: Duration) -> bool {
        self.hidden_at
            .is_some_and(|hidden_at| hidden_at.elapsed() < duration)
    }

    pub fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.hidden_at = Some(Instant::now());
        self.open_submenu = None;
        self.submenu_bounds.set(None);
        if let Some(previous_focus) = self.previous_focus.take() {
            window.focus(&previous_focus, cx);
        }
        cx.notify();
    }

    fn open_submenu(&mut self, index: usize, cx: &mut Context<Self>) {
        self.submenu_close_generation += 1;
        if self.open_submenu != Some(index) {
            self.open_submenu = Some(index);
            self.submenu_bounds.set(None);
            cx.notify();
        }
    }

    fn cancel_submenu_close(&mut self) {
        self.submenu_close_generation += 1;
    }

    fn schedule_submenu_close(&mut self, cx: &mut Context<Self>) {
        self.submenu_close_generation += 1;
        let generation = self.submenu_close_generation;
        cx.spawn(async move |menu, cx| {
            cx.background_executor().timer(SUBMENU_CLOSE_DELAY).await;
            let _ = menu.update(cx, |menu, cx| {
                if menu.submenu_close_generation == generation {
                    menu.open_submenu = None;
                    menu.submenu_bounds.set(None);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn submenu_row(
        &self,
        index: usize,
        submenu: &ContextSubmenu,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let primary_text = cx.theme().typography.colors.primary;
        let anchor = self.submenu_anchors[index].clone();
        let (arrow_name, arrow_weight) = submenu.arrow;
        let start_icon = submenu.start_icon;
        let on_click = submenu.on_click.clone();
        div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                anchor.set(children_bounds.first().copied());
            })
            .id(("context-submenu", index))
            .when(!submenu.disabled, |row| {
                row.on_hover(cx.listener(move |menu, hovered: &bool, _window, cx| {
                    if *hovered {
                        menu.open_submenu(index, cx);
                    } else {
                        menu.schedule_submenu_close(cx);
                    }
                }))
            })
            .child(
                Button::new(
                    ("context-submenu-button", index),
                    submenu.label.clone(),
                    ButtonProps {
                        variant: Variant::Plain,
                        color: ButtonColor::from(Color::Primary),
                        text_color: Some(ColorValue::Custom(primary_text)),
                        size: SizeValue::Size(Size::Sm),
                        shape: ShapeValue::Radius(SUBMENU_ITEM_RADIUS),
                        horizontal_align: HorizontalAlign::Left,
                        full_width: true,
                        disabled: submenu.disabled,
                        ..ButtonProps::default()
                    },
                )
                .when_some(start_icon, |button, (name, weight)| {
                    button.start_decorator(Icon::new(name).weight(weight))
                })
                .end_decorator(
                    Icon::new(arrow_name)
                        .weight(arrow_weight)
                        .size(px(SUBMENU_ARROW_SIZE))
                        .color(primary_text),
                )
                .when_some(on_click, |button, on_click| {
                    button.on_click(cx.listener(move |menu, _event, window, cx| {
                        on_click(window, cx);
                        menu.hide(window, cx);
                    }))
                }),
            )
            .into_any_element()
    }

    fn submenu_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let index = self.open_submenu?;
        let ContextMenuEntry::Submenu(submenu) = self.entries.get(index)? else {
            return None;
        };
        let anchor = self.submenu_anchors.get(index)?.get()?;
        let menu = cx.entity();
        let shadow = cx.theme().shadow(MENU_SHADOW);
        let primary_text = cx.theme().typography.colors.primary;
        let divider_before = submenu.divider_before;
        let mut items: Vec<AnyElement> = Vec::new();
        for (item_index, item) in submenu.items.iter().enumerate() {
            if divider_before == Some(item_index) {
                items.push(
                    divider(DividerProps::default(), cx)
                        .opacity(DIVIDER_OPACITY)
                        .into_any_element(),
                );
            }
            items.push(
                context_item(
                    item.clone(),
                    SharedString::from(format!("context-submenu-{index}-item-{item_index}")),
                    menu.clone(),
                    cx,
                )
                .into_any_element(),
            );
        }
        let elements: Vec<AnyElement> = submenu
            .elements
            .iter()
            .map(|build| build(menu.clone(), cx))
            .collect();
        let has_content = !items.is_empty() || !elements.is_empty();
        let empty = submenu
            .empty_text
            .clone()
            .filter(|_| !has_content)
            .map(|text| {
                div()
                    .typography(mutualzz_ui_core::TypographyLevel::BodySm)
                    .px(theme_spacing(2.0))
                    .py(theme_spacing(1.0))
                    .child(text)
                    .into_any_element()
            });
        let max_height = submenu.max_height;
        let content = div()
            .id(("context-submenu-content", index))
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .when_some(max_height, |content, height| {
                content.max_h(px(height)).overflow_y_scroll()
            })
            .children(items)
            .children(elements)
            .children(empty);
        let panel_bounds = self.submenu_bounds.clone();
        Some(
            deferred(
                anchored()
                    .position(point(
                        anchor.right() + theme_spacing(SUBMENU_SIDE_OFFSET),
                        anchor.top() - theme_spacing(SUBMENU_TOP_OFFSET),
                    ))
                    .snap_to_window()
                    .child(
                        div()
                            .on_children_prepainted(move |children_bounds, _window, _cx| {
                                panel_bounds.set(children_bounds.first().copied());
                            })
                            .child(
                                paper(
                                    PaperProps {
                                        variant: PaperVariant::Plain,
                                        elevation: self.elevation,
                                        text_color: TypographyColorValue::Custom(primary_text),
                                        surface_role: Some(SurfaceRole::Overlay(
                                            OverlaySurfaceRole::Menu,
                                        )),
                                        ..PaperProps::default()
                                    },
                                    cx,
                                )
                                .id(("context-submenu-panel", index))
                                .transition_properties(
                                    &[gpui::TransitionProperty::Background],
                                    mutualzz_ui::QUICK_TRANSITION,
                                    gpui::css_ease,
                                )
                                .on_hover(cx.listener(|menu, hovered: &bool, _window, cx| {
                                    if *hovered {
                                        menu.cancel_submenu_close();
                                    } else {
                                        menu.schedule_submenu_close(cx);
                                    }
                                }))
                                .flex_col()
                                .gap(theme_spacing(1.0))
                                .p(theme_spacing(2.0))
                                .min_w(px(MENU_MIN_WIDTH))
                                .rounded(px(MENU_RADIUS))
                                .shadow(shadow)
                                .occlude()
                                .child(mutualzz_ui::occluder())
                                .child(content),
                            ),
                    ),
            )
            .with_priority(SUBMENU_PRIORITY)
            .into_any_element(),
        )
    }
}

impl Render for ContextMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let menu = cx.entity();
        let shadow = cx.theme().shadow(MENU_SHADOW);
        let primary_text = cx.theme().typography.colors.primary;
        let children: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                ContextMenuEntry::Item(item) => {
                    context_item(item.clone(), ("context-item", index), menu.clone(), cx)
                        .into_any_element()
                }
                ContextMenuEntry::Element(build) => build(menu.clone(), cx),
                ContextMenuEntry::Submenu(submenu) => self.submenu_row(index, submenu, cx),
                ContextMenuEntry::Divider => divider(DividerProps::default(), cx)
                    .opacity(DIVIDER_OPACITY)
                    .into_any_element(),
                ContextMenuEntry::MutedDivider => divider(
                    DividerProps {
                        line_color: DividerColor::Typography(TypographyColor::Muted),
                        ..DividerProps::default()
                    },
                    cx,
                )
                .into_any_element(),
            })
            .collect();
        let submenu_panel = self.submenu_panel(cx);
        let submenu_bounds = self.submenu_bounds.clone();

        div()
            .child(
                deferred(
                    anchored()
                        .position(self.position)
                        .when(self.anchor_bottom, |menu| {
                            menu.anchor(gpui::Anchor::BottomLeft)
                        })
                        .snap_to_window()
                        .child(
                            paper(
                                PaperProps {
                                    variant: PaperVariant::Outlined,
                                    elevation: self.elevation,
                                    text_color: TypographyColorValue::Custom(primary_text),
                                    surface_role: Some(SurfaceRole::Overlay(
                                        OverlaySurfaceRole::Menu,
                                    )),
                                    ..PaperProps::default()
                                },
                                cx,
                            )
                            .id("context-menu")
                            .transition_properties(
                                &[gpui::TransitionProperty::Background],
                                mutualzz_ui::QUICK_TRANSITION,
                                gpui::css_ease,
                            )
                            .track_focus(&self.focus_handle)
                            .flex_col()
                            .gap(theme_spacing(1.0))
                            .p(theme_spacing(2.0))
                            .min_w(px(MENU_MIN_WIDTH))
                            .rounded(px(MENU_RADIUS))
                            .shadow(shadow)
                            .occlude()
                            .on_key_down(cx.listener(|menu, event: &KeyDownEvent, window, cx| {
                                if event.keystroke.key == "escape" {
                                    menu.hide(window, cx);
                                }
                            }))
                            .on_mouse_down_out(cx.listener(
                                move |menu, event: &gpui::MouseDownEvent, window, cx| {
                                    if submenu_bounds
                                        .get()
                                        .is_some_and(|bounds| bounds.contains(&event.position))
                                    {
                                        return;
                                    }
                                    menu.hide(window, cx);
                                },
                            ))
                            .child(mutualzz_ui::occluder())
                            .children(children),
                        ),
                )
                .with_priority(MENU_PRIORITY),
            )
            .children(submenu_panel)
            .into_any_element()
    }
}
