//! New code in a running application: with the feature `hot-reload`, a debug build that `dx serve
//! --hot-patch` started takes the functions of the application's own crate as they are saved, and
//! its windows are drawn with them. The state stays. Without the feature nothing of this is built.

#[cfg(all(feature = "hot-reload", not(target_family = "wasm")))]
mod patched {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Once};

    use dioxus_devtools::subsecond::{self, HotFn};

    use crate::Cx;
    use crate::el::El;
    use crate::proxy::Shared;

    /// How many times new code came.
    static PATCHES: AtomicU64 = AtomicU64::new(0);

    /// Listens to the tool that started the application, if one did.
    pub(crate) fn connect() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            subsecond::register_handler(Arc::new(|| {
                PATCHES.fetch_add(1, Ordering::SeqCst);
            }));
            dioxus_devtools::connect_subsecond();
        });
    }

    /// The view of the window `shared` belongs to runs again when new code comes.
    pub(crate) fn follow(shared: &Arc<Shared>) {
        let window = Arc::clone(shared);
        subsecond::register_handler(Arc::new(move || window.send(Box::new(|_, _| {}))));
    }

    /// Runs the newest `view`.
    pub(crate) fn view<S>(view: fn(&S, &Cx) -> El<S>, state: &S, cx: &Cx) -> El<S> {
        HotFn::current(view).call((state, cx))
    }

    /// The version of a `memo`: the one it was given, and another after new code came.
    pub(crate) fn version(version: u64) -> u64 {
        // Spread over the bits, so that a patch is not taken for the next version.
        version
            ^ PATCHES
                .load(Ordering::SeqCst)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
    }
}

#[cfg(all(feature = "hot-reload", not(target_family = "wasm")))]
pub(crate) use patched::{connect, follow, version, view};

#[cfg(not(all(feature = "hot-reload", not(target_family = "wasm"))))]
mod plain {
    use std::sync::Arc;

    use crate::Cx;
    use crate::el::El;
    use crate::proxy::Shared;

    #[inline(always)]
    pub(crate) fn connect() {}

    #[inline(always)]
    pub(crate) fn follow(_: &Arc<Shared>) {}

    #[inline(always)]
    pub(crate) fn view<S>(view: fn(&S, &Cx) -> El<S>, state: &S, cx: &Cx) -> El<S> {
        view(state, cx)
    }

    #[inline(always)]
    pub(crate) fn version(version: u64) -> u64 {
        version
    }
}

#[cfg(not(all(feature = "hot-reload", not(target_family = "wasm"))))]
pub(crate) use plain::{connect, follow, version, view};
