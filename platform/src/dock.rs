//! The application's presence outside its windows: the badge on its Dock icon and its item in the
//! system's status bar.
//!
//! Both are the host's, set from a scene's description (`Windows::set_badge`, `Scene::tray`) and
//! kept until set again. A status item is made once and changed in place, so that it keeps its
//! place in the bar.

use crate::menu::{Menu, Tray};

/// Gives the Dock icon the entries of `menu` above the ones the system adds (a list of the
/// windows, Quit); `None` takes them away. Only macOS has a Dock menu the program fills.
pub(crate) fn set_menu(menu: Option<&Menu>, app: &str) {
    imp::set_menu(menu, app);
}

/// Puts `label` on the application's Dock icon; `None` takes it off.
pub(crate) fn set_badge(label: Option<&str>) {
    imp::set_badge(label);
}

/// Changes the running application's icon where the system exposes one.
pub(crate) fn set_app_icon(icon: Option<&weft_gfx::RgbaImage>) {
    #[cfg(target_os = "macos")]
    {
        use objc2::ClassType;
        use objc2_app_kit::{NSApplication, NSImage};
        use objc2_foundation::{MainThreadMarker, NSData};
        if let Some(mtm) = MainThreadMarker::new() {
            let image = icon.and_then(|icon| {
                let png = weft_gfx::encode_png(icon);
                let data = NSData::with_bytes(&png);
                NSImage::initWithData(NSImage::alloc(), &data)
            });
            // SAFETY: this is called on the main thread.
            unsafe {
                NSApplication::sharedApplication(mtm).setApplicationIconImage(image.as_deref());
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = icon;
}

/// The application's item in the status bar.
pub(crate) struct StatusItem {
    inner: imp::Item,
}

impl StatusItem {
    /// A status item showing `tray`; `None` when the system cannot make one.
    pub(crate) fn new(tray: &Tray, app: &str) -> Option<StatusItem> {
        let mut item = StatusItem {
            inner: imp::Item::new()?,
        };
        item.update(tray, app);
        Some(item)
    }

    /// Shows `tray` instead of what it showed.
    pub(crate) fn update(&mut self, tray: &Tray, app: &str) {
        self.inner.update(tray, app);
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::RefCell;

    use objc2::ClassType;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Sel};
    use objc2::sel;
    use objc2_app_kit::{NSApplication, NSImage, NSMenu, NSStatusBar, NSStatusItem};
    use objc2_foundation::{MainThreadMarker, NSData, NSSize, NSString};

    use crate::delegate::{self, Method};
    use crate::menu::{Menu, Tray, menu_for};

    thread_local! {
        /// The Dock menu as the app last described it, and the app's name for its standard items.
        static DOCK: RefCell<Option<(String, Menu)>> = const { RefCell::new(None) };
    }

    /// `applicationDockMenu:`: the system asks for the menu each time the Dock icon is opened.
    extern "C" fn dock_menu(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> *mut NSMenu {
        let Some(mtm) = MainThreadMarker::new() else {
            return std::ptr::null_mut();
        };
        let Some((app, menu)) = DOCK.with(|d| d.borrow().clone()) else {
            return std::ptr::null_mut();
        };
        Retained::autorelease_return(menu_for(mtm, &app, &menu))
    }

    pub(super) fn set_menu(menu: Option<&Menu>, app: &str) {
        DOCK.with(|d| *d.borrow_mut() = menu.map(|m| (app.to_string(), m.clone())));
        if menu.is_none() {
            return;
        }
        // SAFETY: the function has the arguments and result of the selector.
        let imp: unsafe extern "C" fn() = unsafe {
            std::mem::transmute(
                dock_menu as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject) -> *mut NSMenu,
            )
        };
        delegate::add(&[Method {
            sel: sel!(applicationDockMenu:),
            types: "@@:@",
            imp,
        }]);
    }

    /// How high the icon is drawn in the bar, in points.
    const ICON_HEIGHT: f64 = 18.0;

    /// `NSVariableStatusItemLength`: as wide as what it shows.
    const VARIABLE_LENGTH: f64 = -1.0;

    pub(super) fn set_badge(label: Option<&str>) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let label = label.map(NSString::from_str);
        // SAFETY: a plain setter of the application's Dock tile, on the main thread.
        unsafe {
            NSApplication::sharedApplication(mtm)
                .dockTile()
                .setBadgeLabel(label.as_deref());
        }
    }

    pub(super) struct Item {
        mtm: MainThreadMarker,
        item: Retained<NSStatusItem>,
    }

    impl Item {
        pub(super) fn new() -> Option<Item> {
            let mtm = MainThreadMarker::new()?;
            // SAFETY: the system's status bar makes an item and holds it until it is removed.
            let item =
                unsafe { NSStatusBar::systemStatusBar().statusItemWithLength(VARIABLE_LENGTH) };
            Some(Item { mtm, item })
        }

        pub(super) fn update(&mut self, tray: &Tray, app: &str) {
            let mtm = self.mtm;
            // SAFETY: plain setters of the item and its button, on the main thread.
            unsafe {
                let menu = menu_for(mtm, app, &tray.menu);
                self.item.setMenu(Some(&menu));
                let Some(button) = self.item.button(mtm) else {
                    return;
                };
                let title = tray.title.as_deref().map(NSString::from_str);
                button.setTitle(title.as_deref().unwrap_or(&NSString::new()));
                button.setImage(tray.icon.as_deref().and_then(template_image).as_deref());
                let tip = tray.tooltip.as_deref().map(NSString::from_str);
                button.setToolTip(tip.as_deref());
            }
        }
    }

    impl Drop for Item {
        fn drop(&mut self) {
            // SAFETY: the item was made by this status bar.
            unsafe { NSStatusBar::systemStatusBar().removeStatusItem(&self.item) };
        }
    }

    /// The PNG as an image the system colours for the menu bar, `ICON_HEIGHT` high.
    fn template_image(png: &[u8]) -> Option<Retained<NSImage>> {
        let data = NSData::with_bytes(png);
        // SAFETY: plain construction and setters of an image from data.
        unsafe {
            let image = NSImage::initWithData(NSImage::alloc(), &data)?;
            let size = image.size();
            if size.height > 0.0 {
                let scale = ICON_HEIGHT / size.height;
                image.setSize(NSSize::new(size.width * scale, ICON_HEIGHT));
            }
            image.setTemplate(true);
            Some(image)
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::menu::{Menu, Tray};

    pub(super) fn set_menu(_: Option<&Menu>, _: &str) {}

    pub(super) fn set_badge(_: Option<&str>) {}

    pub(super) struct Item;

    impl Item {
        pub(super) fn new() -> Option<Item> {
            None
        }

        pub(super) fn update(&mut self, _: &Tray, _: &str) {}
    }
}
