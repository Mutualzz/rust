use std::rc::Rc;

use gpui::{App, Context, Entity, FocusHandle, Pixels, ScrollHandle, Task, Window, point, px};

use crate::components::settings::SettingsAction;
use crate::components::settings::types::{
    SettingsAliases, SettingsCategory, SettingsDraft, SettingsLocation, resolve_settings_location,
};
use crate::components::smooth_scroll::smooth_scroll_to;

const ACTIVE_OFFSET: f32 = 96.0;
const END_TOLERANCE: f32 = 2.0;

struct ScrollRequest {
    subcategory_id: &'static str,
    animated: bool,
}

pub struct SettingsState {
    categories: Vec<SettingsCategory>,
    aliases: SettingsAliases,
    address: String,
    drafts: Vec<SettingsDraft>,
    pending_leave: Option<SettingsAction>,
    nav_open: bool,
    scroll: ScrollHandle,
    scroll_area: String,
    scroll_request: Option<ScrollRequest>,
    scroll_task: Option<Task<()>>,
    scroll_locked: bool,
    last_offset: Pixels,
    content_focus: FocusHandle,
}

impl SettingsState {
    pub fn new(
        address: impl Into<String>,
        aliases: SettingsAliases,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            categories: Vec::new(),
            aliases,
            address: address.into(),
            drafts: Vec::new(),
            pending_leave: None,
            nav_open: false,
            scroll: ScrollHandle::new(),
            scroll_area: String::new(),
            scroll_request: None,
            scroll_task: None,
            scroll_locked: false,
            last_offset: px(0.0),
            content_focus: cx.focus_handle(),
        }
    }

    pub fn categories(&self) -> &[SettingsCategory] {
        &self.categories
    }

    pub fn location(&self) -> Option<SettingsLocation> {
        resolve_settings_location(&self.categories, &self.address, self.aliases)
    }

    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    pub fn content_focus(&self) -> &FocusHandle {
        &self.content_focus
    }

    pub fn nav_open(&self) -> bool {
        self.nav_open
    }

    pub fn toggle_nav(&mut self, cx: &mut Context<Self>) {
        self.nav_open = !self.nav_open;
        cx.notify();
    }

    pub fn drafts(&self) -> &[SettingsDraft] {
        &self.drafts
    }

    pub fn is_dirty(&self) -> bool {
        !self.drafts.is_empty()
    }

    pub fn pending_leave(&self) -> Option<SettingsAction> {
        self.pending_leave.clone()
    }

    pub fn close_leave_confirm(&mut self, cx: &mut Context<Self>) {
        self.pending_leave = None;
        cx.notify();
    }

    fn prepare(&mut self, categories: Vec<SettingsCategory>) -> Option<SettingsLocation> {
        self.categories = categories;
        self.drafts.clear();
        let location = self.location();
        let scroll_area = location
            .as_ref()
            .map(SettingsLocation::scroll_area)
            .unwrap_or_default();
        if self.scroll_area != scroll_area {
            self.scroll_area = scroll_area;
            self.scroll = ScrollHandle::new();
            self.scroll_task = None;
            self.scroll_locked = false;
            self.last_offset = px(0.0);
            self.scroll_request = location
                .as_ref()
                .filter(|location| location.page.is_stacked())
                .and_then(|location| location.subcategory)
                .map(|subcategory| ScrollRequest {
                    subcategory_id: subcategory.id,
                    animated: false,
                });
        }
        location
    }

    pub fn unlock_scroll(&mut self) {
        self.scroll_locked = false;
        self.scroll_task = None;
    }

    fn sync_stack(&mut self, location: &SettingsLocation, cx: &mut Context<Self>) -> bool {
        if !location.page.is_stacked() {
            return true;
        }
        let subcategories = &location.page.subcategories;
        let container = self.scroll.bounds();
        let tops: Option<Vec<Pixels>> = (0..subcategories.len())
            .map(|index| {
                self.scroll
                    .bounds_for_item(index)
                    .map(|bounds| bounds.top() - container.top())
            })
            .collect();
        let Some(tops) = tops else {
            return false;
        };
        if let Some(request) = self.scroll_request.take() {
            let Some(index) = subcategories
                .iter()
                .position(|subcategory| subcategory.id == request.subcategory_id)
            else {
                return true;
            };
            let target = if index == 0 { px(0.0) } else { tops[index] };
            let target = (-target).clamp(-self.scroll.max_offset().y, px(0.0));
            self.scroll_locked = true;
            if request.animated {
                self.scroll_task = Some(smooth_scroll_to(self.scroll.clone(), target, cx));
            } else {
                self.scroll.set_offset(point(px(0.0), target));
            }
            self.last_offset = self.scroll.offset().y;
            return true;
        }
        let offset = self.scroll.offset().y;
        if offset == self.last_offset {
            return true;
        }
        self.last_offset = offset;
        if self.scroll_locked {
            return true;
        }
        let at_end = -offset + px(END_TOLERANCE) >= self.scroll.max_offset().y;
        let current = if at_end {
            subcategories.len() - 1
        } else {
            current_section(&tops, -offset)
        };
        self.address = format!("{}/{}", location.page.id, subcategories[current].id);
        true
    }

    pub fn go_to(&mut self, address: &str, cx: &mut Context<Self>) {
        let next = resolve_settings_location(&self.categories, address, self.aliases);
        self.address = address.to_owned();
        self.nav_open = false;
        self.scroll_request = next
            .filter(|next| next.page.is_stacked() && next.scroll_area() == self.scroll_area)
            .and_then(|next| next.subcategory)
            .map(|subcategory| ScrollRequest {
                subcategory_id: subcategory.id,
                animated: !mutualzz_ui::reduced_motion(),
            });
        cx.notify();
    }
}

