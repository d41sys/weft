//! Switches for development and measuring that the environment sets: `WEFT_FRAME_TRACE`,
//! `WEFT_UPDATE_SNAPSHOTS`, `WEFT_NO_GPU`, `WEFT_FONTS`, `WEFT_VSYNC`, `WEFT_FRAME_CAP` and
//! `WEFT_SELF_DRIVE`. They are read through [`var`] and [`var_os`] only, and those answer in a
//! debug build and in a build made with the `dev-env` feature, and say there is no variable in
//! any other: a release build of an application does what its person asked of it, not what a
//! variable left in the shell of a machine says.

use std::ffi::OsString;

/// Whether this build reads the development switches.
pub const ENABLED: bool = cfg!(any(debug_assertions, feature = "dev-env"));

/// The value of a development switch; `None` when it is not set, is not text, or this build
/// does not read the switches (see the module).
pub fn var(name: &str) -> Option<String> {
    if ENABLED {
        std::env::var(name).ok()
    } else {
        None
    }
}

/// As [`var`], for a value that need not be text (a path).
pub fn var_os(name: &str) -> Option<OsString> {
    if ENABLED {
        std::env::var_os(name)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A release build is deaf to the switches; a debug build hears them. Each of the two is run
    /// by the builds it is about (`cargo test --release -p weft-base`).
    #[test]
    fn the_switches_are_read_only_where_the_build_reads_them() {
        const NAME: &str = "WEFT_DEV_ENV_TEST_ONLY";
        // SAFETY: this is the only test that touches this name, and nothing else reads it.
        unsafe { std::env::set_var(NAME, "1") };
        if cfg!(any(debug_assertions, feature = "dev-env")) {
            assert_eq!(var(NAME).as_deref(), Some("1"));
            assert!(var_os(NAME).is_some());
        } else {
            assert_eq!(var(NAME), None, "a release build reads no switch");
            assert_eq!(var_os(NAME), None);
        }
        unsafe { std::env::remove_var(NAME) };
        assert_eq!(var(NAME), None);
    }
}
