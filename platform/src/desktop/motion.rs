//! The person's wish for less motion.

/// Whether the system's settings ask for fewer animations.
pub(crate) fn reduce_motion() -> bool {
    imp::reduce_motion()
}

#[cfg(target_os = "windows")]
mod imp {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    pub(super) fn reduce_motion() -> bool {
        let mut animations: i32 = 1;
        // SAFETY: the call writes one BOOL through the pointer, which is to a live `i32`.
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut animations as *mut i32).cast(),
                0,
            )
        };
        ok != 0 && animations == 0
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use std::process::Command;

    pub(super) fn reduce_motion() -> bool {
        // GNOME (and the desktops that follow its settings) keep the switch in gsettings.
        Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "false")
    }
}
