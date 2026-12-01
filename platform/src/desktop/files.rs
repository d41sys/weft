//! File panels and links, through the system's dialogs (`rfd`: the common dialogs of Windows, the
//! desktop portal on Linux) and the default handler (`open`).

use std::path::{Path, PathBuf};

use crate::files::{OpenOptions, SaveOptions};

/// Runs the dialog on a thread of its own: the call returns at once, as the macOS sheet does, and
/// `done` is called from that thread when the person has chosen.
pub(crate) fn open_panel(options: &OpenOptions, done: Box<dyn FnOnce(Vec<PathBuf>) + Send>) {
    let options = options.clone();
    std::thread::spawn(move || {
        // The common dialog with its own option for the list of recent files, when it is asked.
        #[cfg(windows)]
        if options.without_recent
            && let Some(chosen) = recentless::open(&options)
        {
            return done(chosen);
        }
        let mut dialog = rfd::FileDialog::new();
        if let Some(title) = &options.title {
            dialog = dialog.set_title(title);
        }
        if let Some(start) = &options.start {
            dialog = dialog.set_directory(start);
        }
        if !options.extensions.is_empty() && !options.directories {
            dialog = dialog.add_filter("Files", &options.extensions);
        }
        let chosen = match (options.directories, options.multiple) {
            (true, true) => dialog.pick_folders(),
            (true, false) => dialog.pick_folder().map(|p| vec![p]),
            (false, true) => dialog.pick_files(),
            (false, false) => dialog.pick_file().map(|p| vec![p]),
        };
        done(chosen.unwrap_or_default());
    });
}

pub(crate) fn save_panel(options: &SaveOptions, done: Box<dyn FnOnce(Option<PathBuf>) + Send>) {
    let options = options.clone();
    std::thread::spawn(move || {
        #[cfg(windows)]
        if options.without_recent
            && let Some(chosen) = recentless::save(&options)
        {
            return done(chosen);
        }
        let mut dialog = rfd::FileDialog::new();
        if let Some(title) = &options.title {
            dialog = dialog.set_title(title);
        }
        if let Some(start) = &options.start {
            dialog = dialog.set_directory(start);
        }
        if let Some(name) = &options.name {
            dialog = dialog.set_file_name(name);
        }
        if !options.extensions.is_empty() {
            dialog = dialog.add_filter("Files", &options.extensions);
        }
        let chosen = dialog
            .save_file()
            .map(|path| with_default_extension(path, &options.extensions));
        done(chosen);
    });
}

