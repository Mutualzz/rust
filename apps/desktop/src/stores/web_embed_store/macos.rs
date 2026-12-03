use std::cell::{Cell, RefCell};
use std::ptr::{NonNull, null};
use std::rc::Rc;

use gpui::{Bounds, Pixels};
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSView, NSWindow};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::{CAShapeLayer, CATransaction, kCAFillRuleEvenOdd};
use raw_window_handle::{
    AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle,
};
use tokio::sync::mpsc::UnboundedSender;
use wry::http::{HeaderMap, HeaderValue, header::REFERER};
use wry::{NewWindowResponse, PageLoadEvent, WebView, WebViewBuilder, WebViewExtMacOS};

use super::disjoint::disjoint_cutouts;
use super::{EMBED_REFERRER, EmbedContent, EmbedCutout, EmbedEvent};

const OFF_SCREEN_LEFT: f64 = -10_000.0;
const INITIAL_WIDTH: f64 = 480.0;
const INITIAL_HEIGHT: f64 = 270.0;

#[derive(Default)]
pub struct ClipViewIvars {
    holes: RefCell<Vec<CGRect>>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ClipViewIvars]
    #[name = "MutualzzEmbedClipView"]
    struct ClipView;

    impl ClipView {
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, point: CGPoint) -> Option<Retained<NSView>> {
            self.hit_view(point)
        }
    }
);

impl ClipView {
    fn hit_view(&self, point: CGPoint) -> Option<Retained<NSView>> {
        let superview = unsafe { self.superview() };
        let local = self.convertPoint_fromView(point, superview.as_deref());
        let in_hole = self
            .ivars()
            .holes
            .borrow()
            .iter()
            .any(|hole| contains(hole, local));
        if in_hole {
            return None;
        }
        unsafe { msg_send![super(self), hitTest: point] }
    }

    fn new(frame: CGRect, marker: MainThreadMarker) -> Retained<Self> {
        let view = Self::alloc(marker).set_ivars(ClipViewIvars::default());
        unsafe { msg_send![super(view), initWithFrame: frame] }
    }
}

impl HasWindowHandle for ClipView {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let view = NonNull::from(self).cast();
        let raw = RawWindowHandle::AppKit(AppKitWindowHandle::new(view));
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn contains(rect: &CGRect, point: CGPoint) -> bool {
    point.x >= rect.origin.x
        && point.x < rect.origin.x + rect.size.width
        && point.y >= rect.origin.y
        && point.y < rect.origin.y + rect.size.height
}

fn rect(left: f64, top: f64, width: f64, height: f64, host_height: f64) -> CGRect {
    CGRect::new(
        CGPoint::new(left, host_height - top - height),
        CGSize::new(width, height),
    )
}

fn add_rounded_rect(path: &CGMutablePath, rect: CGRect, radius: f64) {
    if rect.size.width <= 0.0 || rect.size.height <= 0.0 {
        return;
    }
    let radius = radius
        .min(rect.size.width / 2.0)
        .min(rect.size.height / 2.0)
        .max(0.0);
    unsafe { CGMutablePath::add_rounded_rect(Some(path), null(), rect, radius, radius) };
}

#[derive(Clone, Copy)]
struct PointScale {
    scale: f64,
    backing: f64,
}

impl PointScale {
    fn points(self, value: Pixels) -> f64 {
        (f64::from(f32::from(value)) * self.scale).round() / self.backing
    }

    fn radius(self, value: f32) -> f64 {
        f64::from(value) * self.scale / self.backing
    }
}

pub struct NativeEmbed {
    webview: WebView,
    container: Retained<ClipView>,
    mask: Retained<CAShapeLayer>,
    parent: Retained<NSView>,
    loaded: Rc<Cell<bool>>,
}

impl NativeEmbed {
    pub fn create(
        parent: isize,
        key: &str,
        content: &EmbedContent,
        events: UnboundedSender<EmbedEvent>,
    ) -> anyhow::Result<Self> {
        let marker = MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("web embeds need the main thread"))?;
        let parent = unsafe { Retained::retain(parent as *mut NSView) }
            .ok_or_else(|| anyhow::anyhow!("the window has no view"))?;
        if parent.window().is_none() {
            anyhow::bail!("the view has no window");
        }
        let frame = CGRect::new(
            CGPoint::new(OFF_SCREEN_LEFT, 0.0),
            CGSize::new(INITIAL_WIDTH, INITIAL_HEIGHT),
        );
        let container = ClipView::new(frame, marker);
        container.setWantsLayer(true);
        let mask = CAShapeLayer::new();
        unsafe { mask.setFillRule(kCAFillRuleEvenOdd) };
        parent.addSubview(&container);

