use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

use glib::translate::{ToGlibPtr, ToGlibPtrMut};
use gpui::{CursorStyle, Keystroke, Modifiers, Pixels, RenderImage, Size, Window};
use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use mutualzz_voice::video::BgraFrame;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use webkit2gtk::{OptionMenuExt, PermissionRequestExt, SettingsExt, WebViewExt};
use wry::http::{HeaderMap, HeaderValue, header::REFERER};
use wry::{
    NewWindowResponse, PageLoadEvent, WebView, WebViewBuilder, WebViewBuilderExtUnix,
    WebViewExtUnix,
};

use super::hidden_window::HiddenWindow;
use super::{EMBED_REFERRER, EmbedContent, EmbedEvent};
use crate::components::voice::video_view::{bgra_image, queue_dropped_image};

const SHARED_MEMORY_FRAMES: &str = "WEBKIT_DMABUF_RENDERER_FORCE_SHM";
const OFF_SCREEN_WARNINGS: [&str; 2] = [
    "gdk_wayland_display_get_monitor_at_window:",
    "gdk_window_get_origin:",
];
const DEFAULT_WIDTH: i32 = 320;
const DEFAULT_HEIGHT: i32 = 240;
const PIXELS_PER_SCROLL_STEP: f32 = 40.0;
const PRIMARY_BUTTON: u32 = 1;
const BYTES_PER_PIXEL: usize = 4;
const CURSOR_MESSAGE: &str = "mutualzz-cursor:";
const SCROLL_MESSAGE: &str = "mutualzz-scroll:";
const POINTER_SCRIPT: &str = r#"(()=>{let last="";let lastScroll=false;const canScroll=(element)=>{for(let node=element;node;node=node.parentElement){const root=node===document.scrollingElement;const overflow=getComputedStyle(node).overflowY;if(node.scrollHeight>node.clientHeight+1&&(root?overflow!=="hidden"&&(!document.body||getComputedStyle(document.body).overflowY!=="hidden"):overflow==="auto"||overflow==="scroll")){return true;}}return false;};const report=(event)=>{const target=event.target;if(!(target instanceof Element)){return;}let cursor=getComputedStyle(target).cursor;if(cursor==="auto"){cursor=target.closest("a[href]")?"pointer":target.closest("textarea,[contenteditable=true],input:not([type=button],[type=checkbox],[type=radio],[type=range],[type=submit])")?"text":"default";}if(cursor!==last){last=cursor;window.ipc.postMessage("mutualzz-cursor:"+cursor);}const scroll=canScroll(target);if(scroll!==lastScroll){lastScroll=scroll;window.ipc.postMessage("mutualzz-scroll:"+scroll);}};window.addEventListener("mousemove",report,{capture:true,passive:true});})();"#;

static NEXT_PAGE_ID: AtomicU64 = AtomicU64::new(1);
static COMMANDS: LazyLock<Option<UnboundedSender<Command>>> = LazyLock::new(start_gtk_thread);