fn current_section(tops: &[Pixels], scroll_top: Pixels) -> usize {
    tops.iter()
        .rposition(|top| *top <= scroll_top + px(ACTIVE_OFFSET))
        .unwrap_or(0)
}

pub fn begin_frame(
    state: &Entity<SettingsState>,
    categories: Vec<SettingsCategory>,
    window: &mut Window,
    cx: &mut App,
) -> Option<SettingsLocation> {
    let (location, settled) = state.update(cx, |state, cx| {
        let location = state.prepare(categories);
        let settled = location
            .as_ref()
            .is_none_or(|location| state.sync_stack(location, cx));
        (state.location(), settled)
    });
    if !settled {
        window.request_animation_frame();
    }
    location
}

fn restore_focus(state: &Entity<SettingsState>, window: &mut Window) {
    let state = state.clone();
    window.on_next_frame(move |window, cx| {
        let lost = window
            .focused(cx)
            .is_none_or(|focused| !focused.is_rendered(window));
        if lost {
            let content_focus = state.read(cx).content_focus.clone();
            window.focus(&content_focus, cx);
        }
    });
    window.refresh();
}

pub fn navigate(
    state: &Entity<SettingsState>,
    address: impl Into<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let address = address.into();
    let keeps_drafts = {
        let current = state.read(cx);
        let next = resolve_settings_location(&current.categories, &address, current.aliases);
        match (current.location(), next) {
            (Some(location), Some(next)) => {
                location.page.id == next.page.id
                    && (next.page.is_stacked() || location.subcategory == next.subcategory)
            }
            _ => false,
        }
    };
    let proceed_state = state.clone();
    let proceed: SettingsAction = Rc::new(move |window, cx| {
        proceed_state.update(cx, |state, cx| state.go_to(&address, cx));
        restore_focus(&proceed_state, window);
    });
    if keeps_drafts {
        proceed(window, cx);
    } else {
        leave(state, proceed, window, cx);
    }
}

pub fn leave(
    state: &Entity<SettingsState>,
    proceed: SettingsAction,
    window: &mut Window,
    cx: &mut App,
) {
    if !state.read(cx).is_dirty() {
        proceed(window, cx);
        return;
    }
    state.update(cx, |state, cx| {
        state.pending_leave = Some(proceed);
        cx.notify();
    });
}

pub fn guarded(state: &Entity<SettingsState>, action: SettingsAction) -> SettingsAction {
    let state = state.clone();
    Rc::new(move |window, cx| leave(&state, action.clone(), window, cx))
}

pub fn keep_editing(state: &Entity<SettingsState>, window: &mut Window, cx: &mut App) {
    state.update(cx, |state, cx| state.close_leave_confirm(cx));
    restore_focus(state, window);
}

pub fn register_draft(state: &Entity<SettingsState>, draft: SettingsDraft, cx: &mut App) {
    state.update(cx, |state, _cx| state.drafts.push(draft));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_section_is_the_last_one_near_the_top() {
        let tops = [px(0.0), px(300.0), px(900.0)];
        assert_eq!(current_section(&tops, px(0.0)), 0);
        assert_eq!(current_section(&tops, px(203.0)), 0);
        assert_eq!(current_section(&tops, px(204.0)), 1);
        assert_eq!(current_section(&tops, px(850.0)), 2);
    }
}
