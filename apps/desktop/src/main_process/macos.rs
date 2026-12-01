use std::ffi::{c_char, c_void};
use std::ops::Range;
use std::ptr::{NonNull, null, null_mut};
use std::sync::Mutex;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::{NSApplication, NSSpellChecker, NSView, NSWindow, NSWorkspace};
use objc2_foundation::{NSDictionary, NSNotFound, NSNumber, NSRange, NSString, ns_string};

const LOGIN_ITEM_ENABLED: isize = 1;
const MAX_SUGGESTIONS: usize = 5;
const REACHABLE: u32 = 1 << 1;
const CONNECTION_REQUIRED: u32 = 1 << 2;
const CONNECTION_ON_TRAFFIC: u32 = 1 << 3;
const INTERVENTION_REQUIRED: u32 = 1 << 4;
const CONNECTION_ON_DEMAND: u32 = 1 << 5;
const ADDRESS_FAMILY_IPV4: u8 = 2;

type ReachabilityCallback = extern "C" fn(*const c_void, u32, *mut c_void);

#[repr(C)]
struct SocketAddress {
    length: u8,
    family: u8,
    port: u16,
    address: u32,
    padding: [u8; 8],
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSessionCopyCurrentDictionary() -> *mut NSDictionary<NSString, AnyObject>;
}

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

#[link(name = "SystemConfiguration", kind = "framework")]
unsafe extern "C" {
    fn SCNetworkReachabilityCreateWithAddress(
        allocator: *const c_void,
        address: *const SocketAddress,
    ) -> *const c_void;
    fn SCNetworkReachabilityGetFlags(target: *const c_void, flags: *mut u32) -> u8;
    fn SCNetworkReachabilitySetCallback(
        target: *const c_void,
        callback: Option<ReachabilityCallback>,
        context: *mut c_void,
    ) -> u8;
    fn SCNetworkReachabilitySetDispatchQueue(target: *const c_void, queue: *mut c_void) -> u8;
}

unsafe extern "C" {
    fn dispatch_queue_create(label: *const c_char, attributes: *mut c_void) -> *mut c_void;
}

pub fn set_dock_badge(count: u32) {
    let Some(marker) = MainThreadMarker::new() else {
        return;
    };
    let label = NSString::from_str(&if count == 0 {
        String::new()
    } else {
        count.to_string()
    });
    NSApplication::sharedApplication(marker)
        .dockTile()
        .setBadgeLabel(Some(&label));
}

pub fn prefers_reduced_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub fn is_screen_locked() -> bool {
    let session = unsafe { Retained::from_raw(CGSessionCopyCurrentDictionary()) };
    session
        .and_then(|session| session.objectForKey(ns_string!("CGSSessionScreenIsLocked")))
        .and_then(|locked| locked.downcast::<NSNumber>().ok())
        .is_some_and(|locked| locked.boolValue())
}

fn login_item() -> Option<Retained<AnyObject>> {
    let service = AnyClass::get(c"SMAppService")?;
    unsafe { msg_send![service, mainAppService] }
}

pub fn set_login_item(enabled: bool) -> bool {
    let Some(item) = login_item() else {
        return false;
    };
    let error: *mut *mut AnyObject = null_mut();
    let changed: Bool = if enabled {
        unsafe { msg_send![&*item, registerAndReturnError: error] }
    } else {
        unsafe { msg_send![&*item, unregisterAndReturnError: error] }
    };
    changed.as_bool()
}

pub fn is_login_item() -> bool {
    login_item().is_some_and(|item| {
        let status: isize = unsafe { msg_send![&*item, status] };
        status == LOGIN_ITEM_ENABLED
    })
}

fn window_of(view: NonNull<c_void>) -> Option<Retained<NSWindow>> {
    MainThreadMarker::new()?;
    unsafe { view.cast::<NSView>().as_ref() }.window()
}

pub fn hide_window(view: NonNull<c_void>) {
    if let Some(window) = window_of(view) {
        window.orderOut(None);
    }
}

pub fn is_window_visible(view: NonNull<c_void>) -> bool {
    window_of(view).is_some_and(|window| window.isVisible())
}

pub fn misspelled_utf16_ranges(text: &str) -> Vec<Range<usize>> {
    let checker = NSSpellChecker::sharedSpellChecker();
    let text = NSString::from_str(text);
    let length = text.length();
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < length {
        let found = unsafe {
            checker.checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(
                &text,
                start as isize,
                None,
                false,
                0,
                null_mut(),
            )
        };
        if found.location == NSNotFound as usize || found.length == 0 {
            break;
        }
        let end = found.location + found.length;
        ranges.push(found.location..end);
        start = end;
    }
    ranges
}

pub fn suggest(word: &str) -> Vec<String> {
    let checker = NSSpellChecker::sharedSpellChecker();
    let word = NSString::from_str(word);
    let range = NSRange::new(0, word.length());
    let language = checker.language();
    checker
        .guessesForWordRange_inString_language_inSpellDocumentWithTag(
            range,
            &word,
            Some(&language),
            0,
        )
        .map(|guesses| {
            guesses
                .iter()
                .map(|guess| guess.to_string())
                .take(MAX_SUGGESTIONS)
                .collect()
        })
        .unwrap_or_default()
}

pub fn learn_word(word: &str) {
    NSSpellChecker::sharedSpellChecker().learnWord(&NSString::from_str(word));
}

fn is_online(flags: u32) -> bool {
    if flags & REACHABLE == 0 {
        return false;
    }
    let connects_itself = flags & (CONNECTION_ON_TRAFFIC | CONNECTION_ON_DEMAND) != 0
        && flags & INTERVENTION_REQUIRED == 0;
    flags & CONNECTION_REQUIRED == 0 || connects_itself
}

type OnlineChanged = Box<dyn Fn(bool) + Send>;

static ONLINE_CHANGED: Mutex<Option<OnlineChanged>> = Mutex::new(None);

extern "C" fn reachability_changed(_target: *const c_void, flags: u32, _context: *mut c_void) {
    if let Ok(changed) = ONLINE_CHANGED.lock()
        && let Some(changed) = changed.as_ref()
    {
        changed(is_online(flags));
    }
}

pub fn watch_online(on_change: impl Fn(bool) + Send + 'static) {
    let address = SocketAddress {
        length: size_of::<SocketAddress>() as u8,
        family: ADDRESS_FAMILY_IPV4,
        port: 0,
        address: 0,
        padding: [0; 8],
    };
    unsafe {
        let target = SCNetworkReachabilityCreateWithAddress(null(), &address);
        if target.is_null() {
            return;
        }
        let mut flags = 0;
        if SCNetworkReachabilityGetFlags(target, &mut flags) != 0 {
            on_change(is_online(flags));
        }
        if let Ok(mut changed) = ONLINE_CHANGED.lock() {
            *changed = Some(Box::new(on_change));
        }
        SCNetworkReachabilitySetCallback(target, Some(reachability_changed), null_mut());
        let queue = dispatch_queue_create(c"com.mutualzz.network".as_ptr(), null_mut());
        SCNetworkReachabilitySetDispatchQueue(target, queue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reachability_flags_decide_the_online_state() {
        assert!(!is_online(0));
        assert!(is_online(REACHABLE));
        assert!(!is_online(REACHABLE | CONNECTION_REQUIRED));
        assert!(is_online(
            REACHABLE | CONNECTION_REQUIRED | CONNECTION_ON_DEMAND
        ));
        assert!(!is_online(
            REACHABLE | CONNECTION_REQUIRED | CONNECTION_ON_DEMAND | INTERVENTION_REQUIRED
        ));
    }
}
