use std::process::Command;
use std::sync::Once;

use gpui::{
    App, Bounds, Context, FocusHandle, KeyDownEvent, Render, SharedString, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_phosphor::{Icon, IconName, PhosphorAssets, Weight};
use gpui_platform::application;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, base_dark_theme, theme_spacing};

const CRASH_ARGUMENT: &str = "--crash-screen";
const RELOAD_SHORTCUT: &str = if cfg!(target_os = "macos") {
    "⌘R"
} else {
    "Ctrl+R"
};
const ICON_SIZE: f32 = 48.0;
const BODY_MAX_WIDTH: f32 = 420.0;
const WINDOW_WIDTH: f32 = 1024.0;
const WINDOW_HEIGHT: f32 = 768.0;

static CRASH_SCREEN: Once = Once::new();

pub fn is_crash_launch(mut arguments: impl Iterator<Item = String>) -> bool {
    arguments.any(|argument| argument == CRASH_ARGUMENT)
}

fn launch(arguments: &[&str]) {
    let launched =
        std::env::current_exe().and_then(|path| Command::new(path).args(arguments).spawn());
    if let Err(error) = launched {
        eprintln!("failed to start Mutualzz again: {error}");
    }
}

pub fn install_hook() {
    let main_thread = std::thread::current().id();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        if std::thread::current().id() == main_thread {
            CRASH_SCREEN.call_once(|| launch(&[CRASH_ARGUMENT]));
        }
    }));
}

struct CrashScreen {
    focus_handle: FocusHandle,
}

fn reload(cx: &mut App) {
    launch(&[]);
    cx.quit();
}

fn switch_to_classic(cx: &mut App) {
    match crate::main_process::runtime::request_switch_to_classic() {
        Ok(()) => cx.quit(),
        Err(error) => eprintln!("switch to classic failed: {error:#}"),
    }
}

impl Render for CrashScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        let switch_button = crate::main_process::runtime::can_switch_to_classic().then(|| {
            Button::new(
                "crash-switch-to-classic",
                t("common:crash.switchToClassic"),
                ButtonProps {
                    variant: Variant::Plain,
                    ..ButtonProps::default()
                },
            )
            .on_click(|_event, _window, cx| switch_to_classic(cx))
        });
        div()
            .track_focus(&self.focus_handle)
            .on_key_down(|event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "r" && event.keystroke.modifiers.secondary(cx) {
                    reload(cx);
                }
            })
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme_spacing(2.0))
            .p(theme_spacing(3.0))
            .bg(colors.background.solid())
            .font_family(crate::fonts::FONT_FAMILY)
            .text_color(text_colors.primary)
            .typography(TypographyLevel::BodyMd)
            .child(
                Icon::new(IconName::Warning)
                    .weight(Weight::Fill)
                    .size(px(ICON_SIZE))
                    .color(colors.warning),
            )
            .child(
                div()
                    .typography(TypographyLevel::TitleLg)
                    .text_center()
                    .child(t("common:crash.title")),
            )
            .child(
                div()
                    .max_w(px(BODY_MAX_WIDTH))
                    .text_center()
                    .text_color(text_colors.secondary)
                    .child(t("common:crash.bodyDesktop")),
            )
            .child(
                Button::new(
                    "crash-reload",
                    t("common:reload"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        ..ButtonProps::default()
                    },
                )
                .on_click(|_event, _window, cx| reload(cx)),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_center()
                    .text_color(text_colors.muted)
                    .child(t_args(
                        "common:crash.orPressShortcut",
                        &[("shortcut", &RELOAD_SHORTCUT)],
                    )),
            )
            .children(switch_button)
    }
}

pub fn run_crash_screen() {
    application()
        .with_assets(PhosphorAssets::with_fallback(crate::assets::AppAssets))
        .run(|cx: &mut App| {
            crate::fonts::load(cx);
            crate::stores::app_store::init(cx);
            crate::i18n::init(cx);
            mutualzz_ui::init(cx);
            mutualzz_ui::change_theme(Some(base_dark_theme()), cx);
            cx.on_window_closed(|cx, _window_id| cx.quit()).detach();
            let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
            let opened = cx.open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some(SharedString::from("Mutualzz")),
                        ..TitlebarOptions::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..WindowOptions::default()
                },
                |window, cx| {
                    let focus_handle = cx.focus_handle();
                    window.focus(&focus_handle, cx);
                    cx.new(|_cx| CrashScreen { focus_handle })
                },
            );
            if let Err(error) = opened {
                eprintln!("failed to open the crash screen: {error:#}");
                cx.quit();
                return;
            }
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_crash_argument_opens_the_crash_screen() {
        let arguments = |values: &[&str]| {
            values
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<_>>()
                .into_iter()
        };
        assert!(is_crash_launch(arguments(&["mutualzz", CRASH_ARGUMENT])));
        assert!(!is_crash_launch(arguments(&[
            "mutualzz",
            "mutualzz://invite/a"
        ])));
    }
}
