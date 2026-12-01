//! Self-drive: the window host plays a list of key presses and clicks into its own window,
//! then writes the scene's tree to a file and quits (`WEFT_SELF_DRIVE`).
//!
//! It plays them as real `NSEvent`s, which only macOS has: elsewhere the variable is refused.

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
pub(crate) use mac::{Drive, Turn};

#[cfg(not(target_os = "macos"))]
mod none {
    use std::path::PathBuf;

    use winit::window::Window;

    /// Never made, but the host matches on it.
    #[allow(dead_code)]
    pub(crate) enum Turn {
        Wait,
        Sent,
        Failed(String),
        Finished,
    }

    /// There is no self-drive on this system: no value of this type is made.
    pub(crate) struct Drive {
        pub(crate) out: Option<PathBuf>,
        never: std::convert::Infallible,
    }

    impl Drive {
        pub(crate) fn from_env() -> Result<Option<Drive>, String> {
            match weft_base::dev::var_os("WEFT_SELF_DRIVE") {
                Some(_) => Err("WEFT_SELF_DRIVE plays NSEvents, which only macOS has".to_string()),
                None => Ok(None),
            }
        }

        pub(crate) fn frame_drawn(&mut self) {
            match self.never {}
        }

        pub(crate) fn turn(&mut self, _: &Window) -> Turn {
            match self.never {}
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) use none::{Drive, Turn};
