use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{App, Bounds, EntityId, Global, Hitbox, HitboxBehavior, Pixels, Window};
#[cfg(not(any(windows, target_os = "macos")))]
use gpui::{Corners, px};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

#[cfg(any(target_os = "macos", test))]
mod disjoint;
#[cfg(not(any(windows, target_os = "macos")))]
mod embed_input;
#[cfg(not(any(windows, target_os = "macos")))]
mod hidden_window;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(windows, target_os = "macos")))]
mod off_screen;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(any(windows, target_os = "macos")))]
use off_screen as platform;
#[cfg(not(any(windows, target_os = "macos")))]
pub use off_screen::prepare_environment;

const IDLE_RELEASE: Duration = Duration::from_secs(30);
pub const EMBED_REFERRER: &str = "https://mutualzz.com/";
const HIDDEN_SCRIPT: &str = "window.__mutualzzHidden && window.__mutualzzHidden();";

pub enum EmbedEvent {
    OpenUrl(String),
    Loaded,
    Frame(String),
    Message { key: String, body: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbedContent {
    Url(String),
    Html(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmbedCutout {
    pub bounds: Bounds<Pixels>,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WebEmbedPlacement {
    pub bounds: Bounds<Pixels>,
    pub clip: Bounds<Pixels>,
    pub radius: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct AppliedPlacement {
    visible: Bounds<Pixels>,
    full: Bounds<Pixels>,
    scale: f32,
    cutouts: Vec<EmbedCutout>,
}

enum EmbedState {
    Creating,
    Ready(platform::NativeEmbed),
    Failed,
}

struct WebEmbedEntry {
    content: EmbedContent,
    state: EmbedState,
    control: Option<String>,
    control_applied: Option<String>,
    placement: Option<WebEmbedPlacement>,
    hidden: bool,
    last_frame: u64,
    last_seen: Instant,
    applied: Option<AppliedPlacement>,
    view: Option<EntityId>,
}

pub struct WebEmbedStore {
    embeds: HashMap<String, WebEmbedEntry>,
    messages: HashMap<String, Vec<String>>,
    cutouts: HashMap<String, Vec<EmbedCutout>>,
    previous_cutouts: HashMap<String, Vec<EmbedCutout>>,
    frame: u64,
    parent: Option<isize>,
    scale: f32,
    events: UnboundedSender<EmbedEvent>,
    #[cfg(not(any(windows, target_os = "macos")))]
    input: embed_input::EmbedInput,
}

impl Global for WebEmbedStore {}

pub fn init(cx: &mut App) -> UnboundedReceiver<EmbedEvent> {
    let (events, receiver) = unbounded_channel();
    cx.set_global(WebEmbedStore {
        embeds: HashMap::new(),
        messages: HashMap::new(),
        cutouts: HashMap::new(),
        previous_cutouts: HashMap::new(),
        frame: 0,
        parent: None,
        scale: 1.0,
        events,
        #[cfg(not(any(windows, target_os = "macos")))]
        input: embed_input::EmbedInput::default(),
    });
    #[cfg(not(any(windows, target_os = "macos")))]
    embed_input::forward_keystrokes(cx);
    receiver
}

fn intersect(first: Bounds<Pixels>, second: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
    let intersection = first.intersect(&second);
    (intersection.size.width > Pixels::ZERO && intersection.size.height > Pixels::ZERO)
        .then_some(intersection)
}

pub fn begin_frame(window: &mut Window, cx: &mut App) {
    let occluders_changed = mutualzz_ui::begin_occluder_frame(cx);
    let parent = native_parent(window);
    let scale = window.scale_factor();
    let store = cx.global_mut::<WebEmbedStore>();
    store.frame += 1;
    store.previous_cutouts = std::mem::take(&mut store.cutouts);
    store.parent = parent;
    store.scale = scale;
    if occluders_changed && !store.embeds.is_empty() {
        window.request_animation_frame();
    }
    #[cfg(target_os = "macos")]
    return_focus_on_click(window);
}

#[cfg(target_os = "macos")]
fn return_focus_on_click(window: &mut Window) {
    window.on_mouse_event(|_event: &gpui::MouseDownEvent, phase, _window, cx| {
        if phase != gpui::DispatchPhase::Capture {
            return;
        }
        for entry in cx.global::<WebEmbedStore>().embeds.values() {
            if let EmbedState::Ready(native) = &entry.state {
                native.return_focus();
            }
        }
    });
}

pub fn prepaint(bounds: Bounds<Pixels>, window: &mut Window) -> Hitbox {
    window.insert_hitbox(bounds, HitboxBehavior::Normal)
}

pub fn place(
    key: &str,
    url: &str,
    placement: WebEmbedPlacement,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    register(key, EmbedContent::Url(url.to_owned()), Some(placement), cx);
    paint(key, placement, hitbox, window, cx);
}

pub fn place_html(
    key: &str,
    html: String,
    placement: WebEmbedPlacement,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    register(key, EmbedContent::Html(html), Some(placement), cx);
    paint(key, placement, hitbox, window, cx);
}

#[cfg(any(windows, target_os = "macos"))]
fn paint(
    _key: &str,
    _placement: WebEmbedPlacement,
    _hitbox: &Hitbox,
    _window: &mut Window,
    _cx: &mut App,
) {
}

#[cfg(not(any(windows, target_os = "macos")))]
fn paint(
    key: &str,
    placement: WebEmbedPlacement,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    let view = window.current_view();
    let Some(entry) = cx.global_mut::<WebEmbedStore>().embeds.get_mut(key) else {
        return;
    };
    entry.view = Some(view);
    let EmbedState::Ready(native) = &entry.state else {
        return;
    };
    if native.has_failed() {
        entry.state = EmbedState::Failed;
        return;
    }
    if let Some(image) = native.current_image(window) {
        let _ = window.paint_image(
            placement.bounds,
            placement.bounds,
            Corners::all(px(placement.radius)),
            image,
            0,
            false,
        );
    }
    window.set_cursor_style(native.cursor(), hitbox);
    embed_input::listen(key, placement.bounds, hitbox, window);
}

pub fn frame_ready(key: &str, cx: &mut App) {
    let view = cx
        .global::<WebEmbedStore>()
        .embeds
        .get(key)
        .and_then(|entry| entry.view);
    if let Some(view) = view {
        cx.notify(view);
    }
}

pub fn place_hidden(key: &str, url: &str, cx: &mut App) {
    register(key, EmbedContent::Url(url.to_owned()), None, cx);
}

pub fn place_hidden_html(key: &str, html: String, cx: &mut App) {
    register(key, EmbedContent::Html(html), None, cx);
}

pub fn push_message(key: String, body: String, cx: &mut App) {
    let store = cx.global_mut::<WebEmbedStore>();
    if store.embeds.contains_key(&key) {
        store.messages.entry(key).or_default().push(body);
    }
}

pub fn take_messages(key: &str, cx: &mut App) -> Vec<String> {
    cx.global_mut::<WebEmbedStore>()
        .messages
        .remove(key)
        .unwrap_or_default()
}

pub fn set_control(key: &str, script: String, cx: &mut App) {
    if let Some(entry) = cx.global_mut::<WebEmbedStore>().embeds.get_mut(key) {
        entry.control = Some(script);
    }
}

pub fn cut_out(key: &str, cutout: EmbedCutout, window: &mut Window, cx: &mut App) {
    let store = cx.global_mut::<WebEmbedStore>();
    let is_new = !store
        .previous_cutouts
        .get(key)
        .is_some_and(|previous| previous.contains(&cutout));
    store
        .cutouts
        .entry(key.to_owned())
        .or_default()
        .push(cutout);
    if is_new {
        window.request_animation_frame();
    }
}

fn frame_cutouts(store: &WebEmbedStore, key: &str) -> Vec<EmbedCutout> {
    let mut cutouts = store.previous_cutouts.get(key).cloned().unwrap_or_default();
    for cutout in store.cutouts.get(key).into_iter().flatten() {
        if !cutouts.contains(cutout) {
            cutouts.push(*cutout);
        }
    }
    cutouts
}

fn register(key: &str, content: EmbedContent, placement: Option<WebEmbedPlacement>, cx: &mut App) {
    let hidden = placement.is_none();
    let store = cx.global_mut::<WebEmbedStore>();
    let frame = store.frame;
    let needs_create = match store.embeds.get_mut(key) {
        Some(entry) if entry.content == content && entry.hidden == hidden => {
            entry.placement = placement;
            entry.last_frame = frame;
            entry.last_seen = Instant::now();
            false
        }
        _ => {
            store.embeds.insert(
                key.to_owned(),
                WebEmbedEntry {
                    content: content.clone(),
                    state: EmbedState::Creating,
                    control: None,
                    control_applied: None,
                    placement,
                    hidden,
                    last_frame: frame,
                    last_seen: Instant::now(),
                    applied: None,
                    view: None,
                },
            );
            true
        }
    };
    if needs_create {
        spawn_create(key.to_owned(), content, cx);
    }
}

#[cfg(any(windows, target_os = "macos"))]
fn spawn_create(key: String, content: EmbedContent, cx: &mut App) {
    cx.spawn(async move |cx| {
        let Some((parent, events)) = cx.update(|cx| {
            let store = cx.global::<WebEmbedStore>();
            store.parent.map(|parent| (parent, store.events.clone()))
        }) else {
            return;
        };
        let created = platform::NativeEmbed::create(parent, &key, &content, events);
        cx.update(|cx| {
            let store = cx.global_mut::<WebEmbedStore>();
            let Some(entry) = store.embeds.get_mut(&key) else {
                return;
            };
            if entry.content != content {
                return;
            }
            entry.state = match created {
                Ok(native) => EmbedState::Ready(native),
                Err(error) => {
                    eprintln!("failed to create web embed {key}: {error:#}");
                    EmbedState::Failed
                }
            };
            entry.control_applied = None;
            entry.applied = None;
            cx.refresh_windows();
        });
    })
    .detach();
}

#[cfg(not(any(windows, target_os = "macos")))]
fn spawn_create(key: String, content: EmbedContent, cx: &mut App) {
    let store = cx.global_mut::<WebEmbedStore>();
    let created = platform::NativeEmbed::create(&key, &content, store.events.clone());
    let Some(entry) = store.embeds.get_mut(&key) else {
        return;
    };
    entry.state = match created {
        Ok(native) => EmbedState::Ready(native),
        Err(error) => {
            eprintln!("failed to create web embed {key}: {error:#}");
            EmbedState::Failed
        }
    };
}

pub fn end_frame(cx: &mut App) {
    let occluders = mutualzz_ui::occluder_bounds(cx);
    let store = cx.global_mut::<WebEmbedStore>();
    let frame = store.frame;
    let scale = store.scale;
    let cutouts: HashMap<String, Vec<EmbedCutout>> = store
        .embeds
        .keys()
        .map(|key| (key.clone(), frame_cutouts(store, key)))
        .collect();
    store.embeds.retain(|_key, entry| {
        entry.last_frame == frame || (!entry.hidden && entry.last_seen.elapsed() < IDLE_RELEASE)
    });
    let live_keys: std::collections::HashSet<String> = store.embeds.keys().cloned().collect();
    store
        .messages
        .retain(|key, _messages| live_keys.contains(key));
    for (key, entry) in store.embeds.iter_mut() {
        let target = (entry.last_frame == frame)
            .then_some(entry.placement)
            .flatten()
            .and_then(|placement| {
                let visible = intersect(placement.bounds, placement.clip)?;
                let mut embed_cutouts = cutouts.get(key).cloned().unwrap_or_default();
                embed_cutouts.extend(
                    occluders
                        .iter()
                        .filter_map(|occluder| intersect(*occluder, visible))
                        .map(|bounds| EmbedCutout {
                            bounds,
                            radius: 0.0,
                        }),
                );
                Some(AppliedPlacement {
                    visible,
                    full: placement.bounds,
                    scale,
                    cutouts: embed_cutouts,
                })
            });
        apply(entry, target);
        apply_control(entry);
    }
}

fn apply_control(entry: &mut WebEmbedEntry) {
    let EmbedState::Ready(native) = &entry.state else {
        return;
    };
    if !native.is_loaded() {
        entry.control_applied = None;
        return;
    }
    if entry.control == entry.control_applied {
        return;
    }
    if let Some(script) = &entry.control {
        native.evaluate(script);
    }
    entry.control_applied = entry.control.clone();
}

fn apply(entry: &mut WebEmbedEntry, target: Option<AppliedPlacement>) {
    let EmbedState::Ready(native) = &entry.state else {
        return;
    };
    if entry.applied == target {
        return;
    }
    match &target {
        #[cfg(any(windows, target_os = "macos"))]
        Some(placement) => {
            let radius = entry.placement.map_or(0.0, |placement| placement.radius);
            native.show(
                placement.visible,
                placement.full,
                radius,
                placement.scale,
                &placement.cutouts,
            );
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        Some(placement) => {
            native.show(platform::PageSize::new(
                placement.full.size,
                placement.scale,
            ));
        }
        None => {
            native.hide();
            if native.is_loaded() {
                native.evaluate(HIDDEN_SCRIPT);
            }
            entry.control = None;
            entry.control_applied = None;
        }
    }
    entry.applied = target;
}

#[cfg(windows)]
fn native_parent(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn native_parent(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::AppKit(handle) => Some(handle.ns_view.as_ptr() as isize),
        _ => None,
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn native_parent(_window: &Window) -> Option<isize> {
    None
}

#[cfg(windows)]
mod platform {
    use std::cell::Cell;
    use std::num::NonZeroIsize;
    use std::rc::Rc;

    use gpui::{Bounds, Pixels};
    use raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
    };
    use tokio::sync::mpsc::UnboundedSender;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        CombineRgn, CreateRoundRectRgn, DeleteObject, RGN_DIFF, SetWindowRgn,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_TOP, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        SetWindowPos, ShowWindow, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    };
    use wry::dpi::{PhysicalPosition, PhysicalSize};
    use wry::http::{HeaderMap, HeaderValue, header::REFERER};
    use wry::{NewWindowResponse, PageLoadEvent, Rect, WebView, WebViewBuilder};

    use super::{EMBED_REFERRER, EmbedContent, EmbedCutout, EmbedEvent};

    struct ClipContainer {
        hwnd: HWND,
    }

    impl ClipContainer {
        fn new(parent: isize) -> anyhow::Result<Self> {
            let class_name = windows_sys::w!("STATIC");
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class_name,
                    std::ptr::null(),
                    WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                    0,
                    0,
                    0,
                    0,
                    parent as HWND,
                    std::ptr::null_mut(),
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                )
            };
            if hwnd.is_null() {
                anyhow::bail!("CreateWindowExW failed");
            }
            Ok(Self { hwnd })
        }
    }

    impl Drop for ClipContainer {
        fn drop(&mut self) {
            unsafe { DestroyWindow(self.hwnd) };
        }
    }

    impl HasWindowHandle for ClipContainer {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let hwnd = NonZeroIsize::new(self.hwnd as isize).ok_or(HandleError::Unavailable)?;
            let raw = RawWindowHandle::Win32(Win32WindowHandle::new(hwnd));
            Ok(unsafe { WindowHandle::borrow_raw(raw) })
        }
    }

    pub struct NativeEmbed {
        webview: WebView,
        container: ClipContainer,
        loaded: Rc<Cell<bool>>,
    }

    fn physical(value: Pixels, scale: f32) -> i32 {
        (f32::from(value) * scale).round() as i32
    }

    impl NativeEmbed {
        pub fn create(
            parent: isize,
            key: &str,
            content: &EmbedContent,
            events: UnboundedSender<EmbedEvent>,
        ) -> anyhow::Result<Self> {
            let container = ClipContainer::new(parent)?;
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
                .build_as_child(&container)?;
            Ok(Self {
                webview,
                container,
                loaded,
            })
        }

        pub fn is_loaded(&self) -> bool {
            self.loaded.get()
        }

        pub fn evaluate(&self, script: &str) {
            let _ = self.webview.evaluate_script(script);
        }

        pub fn show(
            &self,
            visible: Bounds<Pixels>,
            full: Bounds<Pixels>,
            radius: f32,
            scale: f32,
            cutouts: &[EmbedCutout],
        ) {
            let left = physical(visible.origin.x, scale);
            let top = physical(visible.origin.y, scale);
            let width = physical(visible.size.width, scale);
            let height = physical(visible.size.height, scale);
            let offset_x = physical(full.origin.x, scale) - left;
            let offset_y = physical(full.origin.y, scale) - top;
            let full_width = physical(full.size.width, scale);
            let full_height = physical(full.size.height, scale);
            let corner = (radius * scale * 2.0).round() as i32;
            unsafe {
                SetWindowPos(
                    self.container.hwnd,
                    HWND_TOP,
                    left,
                    top,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let region = CreateRoundRectRgn(
                    offset_x,
                    offset_y,
                    offset_x + full_width + 1,
                    offset_y + full_height + 1,
                    corner,
                    corner,
                );
                for cutout in cutouts {
                    let cutout_left = physical(cutout.bounds.origin.x, scale) - left;
                    let cutout_top = physical(cutout.bounds.origin.y, scale) - top;
                    let cutout_width = physical(cutout.bounds.size.width, scale);
                    let cutout_height = physical(cutout.bounds.size.height, scale);
                    let cutout_corner = ((cutout.radius * scale * 2.0).round() as i32)
                        .min(cutout_width)
                        .min(cutout_height);
                    let hole = CreateRoundRectRgn(
                        cutout_left,
                        cutout_top,
                        cutout_left + cutout_width + 1,
                        cutout_top + cutout_height + 1,
                        cutout_corner,
                        cutout_corner,
                    );
                    CombineRgn(region, region, hole, RGN_DIFF);
                    DeleteObject(hole);
                }
                SetWindowRgn(self.container.hwnd, region, 1);
            }
            let _ = self.webview.set_bounds(Rect {
                position: PhysicalPosition::new(offset_x, offset_y).into(),
                size: PhysicalSize::new(full_width.max(1) as u32, full_height.max(1) as u32).into(),
            });
        }

        pub fn hide(&self) {
            unsafe { ShowWindow(self.container.hwnd, SW_HIDE) };
        }
    }
}