        let loaded = Rc::new(Cell::new(false));
        let builder = match content {
            EmbedContent::Url(url) => {
                let mut headers = HeaderMap::new();
                headers.insert(REFERER, HeaderValue::from_static(EMBED_REFERRER));
                WebViewBuilder::new().with_url_and_headers(url, headers)
            }
            EmbedContent::Html(html) => WebViewBuilder::new().with_html(html),
        };
        let page_loaded = loaded.clone();
        let load_events = events.clone();
        let message_events = events.clone();
        let message_key = key.to_owned();
        let webview = builder
            .with_autoplay(true)
            .with_focused(false)
            .with_accept_first_mouse(true)
            .with_background_color((0, 0, 0, 0))
            .with_new_window_req_handler(move |requested_url, _features| {
                let _ = events.send(EmbedEvent::OpenUrl(requested_url));
                NewWindowResponse::Deny
            })
            .with_ipc_handler(move |request| {
                let _ = message_events.send(EmbedEvent::Message {
                    key: message_key.clone(),
                    body: request.body().clone(),
                });
            })
            .with_on_page_load_handler(move |event, _url| match event {
                PageLoadEvent::Started => page_loaded.set(false),
                PageLoadEvent::Finished => {
                    page_loaded.set(true);
                    let _ = load_events.send(EmbedEvent::Loaded);
                }
            })
            .build_as_child(&*container)
            .inspect_err(|_error| container.removeFromSuperview())?;
        Ok(Self {
            webview,
            container,
            mask,
            parent,
            loaded,
        })
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded.get()
    }

    pub fn evaluate(&self, script: &str) {
        let _ = self.webview.evaluate_script(script);
    }

    fn window(&self) -> Option<Retained<NSWindow>> {
        self.parent.window()
    }

    pub fn show(
        &self,
        visible: Bounds<Pixels>,
        full: Bounds<Pixels>,
        radius: f32,
        scale: f32,
        cutouts: &[EmbedCutout],
    ) {
        let Some(window) = self.window() else {
            return;
        };
        let points = PointScale {
            scale: f64::from(scale),
            backing: window.backingScaleFactor(),
        };
        let left = points.points(visible.origin.x);
        let top = points.points(visible.origin.y);
        let width = points.points(visible.size.width);
        let height = points.points(visible.size.height);
        let local = |bounds: Bounds<Pixels>| {
            rect(
                points.points(bounds.origin.x) - left,
                points.points(bounds.origin.y) - top,
                points.points(bounds.size.width),
                points.points(bounds.size.height),
                height,
            )
        };
        let parent_height = self.parent.bounds().size.height;
        let frame = if self.parent.isFlipped() {
            CGRect::new(CGPoint::new(left, top), CGSize::new(width, height))
        } else {
            rect(left, top, width, height, parent_height)
        };
        let page = local(full);
        let path = CGMutablePath::new();
        add_rounded_rect(&path, page, points.radius(radius));
        let mut holes = Vec::new();
        for cutout in disjoint_cutouts(cutouts) {
            let hole = local(cutout.bounds);
            add_rounded_rect(&path, hole, points.radius(cutout.radius));
            holes.push(hole);
        }

        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.container.setFrame(frame);
        self.webview.webview().setFrame(page);
        self.mask.setPath(Some(&path));
        if let Some(layer) = self.container.layer() {
            layer.setMasksToBounds(true);
            unsafe { layer.setMask(Some(&self.mask)) };
        }
        self.container.setHidden(false);
        CATransaction::commit();
        self.container.ivars().holes.replace(holes);
    }

    pub fn hide(&self) {
        self.return_focus();
        self.container.setHidden(true);
    }

    pub fn return_focus(&self) {
        let Some(window) = self.window() else {
            return;
        };
        let holds_focus = window
            .firstResponder()
            .and_then(|responder| responder.downcast::<NSView>().ok())
            .is_some_and(|view| view.isDescendantOf(&self.container));
        if holds_focus {
            window.makeFirstResponder(Some(&self.parent));
        }
    }
}

impl Drop for NativeEmbed {
    fn drop(&mut self) {
        self.return_focus();
        self.container.removeFromSuperview();
    }
}
