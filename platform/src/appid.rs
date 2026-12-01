//! The application's identifier: a reverse-domain name (`com.example.bate`) that names it to the
//! system where a name is needed: the toasts of Windows, the lock of a single instance, the
//! entry that starts it at login.

use std::sync::Mutex;

static ID: Mutex<Option<String>> = Mutex::new(None);

/// Sets the identifier. Letters, digits, `.`, `-` and `_` only.
pub fn set_app_id(id: impl Into<String>) {
    *ID.lock().unwrap_or_else(|e| e.into_inner()) = Some(id.into());
}

/// The identifier the program set, if it did.
pub fn app_id() -> Option<String> {
    ID.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
