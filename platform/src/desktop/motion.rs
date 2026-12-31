//! The person's wish for less motion.

use std::process::Command;

/// Whether the system's settings ask for fewer animations.
pub(crate) fn reduce_motion() -> bool {
    // GNOME (and the desktops that follow its settings) keep the switch in gsettings.
    Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "false")
}
