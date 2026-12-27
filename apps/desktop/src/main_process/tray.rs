use gpui::{App, Global, Window};
use image::RgbaImage;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tray_icon::menu::{IconMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::main_process::windows;
use crate::utils::icons;

const APP_NAME: &str = "Mutualzz";
const QUIT_ID: &str = "tray-quit";
const RELOAD_ID: &str = "tray-reload";
const OPEN_ID: &str = "tray-open";
const HEADER_OPENS_WINDOW: bool = cfg!(target_os = "linux");
const TRAY_ICON_SIZE: u32 = 16;
const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/icons/base/icon.png");

struct TrayState {
    tray: TrayIcon,
}

impl Global for TrayState {}

enum TrayAction {
    Toggle,
    Open,
    Reload,
    Quit,
}

fn icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let image = image::load_from_memory(APP_ICON_PNG)
        .inspect_err(|error| eprintln!("failed to decode tray icon: {error}"))
        .ok()?
        .resize_exact(
            TRAY_ICON_SIZE,
            TRAY_ICON_SIZE,
            image::imageops::FilterType::Lanczos3,
        )
        .into_rgba8();
    let (width, height) = image.dimensions();
    Some((image.into_raw(), width, height))
}

fn build_menu() -> Menu {
    build_menu_with(icon_rgba())
}

fn build_menu_with(header_rgba: Option<(Vec<u8>, u32, u32)>) -> Menu {
    let menu = Menu::new();
    let header_icon = header_rgba.and_then(|(rgba, width, height)| {
        tray_icon::menu::Icon::from_rgba(rgba, width, height).ok()
    });
    let header = IconMenuItem::with_id(
        MenuId::new(OPEN_ID),
        APP_NAME,
        HEADER_OPENS_WINDOW,
        header_icon,
        None,
    );
    let reload = MenuItem::with_id(
        MenuId::new(RELOAD_ID),
        mutualzz_i18n::t("common:reload"),
        true,
        None,
    );
    let quit = MenuItem::with_id(
        MenuId::new(QUIT_ID),
        mutualzz_i18n::t("common:tray.quit"),
        true,
        None,
    );
    let items: [&dyn tray_icon::menu::IsMenuItem; 4] =
        [&header, &PredefinedMenuItem::separator(), &reload, &quit];
    for item in items {
        if let Err(error) = menu.append(item) {
            eprintln!("failed to build tray menu: {error}");
        }
    }
    menu
}

fn listen() -> UnboundedReceiver<TrayAction> {
    let (actions, receiver) = unbounded_channel();
    let click_actions = actions.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = click_actions.send(TrayAction::Toggle);
        }
    }));
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if event.id == MenuId::new(QUIT_ID) {
            let _ = actions.send(TrayAction::Quit);
        } else if event.id == MenuId::new(RELOAD_ID) {
            let _ = actions.send(TrayAction::Reload);
        } else if event.id == MenuId::new(OPEN_ID) {
            let _ = actions.send(TrayAction::Open);
        }
    }));
    receiver
}

pub fn init(cx: &mut App) {
    let Some((rgba, width, height)) = icon_rgba() else {
        return;
    };
    let icon = match Icon::from_rgba(rgba, width, height) {
        Ok(icon) => icon,
        Err(error) => {
            eprintln!("failed to create tray icon: {error}");
            return;
        }
    };
    let mut actions = listen();
    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip(APP_NAME)
        .with_menu(Box::new(build_menu()))
        .with_menu_on_left_click(false)
        .build();
    match tray {
        Ok(tray) => cx.set_global(TrayState { tray }),
        Err(error) => {
            eprintln!("failed to create tray: {error}");
            return;
        }
    }
    cx.spawn(async move |cx| {
        while let Some(action) = actions.recv().await {
            cx.update(|cx| match action {
                TrayAction::Toggle => windows::toggle_main_window(cx),
                TrayAction::Open => windows::focus_main_window(cx),
                TrayAction::Reload => windows::reload(cx),
                TrayAction::Quit => windows::quit(cx),
            });
        }
    })
    .detach();
    cx.on_app_quit(|cx| {
        cx.remove_global::<TrayState>();
        async {}
    })
    .detach();
}

pub fn update_icons(icon: &RgbaImage, window: &Window, cx: &App) {
    let small = icons::resized(icon, TRAY_ICON_SIZE);
    let (width, height) = small.dimensions();
    let rgba = small.into_raw();
    if let Some(state) = cx.try_global::<TrayState>() {
        match Icon::from_rgba(rgba.clone(), width, height) {
            Ok(tray_icon) => {
                if let Err(error) = state.tray.set_icon(Some(tray_icon)) {
                    eprintln!("failed to update the tray icon: {error}");
                }
                state
                    .tray
                    .set_menu(Some(Box::new(build_menu_with(Some((rgba, width, height))))));
            }
            Err(error) => eprintln!("failed to create the tray icon: {error}"),
        }
    }
    windows::set_window_icon(icon, window);
}
