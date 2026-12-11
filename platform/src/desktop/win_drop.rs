//! OLE drop target for a window. The window library's target reads CF_HDROP only.

use std::cell::RefCell;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr;

use weft_base::Point;
use windows::Win32::Foundation::{HGLOBAL, HWND, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK,
    DROPEFFECT_MOVE, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, OleInitialize,
    OleUninitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::{Ref, implement, w};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::clipboard::CLIPBOARD_LIMIT;
use crate::drag::{Dragged, DropAction, bitmap_png};
use crate::windows::SharedScene;

/// Releases the drop target and its OLE initialization before the window is destroyed.
pub(crate) struct Registration(HWND);

impl Registration {
    pub(crate) fn new(
        window: &Window,
        scene: SharedScene,
        wake: impl Fn() + 'static,
    ) -> windows::core::Result<Self> {
        let handle = window.window_handle().map_err(|_| {
            windows::core::Error::from_hresult(windows::Win32::Foundation::E_HANDLE)
        })?;
        let RawWindowHandle::Win32(h) = handle.as_raw() else {
            return Err(windows::Win32::Foundation::E_HANDLE.into());
        };
        let hwnd = HWND(h.hwnd.get() as *mut _);
        // SAFETY: this is the window's UI thread. RegisterDragDrop retains the target and
        // only calls it on this apartment's thread, where it may use the scene.
        unsafe {
            OleInitialize(None)?;
            let target: IDropTarget = Target {
                hwnd,
                scene,
                wake: Box::new(wake),
                offered: RefCell::new(None),
                png: RegisterClipboardFormatW(w!("PNG")) as u16,
                url: RegisterClipboardFormatW(w!("UniformResourceLocatorW")) as u16,
            }
            .into();
            if let Err(e) = RegisterDragDrop(hwnd, &target) {
                OleUninitialize();
                return Err(e);
            }
        }
        Ok(Self(hwnd))
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: this thread registered the target and initialized OLE, once each.
        unsafe {
            let _ = RevokeDragDrop(self.0);
            OleUninitialize();
        }
    }
}

#[implement(IDropTarget)]
struct Target {
    hwnd: HWND,
    scene: SharedScene,
    wake: Box<dyn Fn()>,
    offered: RefCell<Option<(u16, Dragged)>>,
    png: u16,
    url: u16,
}

impl Target {
    fn point(&self, pt: &POINTL) -> Option<Point> {
        let mut pt = POINT { x: pt.x, y: pt.y };
        // SAFETY: hwnd is still registered; pt is writable client point storage.
        unsafe {
            if !ScreenToClient(self.hwnd, &mut pt).as_bool() {
                return None;
            }
            let dpi = GetDpiForWindow(self.hwnd);
            (dpi != 0).then(|| {
                Point::new(
                    pt.x as f32 * 96.0 / dpi as f32,
                    pt.y as f32 * 96.0 / dpi as f32,
                )
            })
        }
    }

    fn preview(&self, data: &IDataObject) -> Option<(u16, Dragged)> {
        // SAFETY: data and each format descriptor are live for the call.
        let has = |f| f != 0 && unsafe { data.QueryGetData(&format(f)).is_ok() };
        if let Some(paths) = paths(data) {
            return Some((CF_HDROP.0, Dragged::Files(paths)));
        }
        for f in [self.png, CF_DIBV5.0, CF_DIB.0] {
            if has(f) {
                return Some((f, Dragged::Image(Vec::new())));
            }
        }
        if has(self.url) {
            Some((self.url, Dragged::Url(String::new())))
        } else if has(CF_UNICODETEXT.0) {
            Some((CF_UNICODETEXT.0, Dragged::Text(String::new())))
        } else {
            None
        }
    }

    fn leave(&self) {
        if let Ok(mut scene) = self.scene.try_borrow_mut() {
            scene.files_left();
        }
        (self.wake)();
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.offered
            .replace(data.as_ref().and_then(|d| self.preview(d)));
        self.DragOver(keys, pt, effect)
    }

    fn DragOver(
        &self,
        _: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let action = self.point(pt).and_then(|at| {
            let offered = self.offered.borrow();
            let (_, preview) = offered.as_ref()?;
            let mut scene = self.scene.try_borrow_mut().ok()?;
            scene.payload_over(preview, at);
            scene.drop_action()
        });
        (self.wake)();
        // SAFETY: OLE supplies the in/out effect flag for this call.
        unsafe { *effect = negotiated(*effect, action) };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.offered.take();
        self.leave();
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        // SAFETY: OLE supplies the in/out effect flag for this call.
        let allowed = unsafe { *effect };
        let action = self.offered.take().and_then(|(f, preview)| {
            let at = self.point(pt)?;
            let data = data.as_ref()?;
            let payload = match preview {
                Dragged::Files(_) => preview,
                Dragged::Text(_) => Dragged::Text(text(data, f)?),
                Dragged::Url(_) => Dragged::Url(text(data, f)?),
                Dragged::Image(_) => Dragged::Image(bytes(data, f, |b| {
                    if f == self.png {
                        Some(b.to_vec())
                    } else {
                        bitmap_png(b)
                    }
                })?),
            };
            let mut scene = self.scene.try_borrow_mut().ok()?;
            scene.payload_over(&payload, at);
            let action = negotiated(allowed, scene.drop_action());
            (action != DROPEFFECT_NONE && scene.payload_dropped(payload, at)).then_some(action)
        });
        // SAFETY: same in/out effect flag as above.
        unsafe { *effect = action.unwrap_or(DROPEFFECT_NONE) };
        if action.is_none() {
            self.leave();
        } else {
            (self.wake)();
        }
        Ok(())
    }
}

fn negotiated(allowed: DROPEFFECT, action: Option<DropAction>) -> DROPEFFECT {
    allowed
        & match action {
            Some(DropAction::Copy) => DROPEFFECT_COPY,
            Some(DropAction::Move) => DROPEFFECT_MOVE,
            Some(DropAction::Link) => DROPEFFECT_LINK,
            None => DROPEFFECT_NONE,
        }
}

fn format(f: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: f,
        ptd: ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

struct Medium(STGMEDIUM);

impl Medium {
    fn read(data: &IDataObject, f: u16) -> Option<Self> {
        // SAFETY: data is the drag's IDataObject and we describe the expected HGLOBAL format.
        unsafe { data.GetData(&format(f)).ok().map(Self) }
    }

    fn handle(&self) -> Option<HGLOBAL> {
        if self.0.tymed != TYMED_HGLOBAL.0 as u32 {
            return None;
        }
        // SAFETY: tymed selects the hGlobal member of the union.
        Some(unsafe { self.0.u.hGlobal })
    }
}

impl Drop for Medium {
    fn drop(&mut self) {
        // SAFETY: this is the medium from GetData, released exactly once after unlocking.
        unsafe { ReleaseStgMedium(&mut self.0) };
    }
}

fn paths(data: &IDataObject) -> Option<Vec<PathBuf>> {
    let medium = Medium::read(data, CF_HDROP.0)?;
    let drop = HDROP(medium.handle()?.0);
    // SAFETY: CF_HDROP holds the shell's DROPFILES block. The shell reports the name length
    // before copying into the buffer, and the medium stays alive while we use it.
    let paths = unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        (0..count)
            .filter_map(|i| {
                let size = DragQueryFileW(drop, i, None);
                let mut wide = vec![0; size as usize + 1];
                let n = DragQueryFileW(drop, i, Some(&mut wide)) as usize;
                (n != 0).then(|| PathBuf::from(OsString::from_wide(&wide[..n])))
            })
            .collect::<Vec<_>>()
    };
    (!paths.is_empty()).then_some(paths)
}

fn bytes<T>(data: &IDataObject, f: u16, read: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    let medium = Medium::read(data, f)?;
    let handle = medium.handle()?;
    // SAFETY: the HGLOBAL lives as long as the medium. Read only the bounded number of bytes
    // the system reports while it is locked; the result of `read` cannot borrow them.
    unsafe {
        let len = GlobalSize(handle);
        if len == 0 || len > CLIPBOARD_LIMIT {
            return None;
        }
        let p = GlobalLock(handle).cast::<u8>();
        if p.is_null() {
            return None;
        }
        let result = read(std::slice::from_raw_parts(p, len));
        let _ = GlobalUnlock(handle);
        result
    }
}

fn text(data: &IDataObject, f: u16) -> Option<String> {
    bytes(data, f, |b| {
        let units = b
            .chunks_exact(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .take_while(|&u| u != 0);
        Some(
            char::decode_utf16(units)
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect(),
        )
    })
}
