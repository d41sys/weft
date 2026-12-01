//! The current user's registry on Windows: a string under a key of `HKEY_CURRENT_USER`, which is
//! where a link scheme and a login item are written.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// An open key, closed when dropped.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by this module and is closed once.
        unsafe { RegCloseKey(self.0) };
    }
}

fn create(subkey: &str) -> Result<Key, String> {
    let mut key: HKEY = null_mut();
    let name = wide(subkey);
    // SAFETY: `name` ends in a zero and outlives the call; `key` is where the system writes.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            name.as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            null(),
            &mut key,
            null_mut(),
        )
    };
    if status == ERROR_SUCCESS {
        Ok(Key(key))
    } else {
        Err(format!("cannot open HKCU\\{subkey}: error {status}"))
    }
}

fn open(subkey: &str, access: u32) -> Option<Key> {
    let mut key: HKEY = null_mut();
    let name = wide(subkey);
    // SAFETY: as in `create`.
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, name.as_ptr(), 0, access, &mut key) };
    (status == ERROR_SUCCESS).then_some(Key(key))
}

/// Sets the string `name` (the key's default value when empty) under `subkey`, making the key.
pub(crate) fn set_string(subkey: &str, name: &str, value: &str) -> Result<(), String> {
    let key = create(subkey)?;
    let (name, value) = (wide(name), wide(value));
    // SAFETY: both strings end in a zero; the size counts bytes including it.
    let status = unsafe {
        RegSetValueExW(
            key.0,
            name.as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("cannot write HKCU\\{subkey}: error {status}"))
    }
}

/// The string `name` under `subkey`; `None` when it is not there.
pub(crate) fn get_string(subkey: &str, name: &str) -> Option<String> {
    let key = open(subkey, KEY_READ)?;
    let name = wide(name);
    let mut size = 0u32;
    // SAFETY: the first call asks for the size alone.
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            null(),
            null_mut(),
            null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    // SAFETY: the buffer holds `size` bytes.
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            null(),
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]))
}

/// Removes the value `name` under `subkey`. Not being there is not an error.
pub(crate) fn delete_value(subkey: &str, name: &str) -> Result<(), String> {
    let Some(key) = open(subkey, KEY_WRITE) else {
        return Ok(());
    };
    let name = wide(name);
    // SAFETY: `name` ends in a zero.
    let status = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
    // 2 is `ERROR_FILE_NOT_FOUND`.
    if status == ERROR_SUCCESS || status == 2 {
        Ok(())
    } else {
        Err(format!("cannot remove HKCU\\{subkey}: error {status}"))
    }
}
