use std::cell::RefCell;

use ab_glyph::{Font, FontRef, FontVec, PxScale, ScaleFont, point};
use gpui::{App, Global, Window};

const BADGE_SIZE: u32 = 20;
const BADGE_FONT_SIZE: f32 = 11.0;
const BADGE_TEXT_OFFSET_Y: f32 = 1.0;
const MAX_SHOWN_COUNT: u32 = 99;
const SYSTEM_BOLD_FONT: &str = "C:\\Windows\\Fonts\\arialbd.ttf";
const BUNDLED_FONT: &[u8] = include_bytes!("../../assets/fonts/Rubik-Variable.ttf");

#[derive(Default)]
struct BadgeState {
    applied: RefCell<Option<(u32, String)>>,
}

impl Global for BadgeState {}

pub fn init(cx: &mut App) {
    cx.set_global(BadgeState::default());
}

pub fn badge_label(count: u32) -> String {
    if count > MAX_SHOWN_COUNT {
        format!("{MAX_SHOWN_COUNT}+")
    } else {
        count.to_string()
    }
}

fn badge_font() -> Option<Box<dyn FontLike>> {
    if let Ok(bytes) = std::fs::read(SYSTEM_BOLD_FONT)
        && let Ok(font) = FontVec::try_from_vec(bytes)
    {
        return Some(Box::new(font));
    }
    FontRef::try_from_slice(BUNDLED_FONT)
        .ok()
        .map(|font| Box::new(font) as Box<dyn FontLike>)
}

trait FontLike {
    fn draw_text(&self, text: &str, size: u32, pixels: &mut [[f32; 4]]);
}

impl<F: Font> FontLike for F {
    fn draw_text(&self, text: &str, size: u32, pixels: &mut [[f32; 4]]) {
        let scaled = self.as_scaled(PxScale::from(BADGE_FONT_SIZE));
        let glyphs: Vec<_> = text
            .chars()
            .map(|character| scaled.glyph_id(character))
            .collect();
        let width: f32 = glyphs.iter().map(|glyph| scaled.h_advance(*glyph)).sum();
        let center = size as f32 / 2.0;
        let baseline = center + BADGE_TEXT_OFFSET_Y + (scaled.ascent() + scaled.descent()) / 2.0;
        let mut cursor = center - width / 2.0;
        for glyph_id in glyphs {
            let glyph = glyph_id.with_scale_and_position(scaled.scale(), point(cursor, baseline));
            cursor += scaled.h_advance(glyph_id);
            let Some(outline) = self.outline_glyph(glyph) else {
                continue;
            };
            let bounds = outline.px_bounds();
            outline.draw(|column, row, coverage| {
                let pixel_x = bounds.min.x as i32 + column as i32;
                let pixel_y = bounds.min.y as i32 + row as i32;
                if pixel_x < 0 || pixel_y < 0 || pixel_x >= size as i32 || pixel_y >= size as i32 {
                    return;
                }
                let pixel = &mut pixels[(pixel_y as u32 * size + pixel_x as u32) as usize];
                for channel in pixel.iter_mut().take(3) {
                    *channel += (1.0 - *channel) * coverage;
                }
            });
        }
    }
}

pub fn render_badge(count: u32, color: gpui::Rgba) -> Vec<u8> {
    let size = BADGE_SIZE;
    let radius = size as f32 / 2.0;
    let mut pixels = vec![[0.0_f32; 4]; (size * size) as usize];
    for row in 0..size {
        for column in 0..size {
            let distance = ((column as f32 + 0.5 - radius).powi(2)
                + (row as f32 + 0.5 - radius).powi(2))
            .sqrt();
            let coverage = (radius - distance + 0.5).clamp(0.0, 1.0);
            pixels[(row * size + column) as usize] = [color.r, color.g, color.b, coverage];
        }
    }
    if let Some(font) = badge_font() {
        font.draw_text(&badge_label(count), size, &mut pixels);
    }
    pixels
        .iter()
        .flat_map(|[red, green, blue, alpha]| {
            [red, green, blue, alpha].map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8)
        })
        .collect()
}

pub fn set_badge(count: u32, color: &str, window: &Window, cx: &App) {
    let next = (count, color.to_owned());
    let state = cx.global::<BadgeState>();
    if state.applied.borrow().as_ref() == Some(&next) {
        return;
    }
    *state.applied.borrow_mut() = Some(next);
    let rgba = mutualzz_ui_core::parse_color(color)
        .unwrap_or_else(|| mutualzz_ui_core::hex(crate::stores::app_store::DEFAULT_BADGE_COLOR))
        .to_rgb();
    apply_overlay(count, rgba, window);
}

#[cfg(windows)]
fn apply_overlay(count: u32, color: gpui::Rgba, window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
    use windows::core::HSTRING;

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(handle.hwnd.get() as _);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let taskbar: ITaskbarList3 =
            match CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) {
                Ok(taskbar) => taskbar,
                Err(error) => {
                    eprintln!("failed to create the taskbar list: {error}");
                    return;
                }
            };
        if taskbar.HrInit().is_err() {
            return;
        }
        if count == 0 {
            let _ = taskbar.SetOverlayIcon(hwnd, HICON::default(), &HSTRING::new());
            return;
        }
        let Some(icon) =
            crate::main_process::native_icon::create_icon(&render_badge(count, color), BADGE_SIZE)
        else {
            return;
        };
        let description = HSTRING::from(mutualzz_i18n::t_count(
            "common:notifications.unreadMentions",
            count as i64,
            &[],
        ));
        if let Err(error) = taskbar.SetOverlayIcon(hwnd, icon, &description) {
            eprintln!("failed to set the taskbar badge: {error}");
        }
        let _ = DestroyIcon(icon);
    }
}

#[cfg(not(windows))]
fn apply_overlay(_count: u32, _color: gpui::Rgba, _window: &Window) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_over_ninety_nine_collapse() {
        assert_eq!(badge_label(7), "7");
        assert_eq!(badge_label(120), "99+");
    }

    #[test]
    fn badge_is_a_filled_circle_with_transparent_corners() {
        let pixels = render_badge(
            3,
            gpui::Rgba {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
        );
        assert_eq!(pixels.len(), (BADGE_SIZE * BADGE_SIZE * 4) as usize);
        assert_eq!(pixels[3], 0);
        let center = ((BADGE_SIZE / 2 * BADGE_SIZE + 2) * 4) as usize;
        assert_eq!(pixels[center + 3], 255);
    }
}
