//! Switches for development and measuring that the environment sets: `WEFT_FRAME_TRACE`,
//! `WEFT_UPDATE_SNAPSHOTS`, `WEFT_NO_GPU`, `WEFT_FONTS`, `WEFT_VSYNC`, `WEFT_FRAME_CAP`,
//! `WEFT_SELF_DRIVE`, `WEFT_A11Y_WARN` and `WEFT_PERF_WARN`. They are read through [`var`] and
//! [`var_os`] only, and those answer in a debug build and in a build made with the `dev-env`
//! feature, and say there is no variable in any other: a release build of an application does
//! what its person asked of it, not what a variable left in the shell of a machine says.
//!
//! - `WEFT_A11Y_WARN=1`: emits a once-per-key stderr diagnostic when a focusable text input has
//!   no accessible name.
//! - `WEFT_PERF_WARN=1`: emits a once-per-key stderr diagnostic when a scrollable container lays
//!   out with a 0px viewport along its scroll axis.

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
        // Cargo always sets `CARGO_PKG_NAME` for test binaries, avoiding any `unsafe` env mutation.
        const PRESENT: &str = "CARGO_PKG_NAME";
        const ABSENT: &str = "WEFT_DEV_ENV_TEST_NEVER_SET_987654";
        if cfg!(any(debug_assertions, feature = "dev-env")) {
            assert_eq!(var(PRESENT).as_deref(), Some("weft-base"));
            assert!(var_os(PRESENT).is_some());
        } else {
            assert_eq!(var(PRESENT), None, "a release build reads no switch");
            assert_eq!(var_os(PRESENT), None);
        }
        assert_eq!(var(ABSENT), None);
        assert_eq!(var_os(ABSENT), None);
    }
}