pub fn prepare_environment() {
    unsafe { std::env::set_var(SHARED_MEMORY_FRAMES, "1") };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSize {
    width: i32,
    height: i32,
    scale: f32,
}

impl PageSize {
    pub fn new(size: Size<Pixels>, scale: f32) -> Self {
        let physical = |length: Pixels| ((f32::from(length) * scale).round() as i32).max(1);
        Self {
            width: physical(size.width),
            height: physical(size.height),
            scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerAction {
    Move,
    Down,
    Up,
    Leave,
    Scroll { delta_x: f32, delta_y: f32 },
}

#[derive(Debug, Clone, Copy)]
pub struct PointerInput {
    pub action: PointerAction,
    pub x: f32,
    pub y: f32,
    pub pressed: bool,
    pub modifiers: Modifiers,
}

enum Command {
    Create(Box<CreatePage>),
    Resize(u64, PageSize),
    SetVisible(u64, bool),
    Evaluate(u64, String),
    Pointer(u64, PointerInput),
    Key(u64, Keystroke),
    Focus(u64, bool),
    Close(u64),
}

struct CreatePage {
    id: u64,
    key: String,
    content: EmbedContent,
    shared: Arc<SharedPage>,
    events: UnboundedSender<EmbedEvent>,
}

#[derive(Default)]
struct SharedPage {
    frame: Mutex<Option<BgraFrame>>,
    frame_announced: AtomicBool,
    loaded: AtomicBool,
    failed: AtomicBool,
    scrollable: AtomicBool,
    cursor: Mutex<String>,
}

pub struct NativeEmbed {
    id: u64,
    commands: UnboundedSender<Command>,
    shared: Arc<SharedPage>,
    size: Cell<Option<PageSize>>,
    image: RefCell<Option<Arc<RenderImage>>>,
}

impl NativeEmbed {
    pub fn create(
        key: &str,
        content: &EmbedContent,
        events: UnboundedSender<EmbedEvent>,
    ) -> anyhow::Result<Self> {
        let commands = COMMANDS
            .clone()
            .ok_or_else(|| anyhow::anyhow!("GTK could not start"))?;
        let id = NEXT_PAGE_ID.fetch_add(1, Ordering::Relaxed);
        let shared = Arc::new(SharedPage::default());
        commands
            .send(Command::Create(Box::new(CreatePage {
                id,
                key: key.to_owned(),
                content: content.clone(),
                shared: shared.clone(),
                events,
            })))
            .map_err(|_closed| anyhow::anyhow!("the GTK thread stopped"))?;
        Ok(Self {
            id,
            commands,
            shared,
            size: Cell::new(None),
            image: RefCell::new(None),
        })
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn is_loaded(&self) -> bool {
        self.shared.loaded.load(Ordering::Acquire)
    }

    pub fn can_scroll(&self) -> bool {
        self.shared.scrollable.load(Ordering::Acquire)
    }

    pub fn has_failed(&self) -> bool {
        self.shared.failed.load(Ordering::Acquire)
    }

    pub fn evaluate(&self, script: &str) {
        self.send(Command::Evaluate(self.id, script.to_owned()));
    }

    pub fn show(&self, size: PageSize) {
        if self.size.replace(Some(size)) != Some(size) {
            self.send(Command::Resize(self.id, size));
        }
        self.send(Command::SetVisible(self.id, true));
    }

    pub fn hide(&self) {
        self.send(Command::SetVisible(self.id, false));
    }

    pub fn pointer(&self, input: PointerInput) {
        self.send(Command::Pointer(self.id, input));
    }

    pub fn press_key(&self, keystroke: &Keystroke) {
        self.send(Command::Key(self.id, keystroke.clone()));
    }

    pub fn set_focused(&self, focused: bool) {
        self.send(Command::Focus(self.id, focused));
    }

    pub fn cursor(&self) -> CursorStyle {
        self.shared
            .cursor
            .lock()
            .map_or(CursorStyle::Arrow, |cursor| cursor_style(&cursor))
    }

    pub fn current_image(&self, window: &mut Window) -> Option<Arc<RenderImage>> {
        self.shared.frame_announced.store(false, Ordering::Release);
        let newer = self
            .shared
            .frame
            .lock()
            .ok()
            .and_then(|mut frame| frame.take())
            .and_then(bgra_image);
        if let Some(newer) = newer
            && let Some(previous) = self.image.replace(Some(newer))
        {
            let _ = window.drop_image(previous);
        }
        self.image.borrow().clone()
    }
}

impl Drop for NativeEmbed {
    fn drop(&mut self) {
        self.send(Command::Close(self.id));
        if let Some(image) = self.image.take() {
            queue_dropped_image(image);
        }
    }
}

fn cursor_style(name: &str) -> CursorStyle {
    match name {
        "pointer" => CursorStyle::PointingHand,
        "text" => CursorStyle::IBeam,
        "vertical-text" => CursorStyle::IBeamCursorForVerticalLayout,
        "grab" => CursorStyle::OpenHand,
        "grabbing" => CursorStyle::ClosedHand,
        "crosshair" => CursorStyle::Crosshair,
        "not-allowed" | "no-drop" => CursorStyle::OperationNotAllowed,
        "ew-resize" | "col-resize" | "e-resize" | "w-resize" => CursorStyle::ResizeLeftRight,
        "ns-resize" | "row-resize" | "n-resize" | "s-resize" => CursorStyle::ResizeUpDown,
        _ => CursorStyle::Arrow,
    }
}

fn start_gtk_thread() -> Option<UnboundedSender<Command>> {
    let (commands, receiver) = unbounded_channel();
    let (started, has_started) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("web-embeds".into())
        .spawn(move || {
            if let Err(error) = gtk::init() {
                eprintln!("failed to start GTK for web embeds: {error}");
                let _ = started.send(false);
                return;
            }
            hide_monitor_warnings();
            let _ = started.send(true);
            glib::MainContext::default().spawn_local(run_commands(receiver));
            gtk::main();
        });
    if let Err(error) = spawned {
        eprintln!("failed to start the web embed thread: {error}");
        return None;
    }
    has_started.recv().unwrap_or(false).then_some(commands)
}

fn hide_monitor_warnings() {
    glib::log_set_handler(
        Some("Gdk"),
        glib::LogLevels::LEVEL_CRITICAL,
        false,
        false,
        |domain, level, message| {
            if !OFF_SCREEN_WARNINGS
                .iter()
                .any(|warning| message.starts_with(warning))
            {
                glib::log_default_handler(domain, level, Some(message));
            }
        },
    );
}

struct Page {
    webview: WebView,
    window: HiddenWindow,
    shared: Arc<SharedPage>,
    events: UnboundedSender<EmbedEvent>,
    key: String,
    visible: Cell<bool>,
    capture_queued: Cell<bool>,
    scale: Cell<f32>,
    opened: Instant,
}

async fn run_commands(mut receiver: UnboundedReceiver<Command>) {
    let mut pages: HashMap<u64, Rc<Page>> = HashMap::new();
    while let Some(command) = receiver.recv().await {
        match command {
            Command::Create(create) => {
                let id = create.id;
                let shared = create.shared.clone();
                let key = create.key.clone();
                match Page::open(*create) {
                    Ok(page) => {
                        pages.insert(id, page);
                    }
                    Err(error) => {
                        eprintln!("failed to create web embed {key}: {error:#}");
                        shared.failed.store(true, Ordering::Release);
                    }
                }
            }
            Command::Close(id) => {
                if let Some(page) = pages.remove(&id) {
                    page.close();
                }
            }
            Command::Resize(id, size) => {
                if let Some(page) = pages.get(&id) {
                    page.resize(size);
                }
            }
            Command::SetVisible(id, visible) => {
                if let Some(page) = pages.get(&id) {
                    page.set_visible(visible);
                }
            }
            Command::Evaluate(id, script) => {
                if let Some(page) = pages.get(&id) {
                    let _ = page.webview.evaluate_script(&script);
                }
            }
            Command::Pointer(id, input) => {
                if let Some(page) = pages.get(&id) {
                    page.pointer(input);
                }
            }
            Command::Key(id, keystroke) => {
                if let Some(page) = pages.get(&id) {
                    page.press_key(&keystroke);
                }
            }
            Command::Focus(id, focused) => {
                if let Some(page) = pages.get(&id) {
                    page.set_focused(focused);
                }
            }
        }
    }
}

impl Page {
    fn open(create: CreatePage) -> anyhow::Result<Rc<Self>> {
        let CreatePage {
            id: _,
            key,
            content,
            shared,
            events,
        } = create;
        let window = HiddenWindow::new(DEFAULT_WIDTH, DEFAULT_HEIGHT);
        let builder = match &content {
            EmbedContent::Url(url) => {
                let mut headers = HeaderMap::new();
                headers.insert(REFERER, HeaderValue::from_static(EMBED_REFERRER));
                WebViewBuilder::new()
                    .with_url_and_headers(url, headers)
                    .with_initialization_script_for_main_only(POINTER_SCRIPT, true)
            }
            EmbedContent::Html(html) => WebViewBuilder::new()
                .with_html(html)
                .with_initialization_script_for_main_only(POINTER_SCRIPT, true),
        };
        let link_events = events.clone();
        let load_events = events.clone();
        let load_shared = shared.clone();
        let message_events = events.clone();
        let message_shared = shared.clone();
        let message_key = key.clone();
        let webview = builder
            .with_autoplay(true)
            .with_background_color((0, 0, 0, 0))
            .with_new_window_req_handler(move |requested_url, _features| {
                let _ = link_events.send(EmbedEvent::OpenUrl(requested_url));
                NewWindowResponse::Deny
            })
            .with_ipc_handler(move |request| {
                let body = request.body();
                if let Some(cursor) = body.strip_prefix(CURSOR_MESSAGE) {
                    if let Ok(mut current) = message_shared.cursor.lock() {
                        *current = cursor.to_owned();
                    }
                    return;
                }
                if let Some(scrollable) = body.strip_prefix(SCROLL_MESSAGE) {
                    message_shared
                        .scrollable
                        .store(scrollable == "true", Ordering::Release);
                    return;
                }
                let _ = message_events.send(EmbedEvent::Message {
                    key: message_key.clone(),
                    body: body.clone(),
                });
            })
            .with_on_page_load_handler(move |event, _url| match event {
                PageLoadEvent::Started => load_shared.loaded.store(false, Ordering::Release),
                PageLoadEvent::Finished => {
                    load_shared.loaded.store(true, Ordering::Release);
                    let _ = load_events.send(EmbedEvent::Loaded);
                }
            })
            .build_gtk(&window)?;
        let native = webview.webview();
        if let Some(settings) = WebViewExt::settings(&native) {
            settings.set_enable_fullscreen(false);
        }
        native.connect_context_menu(|_view, _menu, _event, _target| true);
        native.connect_show_option_menu(|_view, menu, _event, _area| {
            menu.close();
            true
        });
        native.connect_run_file_chooser(|_view, _request| true);
        native.connect_script_dialog(|_view, _dialog| true);
        native.connect_permission_request(|_view, request| {
            request.deny();
            true
        });
        let failed_key = key.clone();
        native.connect_web_process_terminated(move |_view, reason| {
            eprintln!("web embed {failed_key} stopped: {reason:?}");
        });
        window.show();
        let page = Rc::new(Self {
            webview,
            window,
            shared,
            events,
            key,
            visible: Cell::new(false),
            capture_queued: Cell::new(false),
            scale: Cell::new(1.0),
            opened: Instant::now(),
        });
        let damaged_page = Rc::downgrade(&page);
        page.window.connect_damage_event(move |_window, _event| {
            if let Some(page) = damaged_page.upgrade() {
                page.queue_capture();
            }
            false
        });
        Ok(page)
    }

    fn close(&self) {
        unsafe { self.window.destroy() };
    }

    fn device_scale(&self) -> f32 {
        self.window.scale_factor().max(1) as f32
    }

    fn resize(&self, size: PageSize) {
        let device_scale = self.device_scale();
        let length = |physical: i32| ((physical as f32 / device_scale).ceil() as i32).max(1);
        self.scale.set(size.scale);
        self.webview
            .webview()
            .set_zoom_level(f64::from(size.scale / device_scale));
        self.window
            .resize_to(length(size.width), length(size.height));
    }

    fn set_visible(self: &Rc<Self>, visible: bool) {
        if self.visible.replace(visible) != visible && visible {
            self.queue_capture();
        }
    }

    fn queue_capture(self: &Rc<Self>) {
        if !self.visible.get() || self.capture_queued.replace(true) {
            return;
        }
        let page = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(page) = page.upgrade() {
                page.capture_queued.set(false);
                page.capture();
            }
        });
    }

    fn capture(&self) {
        let frame = match self.draw_frame() {
            Ok(frame) => frame,
            Err(error) => {
                eprintln!("failed to draw web embed {}: {error:#}", self.key);
                return;
            }
        };
        if let Ok(mut current) = self.shared.frame.lock() {
            *current = Some(frame);
        }
        if !self.shared.frame_announced.swap(true, Ordering::AcqRel) {
            let _ = self.events.send(EmbedEvent::Frame(self.key.clone()));
        }
    }

    fn draw_frame(&self) -> anyhow::Result<BgraFrame> {
        let device_scale = self.device_scale();
        let allocation = self.window.allocation();
        let width = allocation.width() * device_scale as i32;
        let height = allocation.height() * device_scale as i32;
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width, height)?;
        surface.set_device_scale(f64::from(device_scale), f64::from(device_scale));
        let context = cairo::Context::new(&surface)?;
        self.webview.webview().draw(&context);
        drop(context);
        surface.flush();
        let stride = surface.stride() as usize;
        let pixels = surface.data()?;
        Ok(BgraFrame {
            width: width as u32,
            height: height as u32,
            data: straight_alpha(&pixels, width as usize, height as usize, stride),
        })
    }

    fn event_time(&self) -> u32 {
        self.opened.elapsed().as_millis() as u32 + 1
    }

    fn pointer(&self, input: PointerInput) {
        let native = self.webview.webview();
        let Some(target) = native.window() else {
            return;
        };
        let ratio = self.scale.get() / self.device_scale();
        let x = f64::from(input.x * ratio);
        let y = f64::from(input.y * ratio);
        let time = self.event_time();
        let mut state = modifier_state(&input.modifiers);
        if input.pressed && input.action != PointerAction::Down {
            state |= gdk::ModifierType::BUTTON1_MASK;
        }
        let state = state.bits();
        let event = match input.action {
            PointerAction::Move => {
                let mut event = new_event(gdk::EventType::MotionNotify, &target);
                let motion = raw_event(&mut event).cast::<gdk::ffi::GdkEventMotion>();
                unsafe {
                    (*motion).time = time;
                    (*motion).x = x;
                    (*motion).y = y;
                    (*motion).x_root = x;
                    (*motion).y_root = y;
                    (*motion).state = state;
                }
                event
            }
            PointerAction::Down | PointerAction::Up => {
                let kind = if input.action == PointerAction::Down {
                    gdk::EventType::ButtonPress
                } else {
                    gdk::EventType::ButtonRelease
                };
                let mut event = new_event(kind, &target);
                let button = raw_event(&mut event).cast::<gdk::ffi::GdkEventButton>();
                unsafe {
                    (*button).time = time;
                    (*button).x = x;
                    (*button).y = y;
                    (*button).x_root = x;
                    (*button).y_root = y;
                    (*button).state = state;
                    (*button).button = PRIMARY_BUTTON;
                }
                event
            }
            PointerAction::Leave => {
                let mut event = new_event(gdk::EventType::LeaveNotify, &target);
                let crossing = raw_event(&mut event).cast::<gdk::ffi::GdkEventCrossing>();
                unsafe {
                    (*crossing).time = time;
                    (*crossing).x = x;
                    (*crossing).y = y;
                    (*crossing).state = state;
                }
                event
            }
            PointerAction::Scroll { delta_x, delta_y } => {
                let mut event = new_event(gdk::EventType::Scroll, &target);
                let scroll = raw_event(&mut event).cast::<gdk::ffi::GdkEventScroll>();
                unsafe {
                    (*scroll).time = time;
                    (*scroll).x = x;
                    (*scroll).y = y;
                    (*scroll).x_root = x;
                    (*scroll).y_root = y;
                    (*scroll).state = state;
                    (*scroll).direction = gdk::ffi::GDK_SCROLL_SMOOTH;
                    (*scroll).delta_x = f64::from(-delta_x / PIXELS_PER_SCROLL_STEP);
                    (*scroll).delta_y = f64::from(-delta_y / PIXELS_PER_SCROLL_STEP);
                }
                event
            }
        };
        let mut event = event;
        let pointer = target
            .display()
            .default_seat()
            .and_then(|seat| seat.pointer());
        event.set_device(pointer.as_ref());
        native.event(&event);
    }

    fn press_key(&self, keystroke: &Keystroke) {
        let Some(key_value) = key_value(keystroke) else {
            return;
        };
        let native = self.webview.webview();
        let Some(target) = native.window() else {
            return;
        };
        let display = target.display();
        let keyboard = display.default_seat().and_then(|seat| seat.keyboard());
        let hardware_code = gdk::Keymap::for_display(&display)
            .and_then(|keymap| {
                keymap
                    .entries_for_keyval(*key_value)
                    .first()
                    .map(|entry| entry.keycode())
            })
            .unwrap_or_default();
        let state = modifier_state(&keystroke.modifiers).bits();
        for kind in [gdk::EventType::KeyPress, gdk::EventType::KeyRelease] {
            let mut event = new_event(kind, &target);
            let key = raw_event(&mut event).cast::<gdk::ffi::GdkEventKey>();
            unsafe {
                (*key).time = self.event_time();
                (*key).state = state;
                (*key).keyval = *key_value;
                (*key).hardware_keycode = hardware_code as u16;
            }
            event.set_device(keyboard.as_ref());
            native.event(&event);
        }
    }

    fn set_focused(&self, focused: bool) {
        let native = self.webview.webview();
        if focused {
            native.grab_focus();
        }
        let Some(target) = self.window.window() else {
            return;
        };
        let mut event = new_event(gdk::EventType::FocusChange, &target);
        let focus = raw_event(&mut event).cast::<gdk::ffi::GdkEventFocus>();
        unsafe { (*focus).in_ = i16::from(focused) };
        self.window.event(&event);
    }
}

fn new_event(kind: gdk::EventType, target: &gdk::Window) -> gdk::Event {
    let mut event = gdk::Event::new(kind);
    let any = raw_event(&mut event).cast::<gdk::ffi::GdkEventAny>();
    unsafe { (*any).window = target.to_glib_full() };
    event
}

fn raw_event(event: &mut gdk::Event) -> *mut gdk::ffi::GdkEvent {
    event.to_glib_none_mut().0
}

fn modifier_state(modifiers: &Modifiers) -> gdk::ModifierType {
    let mut state = gdk::ModifierType::empty();
    if modifiers.shift {
        state |= gdk::ModifierType::SHIFT_MASK;
    }
    if modifiers.control {
        state |= gdk::ModifierType::CONTROL_MASK;
    }
    if modifiers.alt {
        state |= gdk::ModifierType::MOD1_MASK;
    }
    state
}

fn key_value(keystroke: &Keystroke) -> Option<gdk::keys::Key> {
    let named = match keystroke.key.as_str() {
        "space" => Some("space"),
        "enter" => Some("Return"),
        "tab" => Some("Tab"),
        "escape" => Some("Escape"),
        "backspace" => Some("BackSpace"),
        "delete" => Some("Delete"),
        "left" => Some("Left"),
        "right" => Some("Right"),
        "up" => Some("Up"),
        "down" => Some("Down"),
        "home" => Some("Home"),
        "end" => Some("End"),
        "pageup" => Some("Page_Up"),
        "pagedown" => Some("Page_Down"),
        _ => None,
    };
    if let Some(name) = named {
        return Some(gdk::keys::Key::from_name(name));
    }
    let typed = keystroke.key_char.as_deref().unwrap_or(&keystroke.key);
    let mut characters = typed.chars();
    let character = characters.next()?;
    characters
        .next()
        .is_none()
        .then(|| gdk::keys::Key::from_unicode(character))
}

fn straight_alpha(pixels: &[u8], width: usize, height: usize, stride: usize) -> Vec<u8> {
    let row_bytes = width * BYTES_PER_PIXEL;
    let mut data = Vec::with_capacity(row_bytes * height);
    for row in pixels.chunks(stride).take(height) {
        data.extend_from_slice(&row[..row_bytes]);
    }
    for pixel in data.as_chunks_mut::<BYTES_PER_PIXEL>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha == 0 || alpha == u16::from(u8::MAX) {
            continue;
        }
        for channel in &mut pixel[..3] {
            *channel = (u16::from(*channel) * 255 / alpha).min(255) as u8;
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use gpui::{px, size};

    use super::*;

    #[test]
    fn rows_are_unpadded_and_unpremultiplied() {
        let pixels = [
            10, 20, 30, 255, 50, 25, 0, 100, 9, 9, 9, 9, 0, 0, 0, 0, 1, 2, 3, 255, 9, 9, 9, 9,
        ];
        assert_eq!(
            straight_alpha(&pixels, 2, 2, 12),
            vec![10, 20, 30, 255, 127, 63, 0, 100, 0, 0, 0, 0, 1, 2, 3, 255]
        );
    }

    #[test]
    fn pages_are_sized_in_physical_pixels() {
        assert_eq!(
            PageSize::new(size(px(400.0), px(0.2)), 1.5),
            PageSize {
                width: 600,
                height: 1,
                scale: 1.5
            }
        );
    }

    #[test]
    fn keystrokes_become_key_values() {
        let keystroke = |key: &str, key_char: Option<&str>| Keystroke {
            modifiers: Modifiers::default(),
            key: key.to_owned(),
            key_char: key_char.map(str::to_owned),
        };
        assert_eq!(
            key_value(&keystroke("k", Some("K"))).map(|key| *key),
            Some(0x4b)
        );
        assert_eq!(key_value(&keystroke("f13", None)), None);
    }
}
