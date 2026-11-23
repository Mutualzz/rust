use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};
use mutualzz_ui::{PaperProps, PaperVariant, Surface};

static PREFER_EMBOSSED: AtomicBool = AtomicBool::new(false);

pub fn set_prefer_embossed(prefer_embossed: bool) {
    PREFER_EMBOSSED.store(prefer_embossed, Ordering::Relaxed);
}

pub fn prefer_embossed() -> bool {
    PREFER_EMBOSSED.load(Ordering::Relaxed)
}

pub fn with_prefer_embossed<Output>(
    prefer_embossed: bool,
    build: impl FnOnce() -> Output,
) -> Output {
    let previous = PREFER_EMBOSSED.swap(prefer_embossed, Ordering::Relaxed);
    let output = build();
    PREFER_EMBOSSED.store(previous, Ordering::Relaxed);
    output
}

pub struct ScopedPreferEmbossed {
    prefer_embossed: bool,
    child: AnyElement,
}

pub fn scoped_prefer_embossed(
    prefer_embossed: bool,
    child: impl IntoElement,
) -> ScopedPreferEmbossed {
    ScopedPreferEmbossed {
        prefer_embossed,
        child: child.into_any_element(),
    }
}

impl Element for ScopedPreferEmbossed {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let child = &mut self.child;
        let layout_id =
            with_prefer_embossed(self.prefer_embossed, || child.request_layout(window, cx));
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let child = &mut self.child;
        with_prefer_embossed(self.prefer_embossed, || child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        with_prefer_embossed(self.prefer_embossed, || child.paint(window, cx));
    }
}

pub fn embossed<Value>(embossed_value: Value, normal_value: Value) -> Value {
    if prefer_embossed() {
        embossed_value
    } else {
        normal_value
    }
}

pub fn default_props() -> PaperProps {
    PaperProps {
        variant: if prefer_embossed() {
            PaperVariant::Elevation
        } else {
            PaperVariant::Outlined
        },
        ..PaperProps::default()
    }
}

pub fn paper(props: PaperProps, cx: &App) -> Surface {
    mutualzz_ui::paper(
        PaperProps {
            elevation: if props.variant == PaperVariant::Soft {
                0
            } else {
                props.elevation
            },
            ..props
        },
        cx,
    )
}
