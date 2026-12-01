#[cfg(not(any(windows, target_os = "macos")))]
mod bdict;
#[cfg(not(any(windows, target_os = "macos")))]
mod hunspell;
#[cfg(not(any(windows, target_os = "macos")))]
mod languages;

#[cfg(any(windows, target_os = "macos", test))]
use std::ops::Range;

use gpui::App;

#[cfg(windows)]
const FALLBACK_LANGUAGE: &str = "en-US";

#[cfg(any(windows, target_os = "macos", test))]
pub fn utf16_range_to_bytes(text: &str, start: usize, length: usize) -> Option<Range<usize>> {
    let end = start + length;
    let mut utf16_offset = 0;
    let mut byte_start = None;
    for (byte_index, character) in text.char_indices() {
        if utf16_offset == start {
            byte_start = Some(byte_index);
        }
        if utf16_offset == end {
            return byte_start.map(|byte_start| byte_start..byte_index);
        }
        utf16_offset += character.len_utf16();
    }
    if utf16_offset == start {
        byte_start = Some(text.len());
    }
    (utf16_offset == end)
        .then_some(())
        .and(byte_start.map(|byte_start| byte_start..text.len()))
}

#[cfg(windows)]
mod native {
    use std::cell::RefCell;
    use std::ops::Range;

    use windows::Win32::Globalization::{
        CORRECTIVE_ACTION_NONE, GetUserDefaultLocaleName, ISpellChecker, ISpellCheckerFactory,
        SpellCheckerFactory,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree,
    };
    use windows::core::{HSTRING, PWSTR};

    use super::{FALLBACK_LANGUAGE, utf16_range_to_bytes};

    const LOCALE_NAME_LENGTH: usize = 85;
    const MAX_SUGGESTIONS: usize = 5;

    thread_local! {
        static CHECKER: RefCell<Option<Option<ISpellChecker>>> = const { RefCell::new(None) };
    }

    fn user_locale() -> Option<String> {
        let mut buffer = [0_u16; LOCALE_NAME_LENGTH];
        let length = unsafe { GetUserDefaultLocaleName(&mut buffer) };
        (length > 1).then(|| String::from_utf16_lossy(&buffer[..length as usize - 1]))
    }

    fn create_checker() -> Option<ISpellChecker> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let factory: ISpellCheckerFactory =
                CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)
                    .inspect_err(|error| eprintln!("spellchecker unavailable: {error}"))
                    .ok()?;
            let locale = user_locale().unwrap_or_else(|| FALLBACK_LANGUAGE.to_owned());
            let supported = factory
                .IsSupported(&HSTRING::from(locale.as_str()))
                .is_ok_and(|supported| supported.as_bool());
            let language = if supported {
                locale
            } else {
                FALLBACK_LANGUAGE.to_owned()
            };
            factory
                .CreateSpellChecker(&HSTRING::from(language.as_str()))
                .inspect_err(|error| eprintln!("failed to create the spellchecker: {error}"))
                .ok()
        }
    }

    fn with_checker<Output>(action: impl FnOnce(&ISpellChecker) -> Output) -> Option<Output> {
        CHECKER.with(|cell| {
            let mut slot = cell.borrow_mut();
            let checker = slot.get_or_insert_with(create_checker);
            checker.as_ref().map(action)
        })
    }

    pub fn check(text: &str) -> Vec<Range<usize>> {
        with_checker(|checker| {
            let mut ranges = Vec::new();
            let Ok(errors) = (unsafe { checker.Check(&HSTRING::from(text)) }) else {
                return ranges;
            };
            loop {
                let mut error = None;
                if unsafe { errors.Next(&mut error) }.is_err() {
                    break;
                }
                let Some(error) = error else {
                    break;
                };
                let (Ok(start), Ok(length), Ok(action)) =
                    (unsafe { (error.StartIndex(), error.Length(), error.CorrectiveAction()) })
                else {
                    continue;
                };
                if action == CORRECTIVE_ACTION_NONE {
                    continue;
                }
                if let Some(range) = utf16_range_to_bytes(text, start as usize, length as usize) {
                    ranges.push(range);
                }
            }
            ranges
        })
        .unwrap_or_default()
    }

    pub fn suggest(word: &str) -> Vec<String> {
        with_checker(|checker| {
            let mut suggestions = Vec::new();
            let Ok(list) = (unsafe { checker.Suggest(&HSTRING::from(word)) }) else {
                return suggestions;
            };
            while suggestions.len() < MAX_SUGGESTIONS {
                let mut item = [PWSTR::null()];
                let mut fetched = 0_u32;
                let result = unsafe { list.Next(&mut item, Some(&mut fetched)) };
                if result.is_err() || fetched == 0 {
                    break;
                }
                let pointer = item[0];
                if let Ok(text) = unsafe { pointer.to_string() } {
                    suggestions.push(text);
                }
                unsafe { CoTaskMemFree(Some(pointer.0 as _)) };
            }
            suggestions
        })
        .unwrap_or_default()
    }

    pub fn add_to_dictionary(word: &str) {
        with_checker(|checker| {
            if let Err(error) = unsafe { checker.Add(&HSTRING::from(word)) } {
                eprintln!("failed to add {word} to the dictionary: {error}");
            }
        });
    }
}

#[cfg(target_os = "macos")]
mod native {
    use std::ops::Range;

    use super::utf16_range_to_bytes;
    use crate::main_process::macos;

    pub use macos::{learn_word as add_to_dictionary, suggest};

    pub fn check(text: &str) -> Vec<Range<usize>> {
        macos::misspelled_utf16_ranges(text)
            .into_iter()
            .filter_map(|range| utf16_range_to_bytes(text, range.start, range.len()))
            .collect()
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
use hunspell as native;

pub use native::{add_to_dictionary, suggest};

pub fn init(enabled: bool, cx: &mut App) {
    refresh_when_ready(cx);
    mutualzz_ui::set_spellcheck_provider(cx, native::check);
    mutualzz_ui::set_spellcheck_enabled(cx, enabled);
}

#[cfg(not(any(windows, target_os = "macos")))]
fn refresh_when_ready(cx: &mut App) {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    hunspell::notify_when_ready(sender);
    cx.spawn(async move |cx| {
        while receiver.recv().await.is_some() {
            cx.update(mutualzz_ui::invalidate_spellcheck);
        }
    })
    .detach();
}

#[cfg(any(windows, target_os = "macos"))]
fn refresh_when_ready(_cx: &mut App) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_map_to_byte_ranges() {
        assert_eq!(utf16_range_to_bytes("helo world", 0, 4), Some(0..4));
        assert_eq!(utf16_range_to_bytes("héllo wrld", 6, 4), Some(7..11));
        assert_eq!(utf16_range_to_bytes("😀 teh", 3, 3), Some(5..8));
        assert_eq!(utf16_range_to_bytes("abc", 5, 1), None);
    }
}
