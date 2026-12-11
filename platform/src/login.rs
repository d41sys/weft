//! Launch at login: whether the application starts when the person signs in.
//!
//! macOS keeps a launch agent for the user (`~/Library/LaunchAgents/<id>.plist`, run at load),
//! Windows a value under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`, other
//! desktops a desktop entry in `~/.config/autostart`. They name the program that is running now.
//! A page has none.

#[cfg(all(not(target_family = "wasm"), any(not(mobile), test)))]
use std::path::Path;

/// Whether the application is set to start when the person signs in.
pub fn launch_at_login(id: &str) -> bool {
    imp::get(id)
}

/// Turns launching at login on or off for the program that is running. `Err` says why it could
/// not be done, and for a page that it cannot be.
pub fn set_launch_at_login(id: &str, enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot find the program: {e}"))?;
    imp::set(id, &exe, enabled)
}

/// What an `id` may be in a file name: letters, digits, `.`, `-` and `_`, neither empty,
/// starting with `.` or `-`, nor containing `..`.
pub(crate) fn check_id(id: &str) -> Result<(), String> {
    if !id.is_empty()
        && !id.starts_with(['.', '-'])
        && !id.contains("..")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        Ok(())
    } else {
        Err(format!(
            "{id:?} is not a name for a login item (letters, digits, . - _, no leading ./- or ..)"
        ))
    }
}

/// The launch agent of macOS: run `exe` at load, once, and keep nothing alive.
#[cfg(any(target_os = "macos", all(test, not(target_family = "wasm"))))]
pub(crate) fn launch_agent(id: &str, exe: &Path) -> String {
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \t<key>Label</key>\n\t<string>{}</string>\n\
         \t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>{}</string>\n\t</array>\n\
         \t<key>RunAtLoad</key>\n\t<true/>\n\
         </dict>\n</plist>\n",
        escape(id),
        escape(&exe.display().to_string())
    )
}

/// The desktop entry of the other desktops.
#[cfg(any(desktop_unix, all(test, not(target_family = "wasm"))))]
pub(crate) fn autostart_entry(id: &str, exe: &Path) -> Result<String, String> {
    check_id(id)?;
    let raw_exe = exe.display().to_string();
    if raw_exe.is_empty() || raw_exe.contains(['\r', '\n', '\0']) {
        return Err(format!("{exe:?} cannot be placed in an autostart entry"));
    }
    let exec = crate::launch::escape_desktop_exec(&raw_exe);
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName={id}\nExec=\"{exec}\"\nX-GNOME-Autostart-enabled=true\n"
    ))
}

/// Formats the Windows `Run` registry value for `exe`, refusing characters that would break out
/// of the double-quoted command string or inject control bytes.
#[cfg(any(target_os = "windows", all(test, not(target_family = "wasm"))))]
pub(crate) fn windows_run_value(exe: &Path) -> Result<String, String> {
    let raw = exe.display().to_string();
    if raw.is_empty() || raw.contains(['"', '\r', '\n', '\0']) || raw.ends_with('\\') {
        return Err(format!("{exe:?} cannot be placed in a Windows Run value"));
    }
    Ok(format!("\"{raw}\""))
}

/// Writes `text` to `path` (making its folder) when `enabled`, removes the file when not.
#[cfg(not(any(target_family = "wasm", mobile)))]
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub(crate) fn file_entry(path: &Path, text: &str, enabled: bool) -> Result<(), String> {
    if enabled {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
        }
        std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
    } else {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("cannot remove {}: {e}", path.display())),
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::{Path, PathBuf};

    fn path(id: &str) -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        Some(
            Path::new(&home)
                .join("Library/LaunchAgents")
                .join(format!("{id}.plist")),
        )
    }

    pub(super) fn get(id: &str) -> bool {
        super::check_id(id).is_ok() && path(id).is_some_and(|p| p.exists())
    }

    pub(super) fn set(id: &str, exe: &Path, enabled: bool) -> Result<(), String> {
        super::check_id(id)?;
        let path = path(id).ok_or("no home folder")?;
        super::file_entry(&path, &super::launch_agent(id, exe), enabled)
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::path::Path;

    use crate::registry;

    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    pub(super) fn get(id: &str) -> bool {
        super::check_id(id).is_ok() && registry::get_string(RUN, id).is_some()
    }

    pub(super) fn set(id: &str, exe: &Path, enabled: bool) -> Result<(), String> {
        super::check_id(id)?;
        if enabled {
            let value = super::windows_run_value(exe)?;
            registry::set_string(RUN, id, &value)
        } else {
            registry::delete_value(RUN, id)
        }
    }
}

