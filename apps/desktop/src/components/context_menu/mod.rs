pub mod comment_context_menu;
pub mod editable_context_menu;
pub mod message_context_menu;
pub mod post_context_menu;

use std::cell::RefCell;
use std::collections::HashMap;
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
    pub submenus: Vec<ContextSubmenu>,
}

impl ContextSubmenu {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            arrow: (IconName::ArrowRight, Weight::Fill),
            items: Vec::new(),
            elements: Vec::new(),
            disabled: false,
            max_height: None,
            empty_text: None,
            start_icon: None,
            on_click: None,
            divider_before: None,
            submenus: Vec::new(),
        }
    }
}

pub fn group_entries(groups: Vec<Vec<ContextMenuEntry>>) -> Vec<ContextMenuEntry> {
    let mut entries = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !entries.is_empty() {
            entries.push(ContextMenuEntry::Divider);
        }
        entries.extend(group);
    }
    entries
}

pub fn entries_as_elements(
    entries: impl IntoIterator<Item = ContextMenuEntry>,
    id_prefix: &'static str,
) -> Vec<ContextMenuElement> {
    entries
        .into_iter()
        .enumerate()
        .filter_map(|(index, entry)| -> Option<ContextMenuElement> {
            match entry {
                ContextMenuEntry::Item(item) => Some(Rc::new(move |menu, cx| {
                    context_item(
                        item.clone(),
                        SharedString::from(format!("{id_prefix}-{index}")),
                        menu,
                        cx,
                    )
                    .into_any_element()
                })),
                ContextMenuEntry::Element(build) => Some(build),
                ContextMenuEntry::Divider => Some(Rc::new(|_menu, cx| {
                    divider(DividerProps::default(), cx)
                        .opacity(DIVIDER_OPACITY)
                        .into_any_element()
                })),
                ContextMenuEntry::MutedDivider | ContextMenuEntry::Submenu(_) => None,
            }
        })
        .collect()
}