/// The common dialogs of Windows asked for directly, because the library that shows them for the
/// other panels has no way to say `FOS_DONTADDTORECENT`. `None` when the dialog could not be made
/// (the caller shows the other one); `Some(empty)` is a cancel.
#[cfg(windows)]
mod recentless {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS,
        FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PCWSTR};

    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(Some(0))
            .collect()
    }

    /// The options every dialog gets: out of the list of recent files, in the file system, and
    /// in the folder, with the title and the filter of the extensions it is given.
    fn set_up(
        dialog: &IFileDialog,
        extra: windows::Win32::UI::Shell::FILEOPENDIALOGOPTIONS,
        title: Option<&str>,
        start: Option<&Path>,
        extensions: &[String],
    ) -> windows::core::Result<()> {
        // SAFETY: calls on a dialog that was just made, with strings that live through them.
        unsafe {
            let options = dialog.GetOptions()?;
            dialog.SetOptions(options | FOS_DONTADDTORECENT | FOS_FORCEFILESYSTEM | extra)?;
            if let Some(title) = title {
                dialog.SetTitle(&HSTRING::from(title))?;
            }
            if let Some(start) = start {
                let at = wide(&start.to_string_lossy());
                if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                    PCWSTR(at.as_ptr()),
                    None::<&windows::Win32::System::Com::IBindCtx>,
                ) {
                    dialog.SetFolder(&folder)?;
                }
            }
            if !extensions.is_empty() {
                let name = wide("Files");
                let spec = wide(
                    &extensions
                        .iter()
                        .map(|e| format!("*.{e}"))
                        .collect::<Vec<_>>()
                        .join(";"),
                );
                dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(spec.as_ptr()),
                }])?;
            }
        }
        Ok(())
    }

    fn path_of(item: &IShellItem) -> Option<PathBuf> {
        // SAFETY: the name is a string the shell allocated, freed after it is copied.
        unsafe {
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = PathBuf::from(name.to_string().ok()?);
            CoTaskMemFree(Some(name.0.cast()));
            Some(path)
        }
    }

    pub(super) fn open(options: &OpenOptions) -> Option<Vec<PathBuf>> {
        // SAFETY: COM is started for this thread (a second start is harmless); the calls are those
        // of the dialog the system made for it, which this thread alone holds.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut extra = windows::Win32::UI::Shell::FILEOPENDIALOGOPTIONS(0);
            if options.multiple {
                extra |= FOS_ALLOWMULTISELECT;
            }
            if options.directories {
                extra |= FOS_PICKFOLDERS;
            }
            let extensions: &[String] = if options.directories {
                &[]
            } else {
                &options.extensions
            };
            let base: IFileDialog = windows::core::Interface::cast(&dialog).ok()?;
            set_up(
                &base,
                extra,
                options.title.as_deref(),
                options.start.as_deref(),
                extensions,
            )
            .ok()?;
            if dialog.Show(None).is_err() {
                // The person cancelled.
                return Some(Vec::new());
            }
            let results = dialog.GetResults().ok()?;
            let count = results.GetCount().ok()?;
            Some(
                (0..count)
                    .filter_map(|i| results.GetItemAt(i).ok())
                    .filter_map(|item| path_of(&item))
                    .collect(),
            )
        }
    }

    pub(super) fn save(options: &SaveOptions) -> Option<Option<PathBuf>> {
        // SAFETY: as for `open`.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let base: IFileDialog = windows::core::Interface::cast(&dialog).ok()?;
            set_up(
                &base,
                windows::Win32::UI::Shell::FILEOPENDIALOGOPTIONS(0),
                options.title.as_deref(),
                options.start.as_deref(),
                &options.extensions,
            )
            .ok()?;
            if let Some(name) = &options.name {
                dialog.SetFileName(&HSTRING::from(name.as_str())).ok()?;
            }
            if let Some(first) = options.extensions.first() {
                dialog
                    .SetDefaultExtension(&HSTRING::from(first.as_str()))
                    .ok()?;
            }
            if dialog.Show(None).is_err() {
                return Some(None);
            }
            let item = dialog.GetResult().ok()?;
            Some(path_of(&item))
        }
    }
}

/// `path` with the first of `extensions` added when it has none.
fn with_default_extension(path: PathBuf, extensions: &[String]) -> PathBuf {
    match extensions.first() {
        Some(ext) if path.extension().is_none() => path.with_extension(ext),
        _ => path,
    }
}

pub(crate) fn open_url(url: &str) -> bool {
    open::that_detached(url).is_ok()
}

fn spawn(mut command: std::process::Command) -> bool {
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}

/// The file manager with `path` selected: Explorer's `/select,` on Windows; on Linux the file
/// manager's own D-Bus interface, and the folder that holds it opened when there is none.
pub(crate) fn reveal_in_file_manager(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("explorer.exe");
        command.raw_arg(format!("/select,\"{}\"", path.display()));
        // Explorer answers 1 for what it showed, so only a failure to start is a failure.
        spawn(command)
    }
    #[cfg(not(windows))]
    {
        let url = format!("file://{}", percent_encode(&path.to_string_lossy()));
        let mut command = std::process::Command::new("dbus-send");
        command.args([
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.FileManager1",
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1.ShowItems",
        ]);
        command.arg(format!("array:string:{url}")).arg("string:");
        let shown = command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        shown || path.parent().is_some_and(open_folder)
    }
}

