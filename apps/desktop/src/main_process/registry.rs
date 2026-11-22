#![cfg(windows)]

use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegGetValueW, RegSetValueExW,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

pub fn set_string(path: &str, name: Option<&str>, value: &str) -> bool {
    let path_wide = wide(path);
    let name_wide = name.map(wide);
    let value_wide = wide(value);
    let mut key: HKEY = std::ptr::null_mut();
    unsafe {
        let created = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path_wide.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if created != 0 {
            return false;
        }
        let written = RegSetValueExW(
            key,
            name_wide
                .as_ref()
                .map_or(std::ptr::null(), |name| name.as_ptr()),
            0,
            REG_SZ,
            value_wide.as_ptr().cast(),
            (value_wide.len() * std::mem::size_of::<u16>()) as u32,
        );
        RegCloseKey(key);
        written == 0
    }
}

pub fn get_string(path: &str, name: &str) -> Option<String> {
    let path_wide = wide(path);
    let name_wide = wide(name);
    let mut byte_length: u32 = 0;
    unsafe {
        let sized = RegGetValueW(
            HKEY_CURRENT_USER,
            path_wide.as_ptr(),
            name_wide.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut byte_length,
        );
        if sized != 0 || byte_length == 0 {
            return None;
        }
        let mut buffer = vec![0_u16; byte_length as usize / 2];
        let read = RegGetValueW(
            HKEY_CURRENT_USER,
            path_wide.as_ptr(),
            name_wide.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut byte_length,
        );
        if read != 0 {
            return None;
        }
        let length = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..length]))
    }
}

pub fn delete_value(path: &str, name: &str) -> bool {
    let path_wide = wide(path);
    let name_wide = wide(name);
    let deleted =
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, path_wide.as_ptr(), name_wide.as_ptr()) };
    deleted == 0 || deleted == windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND
}