fn path_key(path: &[usize]) -> String {
    path.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join("-")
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
    elevation: i8,
    entries: Vec<ContextMenuEntry>,
    open_path: Vec<usize>,
    hovered_row: Option<Vec<usize>>,
    hovered_panels: Vec<bool>,
    submenu_close_generation: usize,
    row_anchors: Rc<RefCell<HashMap<Vec<usize>, Bounds<Pixels>>>>,
    panel_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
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
            open_path: Vec::new(),
            hovered_row: None,
            hovered_panels: Vec::new(),
            submenu_close_generation: 0,
            row_anchors: Rc::new(RefCell::new(HashMap::new())),
            panel_bounds: Rc::new(RefCell::new(Vec::new())),
        })
    }

    pub fn show_above(
        &mut self,
        position: Point<Pixels>,
        elevation: i8,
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
        elevation: i8,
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
        self.entries = entries;
        self.reset_submenus();
        self.open = true;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub fn refresh(&mut self, entries: Vec<ContextMenuEntry>, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        let entry_count_changed = entries.len() != self.entries.len();
        self.entries = entries;
        if entry_count_changed || self.submenu_at(&self.open_path).is_none() {
            self.reset_submenus();
        }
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
        self.reset_submenus();
        if let Some(previous_focus) = self.previous_focus.take() {
            window.focus(&previous_focus, cx);
        }
        cx.notify();
    }

    fn reset_submenus(&mut self) {
        self.open_path.clear();
        self.hovered_row = None;
        self.hovered_panels.clear();
        self.row_anchors.borrow_mut().clear();
        self.panel_bounds.borrow_mut().clear();
    }

    fn submenu_at(&self, path: &[usize]) -> Option<&ContextSubmenu> {
        let (first, rest) = path.split_first()?;
        let Some(ContextMenuEntry::Submenu(top_submenu)) = self.entries.get(*first) else {
            return None;
        };
        let mut submenu = top_submenu;
        for child_index in rest {
            submenu = submenu.submenus.get(*child_index)?;
        }
        Some(submenu)
    }

    fn truncate_open_path(&mut self, depth: usize) {
        self.open_path.truncate(depth);
        self.hovered_panels.truncate(depth);
        self.panel_bounds.borrow_mut().truncate(depth);
    }

    fn open_submenu(&mut self, path: Vec<usize>, cx: &mut Context<Self>) {
        self.submenu_close_generation += 1;
        self.hovered_row = Some(path.clone());
        if self.open_path != path {
            self.truncate_open_path(path.len().saturating_sub(1));
            self.open_path = path;
            cx.notify();
        }
    }

    fn leave_submenu_row(&mut self, path: &[usize], cx: &mut Context<Self>) {
        if self.hovered_row.as_deref() == Some(path) {
            self.hovered_row = None;
        }
        self.schedule_submenu_close(cx);
    }

    fn set_panel_hovered(&mut self, depth: usize, hovered: bool, cx: &mut Context<Self>) {
        if self.hovered_panels.len() < depth {
            self.hovered_panels.resize(depth, false);
        }
        self.hovered_panels[depth - 1] = hovered;
        if !hovered {
            self.schedule_submenu_close(cx);
        }
    }

    fn schedule_submenu_close(&mut self, cx: &mut Context<Self>) {
        self.submenu_close_generation += 1;
        let generation = self.submenu_close_generation;
        cx.spawn(async move |menu, cx| {
            cx.background_executor().timer(SUBMENU_CLOSE_DELAY).await;
            let _ = menu.update(cx, |menu, cx| {
                if menu.submenu_close_generation == generation {
                    menu.close_unhovered_submenus(cx);
                }
            });
        })
        .detach();
    }

    fn close_unhovered_submenus(&mut self, cx: &mut Context<Self>) {
        let deepest_hovered_panel = self
            .hovered_panels
            .iter()
            .rposition(|hovered| *hovered)
            .map_or(0, |index| index + 1);
        let hovered_row_depth = self
            .hovered_row
            .as_ref()
            .filter(|row| self.open_path.starts_with(row))
            .map_or(0, Vec::len);
        let keep = deepest_hovered_panel.max(hovered_row_depth);
        if self.open_path.len() > keep {
            self.truncate_open_path(keep);
            cx.notify();
        }
    }

    fn submenu_row(
        &self,
        path: Vec<usize>,
        submenu: &ContextSubmenu,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let primary_text = cx.theme().typography.colors.primary;
        let anchors = self.row_anchors.clone();
        let key = path_key(&path);
        let anchor_path = path.clone();
        let (arrow_name, arrow_weight) = submenu.arrow;
        let start_icon = submenu.start_icon;
        let on_click = submenu.on_click.clone();
        div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                if let Some(bounds) = children_bounds.first().copied() {
                    anchors.borrow_mut().insert(anchor_path.clone(), bounds);
                }
            })
            .id(SharedString::from(format!("context-submenu-{key}")))
            .when(!submenu.disabled, |row| {
                row.on_hover(cx.listener(move |menu, hovered: &bool, _window, cx| {
                    if *hovered {
                        menu.open_submenu(path.clone(), cx);
                    } else {
                        menu.leave_submenu_row(&path, cx);
                    }
                }))
            })
            .child(
                Button::new(
                    SharedString::from(format!("context-submenu-button-{key}")),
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

    fn submenu_panel(&self, depth: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let path = self.open_path.get(..depth)?.to_vec();
        let submenu = self.submenu_at(&path)?;
        let anchor = self.row_anchors.borrow().get(&path).copied()?;
        let key = path_key(&path);
        let menu = cx.entity();
        let shadow = cx.theme().shadow(MENU_SHADOW);
        let primary_text = cx.theme().typography.colors.primary;
        let divider_before = submenu.divider_before;
        let nested_rows: Vec<AnyElement> = submenu
            .submenus
            .iter()
            .enumerate()
            .map(|(child_index, child)| {
                let mut child_path = path.clone();
                child_path.push(child_index);
                self.submenu_row(child_path, child, cx)
            })
            .collect();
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
                    SharedString::from(format!("context-submenu-{key}-item-{item_index}")),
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
        let nested_divider =
            (!nested_rows.is_empty() && (!items.is_empty() || !elements.is_empty())).then(|| {
                divider(DividerProps::default(), cx)
                    .opacity(DIVIDER_OPACITY)
                    .into_any_element()
            });
        let has_content = !items.is_empty() || !elements.is_empty() || !nested_rows.is_empty();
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
            .id(SharedString::from(format!("context-submenu-content-{key}")))
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .when_some(max_height, |content, height| {
                content.max_h(px(height)).overflow_y_scroll()
            })
            .children(nested_rows)
            .children(nested_divider)
            .children(items)
            .children(elements)
            .children(empty);
        let panel_bounds = self.panel_bounds.clone();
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
                                let mut panel_bounds = panel_bounds.borrow_mut();
                                if panel_bounds.len() < depth {
                                    panel_bounds.resize(depth, None);
                                }
                                panel_bounds[depth - 1] = children_bounds.first().copied();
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
                                .id(SharedString::from(format!("context-submenu-panel-{key}")))
                                .transition_properties(
                                    &[gpui::TransitionProperty::Background],
                                    mutualzz_ui::QUICK_TRANSITION,
                                    gpui::css_ease,
                                )
                                .on_hover(cx.listener(move |menu, hovered: &bool, _window, cx| {
                                    menu.set_panel_hovered(depth, *hovered, cx)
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
            .with_priority(SUBMENU_PRIORITY + depth - 1)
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
                ContextMenuEntry::Submenu(submenu) => self.submenu_row(vec![index], submenu, cx),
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
        let submenu_panels: Vec<AnyElement> = (1..=self.open_path.len())
            .filter_map(|depth| self.submenu_panel(depth, cx))
            .collect();
        let submenu_bounds = self.panel_bounds.clone();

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
                                        .borrow()
                                        .iter()
                                        .flatten()
                                        .any(|bounds| bounds.contains(&event.position))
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
            .children(submenu_panels)
            .into_any_element()
    }
}