pub(crate) fn open_folder(path: &Path) -> bool {
    open::that_detached(path).is_ok()
}

/// GNOME's Sushi, where it is installed.
pub(crate) fn preview_file(path: &Path) -> bool {
    #[cfg(windows)]
    {
        let _ = path;
        false
    }
    #[cfg(not(windows))]
    {
        let mut command = std::process::Command::new("sushi");
        command.arg(path);
        spawn(command)
    }
}

/// The icon the shell draws for `path`, 32 px square (the shell's large icon), as a PNG.
#[cfg(windows)]
pub(crate) fn file_icon(path: &Path, _side: u32) -> Option<Vec<u8>> {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC,
        GetDIBits, GetObjectW, ReleaseDC,
    };
    use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
    use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};
    use windows::core::PCWSTR;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut info = SHFILEINFOW::default();
    // SAFETY: `wide` is a zero-ended string and `info` is the structure the call fills; the
    // icon and the bitmaps it gives are ours to free, which is done on every way out.
    unsafe {
        let got = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if got == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let mut parts = ICONINFO::default();
        let mut out = None;
        if GetIconInfo(info.hIcon, &mut parts).is_ok() {
            let mut bitmap = BITMAP::default();
            let read = GetObjectW(
                parts.hbmColor.into(),
                std::mem::size_of::<BITMAP>() as i32,
                Some((&mut bitmap as *mut BITMAP).cast()),
            );
            if read != 0 && bitmap.bmWidth > 0 && bitmap.bmHeight > 0 {
                let (w, h) = (bitmap.bmWidth, bitmap.bmHeight);
                let mut header = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        // A negative height asks for the top row first.
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut pixels = vec![0u8; (w * h * 4) as usize];
                let dc = GetDC(None);
                let lines = GetDIBits(
                    dc,
                    parts.hbmColor,
                    0,
                    h as u32,
                    Some(pixels.as_mut_ptr().cast()),
                    &mut header,
                    DIB_RGB_COLORS,
                );
                ReleaseDC(None, dc);
                if lines != 0 {
                    out = icon_png(w as u32, h as u32, pixels);
                }
            }
            let _ = DeleteObject(parts.hbmColor.into());
            let _ = DeleteObject(parts.hbmMask.into());
        }
        let _ = DestroyIcon(info.hIcon);
        out
    }
}

/// A PNG of `bgra` pixels, the order a Windows bitmap has. An icon whose bitmap carries no alpha
/// at all is drawn whole.
#[cfg(windows)]
fn icon_png(w: u32, h: u32, mut bgra: Vec<u8>) -> Option<Vec<u8>> {
    let opaque = bgra.chunks_exact(4).all(|p| p[3] == 0);
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
        if opaque {
            p[3] = 255;
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&bgra).ok()?;
    Some(out)
}

/// No icon theme is read on Linux: the picture fails and the app shows a symbol of its own.
#[cfg(not(windows))]
pub(crate) fn file_icon(_: &Path, _: u32) -> Option<Vec<u8>> {
    None
}

/// `text` with what a `file:` address cannot hold written as `%XX`.
#[cfg(not(windows))]
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn a_path_is_made_into_the_address_the_file_manager_takes() {
        assert_eq!(percent_encode("/home/a b/ü.png"), "/home/a%20b/%C3%BC.png");
    }

    #[test]
    fn a_name_with_no_extension_gets_the_first() {
        let exts = ["png".to_string(), "jpg".to_string()];
        assert_eq!(
            with_default_extension(PathBuf::from("/a/b"), &exts),
            PathBuf::from("/a/b.png")
        );
        assert_eq!(
            with_default_extension(PathBuf::from("/a/b.txt"), &exts),
            PathBuf::from("/a/b.txt")
        );
        assert_eq!(
            with_default_extension(PathBuf::from("/a/b"), &[]),
            PathBuf::from("/a/b")
        );
    }
}
