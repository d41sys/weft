//! A way in for other threads: a closure sent from any thread is run on the main thread, with
//! the state, at the next turn of the runtime, and the window is woken to take it.

use std::marker::PhantomData;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use weft_platform::Waker;

use crate::act::Act;
use crate::el::{AnyState, downcast_mut};
use crate::files::FileChoice;

/// What was sent: it runs with the state and the window, like a handler.
pub(crate) type Job = Box<dyn FnOnce(&mut AnyState, &mut Act) + Send>;

/// The answers of file panels, which come from the system's callback on any thread. Apart from
/// `Shared` so that a panel's callback holds no state type.
pub(crate) struct Choices {
    queue: Mutex<Vec<FileChoice>>,
    waker: Mutex<Option<Waker>>,
}

impl Choices {
    pub(crate) fn new() -> Choices {
        Choices {
            queue: Mutex::new(Vec::new()),
            waker: Mutex::new(None),
        }
    }

    pub(crate) fn pending(&self) -> bool {
        !lock(&self.queue).is_empty()
    }

    /// Takes the answers that wait, in the order they came.
    pub(crate) fn take(&self) -> Vec<FileChoice> {
        std::mem::take(&mut *lock(&self.queue))
    }

    /// Queues an answer and wakes the window.
    pub(crate) fn send(&self, choice: FileChoice) {
        lock(&self.queue).push(choice);
        let waker = lock(&self.waker).clone();
        if let Some(wake) = waker {
            wake();
        }
    }

    pub(crate) fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(Waker::clone(&waker));
        if self.pending() {
            waker();
        }
    }
}

/// What the runtime and its proxies share.
pub(crate) struct Shared {
    queue: Mutex<Vec<Job>>,
    /// Wakes the window's event loop; none until there is a window.
    waker: Mutex<Option<Waker>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A closure that panicked on another thread left nothing half done in a queue.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    pub(crate) fn new() -> Shared {
        Shared {
            queue: Mutex::new(Vec::new()),
            waker: Mutex::new(None),
        }
    }

    /// Queues `job` and wakes the window for the first that waits.
    pub(crate) fn send(&self, job: Job) {
        let first = {
            let mut queue = lock(&self.queue);
            let first = queue.is_empty();
            queue.push(job);
            first
        };
        // One wake covers what is sent before the turn that takes it.
        if first {
            let waker = lock(&self.waker).clone();
            if let Some(wake) = waker {
                wake();
            }
        }
    }

    /// Whether something waits to run.
    pub(crate) fn pending(&self) -> bool {
        !lock(&self.queue).is_empty()
    }

    /// Takes everything that waits, in the order it was sent.
    pub(crate) fn take(&self) -> Vec<Job> {
        std::mem::take(&mut *lock(&self.queue))
    }

    /// Makes `waker` what is called when something is sent to an empty queue, and calls it
    /// now if something is already there.
    pub(crate) fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(Waker::clone(&waker));
        if self.pending() {
            waker();
        }
    }
}

/// A handle that any thread can hold and send updates through: `Send`, `Clone` and `Sync`
/// whatever the state is. Get one from `Runtime::proxy`.
///
/// ```
/// use weft_core::{Cx, El, Runtime, col, text};
///
/// struct Log(Vec<u32>);
///
/// fn view(s: &Log, _: &Cx) -> El<Log> {
///     col().child(text(format!("{} lines", s.0.len())))
/// }
///
/// let mut rt = Runtime::new(Log(Vec::new()), view, (200.0, 100.0), 1.0, false);
/// let proxy = rt.proxy();
/// std::thread::spawn(move || {
///     for i in 0..3 {
///         proxy.send(move |s: &mut Log, _| s.0.push(i));
///     }
/// })
/// .join()
/// .unwrap();
/// rt.frame();
/// assert_eq!(rt.state().0, [0, 1, 2]);
/// ```
pub struct Proxy<S> {
    shared: Arc<Shared>,
    _state: PhantomData<fn(&mut S)>,
}

impl<S> Clone for Proxy<S> {
    fn clone(&self) -> Self {
        Proxy {
            shared: Arc::clone(&self.shared),
            _state: PhantomData,
        }
    }
}

impl<S> Proxy<S> {
    pub(crate) fn new(shared: Arc<Shared>) -> Proxy<S> {
        Proxy {
            shared,
            _state: PhantomData,
        }
    }
}

impl<S: 'static> Proxy<S> {
    /// Queues `f` to run on the main thread with the state and an `Act`, as a handler does,
    /// and wakes the window. Closures run in the order they were sent, all that came in
    /// since the last turn before the view runs again; nothing is polled, and a runtime that
    /// is sent nothing does no work.
    pub fn send(&self, f: impl FnOnce(&mut S, &mut Act) + Send + 'static) {
        self.shared
            .send(Box::new(move |s, a| f(downcast_mut::<S>(s), a)));
    }
}
