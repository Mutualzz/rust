use std::cell::Cell;
use std::panic::Location;
use std::sync::atomic::{AtomicU8, Ordering};

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, Entity, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, IntoElement, LayoutId, MouseMoveEvent, Pixels,
    SharedString, Window,
};

use mutualzz_client::cosmetics::CosmeticAnimationMode;

static COSMETIC_ANIMATION: AtomicU8 = AtomicU8::new(0);

fn encode(mode: CosmeticAnimationMode) -> u8 {
    match mode {
        CosmeticAnimationMode::Always => 0,
        CosmeticAnimationMode::Hover => 1,
        CosmeticAnimationMode::Never => 2,
    }
}

pub fn set_cosmetic_animation(mode: CosmeticAnimationMode) {
    COSMETIC_ANIMATION.store(encode(mode), Ordering::Relaxed);
}

pub fn cosmetic_animation() -> CosmeticAnimationMode {
    match COSMETIC_ANIMATION.load(Ordering::Relaxed) {
        1 => CosmeticAnimationMode::Hover,
        2 => CosmeticAnimationMode::Never,
        _ => CosmeticAnimationMode::Always,
    }
}

pub fn cosmetic_motion_allowed() -> bool {
    !mutualzz_ui::reduced_motion() && cosmetic_animation() != CosmeticAnimationMode::Never
}

pub fn cosmetic_animate(hovered: bool) -> bool {
    cosmetic_motion_allowed() && (cosmetic_animation() != CosmeticAnimationMode::Hover || hovered)
}

thread_local! {
    static HOVERED_SCOPES: Cell<u32> = const { Cell::new(0) };
}

pub fn scope_hovered() -> bool {
    HOVERED_SCOPES.with(|scopes| scopes.get() > 0)
}

fn within_scope<R>(hovered: bool, callback: impl FnOnce() -> R) -> R {
    if !hovered {
        return callback();
    }
    HOVERED_SCOPES.with(|scopes| scopes.set(scopes.get() + 1));
    let result = callback();
    HOVERED_SCOPES.with(|scopes| scopes.set(scopes.get().saturating_sub(1)));
    result
}

pub fn use_cosmetic_animate() -> bool {
    cosmetic_animate(scope_hovered())
}

pub struct CosmeticHoverScope {
    hovered: Entity<bool>,
    child: AnyElement,
}

pub fn cosmetic_hover_scope(
    key: impl Into<SharedString>,
    child: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> CosmeticHoverScope {
    let hovered = window.use_keyed_state(key.into(), cx, |_window, _cx| false);
    CosmeticHoverScope {
        hovered,
        child: child.into_any_element(),
    }
}

impl CosmeticHoverScope {
    fn is_hovered(&self, cx: &App) -> bool {
        *self.hovered.read(cx)
    }
}

impl Element for CosmeticHoverScope {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let hovered = self.is_hovered(cx);
        let layout_id = within_scope(hovered, || self.child.request_layout(window, cx));
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let hovered = self.is_hovered(cx);
        within_scope(hovered, || self.child.prepaint(window, cx));
        hitbox
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hovered = self.is_hovered(cx);
        within_scope(hovered, || self.child.paint(window, cx));
        let state = self.hovered.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |_event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let now_hovered = hitbox.is_hovered(window);
            if *state.read(cx) != now_hovered {
                state.update(cx, |hovered, _cx| *hovered = now_hovered);
                window.refresh();
            }
        });
    }
}
