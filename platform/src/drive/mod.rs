//! Self-drive: the window host plays a list of key presses and clicks into its own window,
//! then writes the scene's tree to a file and quits (`WEFT_SELF_DRIVE`).
//!
//! It plays them as real `NSEvent`s, which only macOS has: elsewhere the variable is refused.

/// What the host does after asking the drive for its turn.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) enum Turn {
    /// Nothing to send yet.
    Wait,
    /// A step went into the window: a frame is wanted.
    Sent,
    /// Every step was sent and its frame drawn.
    Finished,
    /// Self-drive failed and should abort the run with this message.
    Failed(String),
}

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
pub(crate) use mac::Drive;

#[cfg(not(target_os = "macos"))]
mod none {
    use std::path::PathBuf;

    use winit::window::Window;

    use super::Turn;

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
pub(crate) use none::Drive;