#[cfg(desktop_unix)]
mod imp {
    use std::path::{Path, PathBuf};

    fn path(id: &str) -> Option<PathBuf> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))?;
        Some(config.join("autostart").join(format!("{id}.desktop")))
    }

    pub(super) fn get(id: &str) -> bool {
        super::check_id(id).is_ok() && path(id).is_some_and(|p| p.exists())
    }

    pub(super) fn set(id: &str, exe: &Path, enabled: bool) -> Result<(), String> {
        super::check_id(id)?;
        let path = path(id).ok_or("no configuration folder")?;
        if enabled {
            let text = super::autostart_entry(id, exe)?;
            super::file_entry(&path, &text, true)
        } else {
            super::file_entry(&path, "", false)
        }
    }
}

#[cfg(mobile)]
mod imp {
    use std::path::Path;

    pub(super) fn get(_: &str) -> bool {
        false
    }

    pub(super) fn set(_: &str, _: &Path, _: bool) -> Result<(), String> {
        Err("an app on a phone cannot start when the person signs in".to_string())
    }
}

#[cfg(target_family = "wasm")]
mod imp {
    use std::path::Path;

    pub(super) fn get(_: &str) -> bool {
        false
    }

    pub(super) fn set(_: &str, _: &Path, _: bool) -> Result<(), String> {
        Err("a page cannot start when the person signs in".to_string())
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn the_launch_agent_runs_the_program_at_load() {
        let text = launch_agent("app.one", Path::new("/Applications/A & B/bin"));
        assert!(text.contains("<key>Label</key>\n\t<string>app.one</string>"));
        assert!(text.contains("<string>/Applications/A &amp; B/bin</string>"));
        assert!(text.contains("<key>RunAtLoad</key>\n\t<true/>"));
    }

    #[test]
    fn the_autostart_entry_quotes_the_program() {
        let text = autostart_entry("app.one", Path::new("/opt/a b/bin")).unwrap();
        assert!(text.contains("Exec=\"/opt/a b/bin\"\n"));
    }

    #[test]
    fn autostart_entry_escapes_exec_specials_and_rejects_injection() {
        let text = autostart_entry("app.one", Path::new("/opt/a\"b`c$d%U\\e")).unwrap();
        assert!(text.contains("Exec=\"/opt/a\\\\\"b\\\\`c\\\\$d%%U\\\\\\\\e\"\n"));

        assert!(autostart_entry("app.one", Path::new("")).is_err());
        assert!(autostart_entry("app.one", Path::new("/opt/a\nExec=evil")).is_err());
        assert!(autostart_entry("app.one", Path::new("/opt/a\rExec=evil")).is_err());
        assert!(autostart_entry("app.one", Path::new("/opt/a\0b")).is_err());
        assert!(autostart_entry("app\nExec=evil", Path::new("/opt/bin")).is_err());
        assert!(autostart_entry(".evil", Path::new("/opt/bin")).is_err());
        assert!(autostart_entry("..", Path::new("/opt/bin")).is_err());
    }

    #[test]
    fn windows_run_value_rejects_quotes_and_control_chars() {
        assert_eq!(
            windows_run_value(Path::new("C:\\Program Files\\App\\app.exe")).unwrap(),
            "\"C:\\Program Files\\App\\app.exe\""
        );
        for bad in [
            "",
            "C:\\app\" /c calc.exe",
            "C:\\app\r\n.exe",
            "C:\\app\0.exe",
            "C:\\dir\\",
        ] {
            assert!(
                windows_run_value(Path::new(bad)).is_err(),
                "should reject {bad:?}"
            );
        }
    }

    #[test]
    fn an_entry_is_written_and_taken_away_again() {
        let dir = std::env::temp_dir().join(format!("weft-login-{}", std::process::id()));
        let path = dir.join("sub/app.one.plist");
        file_entry(&path, "x", true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "x");
        file_entry(&path, "x", false).unwrap();
        assert!(!path.exists());
        // Taking away what is not there is not an error.
        file_entry(&path, "x", false).unwrap();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_name_with_a_slash_or_dotfile_or_traversal_is_refused() {
        for bad in [
            "",
            ".",
            "..",
            ".evil",
            ".hidden.app",
            "-flag",
            "a..b",
            "../evil",
            "../../.config/autostart/evil",
            "a/b",
            "a\\b",
            "a\nb",
            "a\0b",
        ] {
            assert!(check_id(bad).is_err(), "should reject {bad:?}");
        }
        assert!(check_id("com.example.app-1_x").is_ok());
    }
}
