//! The application and the system around its windows, in the runtime: notifications and their
//! answers, links and files handed to the application, secrets, power, how it starts and ends, and
//! what the window is as the system says.
//!
//! Without a host (a test, a script) none of it reaches the system. Notifications are kept to be
//! looked at and clicked (`posted_notifications`, `click_notification`), secrets are kept in
//! memory, and what a handler asked of the window is kept to be read: the same handlers run, with
//! the same answers coming through the same queue.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::app::AppRequest;
use super::{Runtime, RuntimeCore};
use crate::act::Act;
use crate::el::{AnyState, downcast_mut};
use crate::shell::{
    CredentialAnswer, CredentialCall, CredentialKind, Event, Events, Inset, Notification,
    NotificationEvent, NotificationPermission, NotificationResponse, OpenTarget, Power, QuitReason,
    WindowInfo, WindowRequest,
};
use weft_platform::credentials::{self, CredentialError, Secret};

type OpenHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &OpenTarget)>;
type AddressHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &str)>;
type CloseHandler = Rc<dyn Fn(&mut AnyState, &mut Act) -> bool>;
type QuitHandler = Rc<dyn Fn(&mut AnyState, &mut Act, QuitReason) -> bool>;
type PowerHandler = Rc<dyn Fn(&mut AnyState, &mut Act, Power)>;
type ClickHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &str)>;
type EventHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &NotificationEvent)>;
type PermissionHandler = Rc<dyn Fn(&mut AnyState, &mut Act, NotificationPermission)>;
type CredentialHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &CredentialAnswer)>;
type WindowHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &WindowInfo)>;

/// What the runtime keeps of the application's dealings with the system.
pub(crate) struct Shell {
    /// Where the system's answers wait.
    pub events: Arc<Events>,
    /// Notifications, secrets, links and the login item go to the system.
    pub system: bool,
    /// What a window opened later takes from the system has been set (`join_system`).
    pub joined: bool,
    on_open: Option<OpenHandler>,
    on_address: Option<AddressHandler>,
    on_close_request: Option<CloseHandler>,
    on_back: Option<CloseHandler>,
    on_forward: Option<CloseHandler>,
    on_quit: Option<QuitHandler>,
    pub on_power: Option<PowerHandler>,
    on_notification: Option<ClickHandler>,
    on_notification_event: Option<EventHandler>,
    on_permission: Option<PermissionHandler>,
    on_credential: Option<CredentialHandler>,
    on_window: Option<WindowHandler>,
    /// The name the system knows the application by, and whether a second launch is handed to the
    /// first.
    pub app_id: Option<String>,
    pub single: bool,
    /// The schemes the application claimed: a link of one in the arguments is a link to open.
    pub schemes: Vec<String>,
    /// Without a system: what the app made the address name last.
    address: Option<String>,
    /// Without a system: the notifications shown and not yet answered, oldest first, and what the
    /// person has allowed.
    posted: Vec<Notification>,
    permission: NotificationPermission,
    /// Without a system: the secrets, and whether the store is locked.
    store: HashMap<(String, String), Secret>,
    locked: bool,
    /// Without a system: whether the application starts at login.
    login: bool,
    /// What the system said the window is; what the options say until it does.
    info: Option<WindowInfo>,
    requests: Vec<WindowRequest>,
    /// The window was closed.
    closed: bool,
    /// The system draws materials under the boxes that are one, and whether the person asked for
    /// less transparency.
    pub materials: bool,
    pub transparency_reduced: bool,
}

impl Shell {
    pub(crate) fn new() -> Shell {
        Shell {
            events: Arc::new(Events::new()),
            system: false,
            joined: false,
            on_open: None,
            on_address: None,
            on_close_request: None,
            on_back: None,
            on_forward: None,
            on_quit: None,
            on_power: None,
            on_notification: None,
            on_notification_event: None,
            on_permission: None,
            on_credential: None,
            on_window: None,
            app_id: None,
            single: false,
            schemes: Vec::new(),
            address: None,
            posted: Vec::new(),
            permission: NotificationPermission::Granted,
            store: HashMap::new(),
            locked: false,
            login: false,
            info: None,
            requests: Vec::new(),
            closed: false,
            materials: false,
            transparency_reduced: false,
        }
    }
}

impl<S: 'static> Runtime<S> {
    // ---- What the app hears ----

    /// Sets what is done with each link and file the system hands the application: a link of a
    /// scheme it claimed (`claim_scheme`) or a file it was asked to open ("Open With", a double
    /// click, the arguments of a launch). It runs also for the launch that started the
    /// application, once its window is open, and for a second launch that was handed to this
    /// copy (`single_instance`).
    pub fn on_open(&mut self, handler: impl Fn(&mut S, &mut Act, &OpenTarget) + 'static) {
        self.core.shell.on_open = Some(Rc::new(move |s, a, t| handler(downcast_mut::<S>(s), a, t)));
    }

    /// Sets what is done when the page's address in a browser names another place: the handler is
    /// told the name after the `#`, percent-encoded, empty for none. It runs for the browser's
    /// Back and Forward, for an address typed or a link followed, and for `Act::show_address`,
    /// whose place is shown already. The address the page was opened with is
    /// [`page_address`](crate::page_address).
    pub fn on_address(&mut self, handler: impl Fn(&mut S, &mut Act, &str) + 'static) {
        self.core.shell.on_address = Some(Rc::new(move |s, a, name| {
            handler(downcast_mut::<S>(s), a, name)
        }));
    }

    /// Sets what decides whether this window may be closed when the person asks (the close
    /// button, Close Window): the handler returns `true` to let it close and `false` to keep it
    /// open, after asking the person if it likes. A window the app closes itself (`Act::close`)
    /// is not asked.
    pub fn on_close_request(&mut self, handler: impl Fn(&mut S, &mut Act) -> bool + 'static) {
        self.core.shell.on_close_request =
            Some(Rc::new(move |s, a| handler(downcast_mut::<S>(s), a)));
    }

    /// Sets what the back button of a phone (Android's button or gesture) does when no menu or
    /// dialog was open for it to close: the handler goes back a screen and returns `true`, or
    /// returns `false` with nothing to go back to, and the system moves the app to the
    /// background. A mouse's back button (the side button) does the same on a desktop and on a
    /// page; with nothing to go back to the press is left alone.
    pub fn on_back(&mut self, handler: impl Fn(&mut S, &mut Act) -> bool + 'static) {
        self.core.shell.on_back = Some(Rc::new(move |s, a| handler(downcast_mut::<S>(s), a)));
    }

    /// Sets what a mouse's forward button (the side button toward the fingers) does: the handler
    /// goes forward a screen and returns `true`, or returns `false` with nowhere to go. Phones
    /// have no such button.
    pub fn on_forward(&mut self, handler: impl Fn(&mut S, &mut Act) -> bool + 'static) {
        self.core.shell.on_forward = Some(Rc::new(move |s, a| handler(downcast_mut::<S>(s), a)));
    }

    /// Sets what decides whether the application may quit, and is told why: the person quit
    /// (`QuitReason::User`), or the system is logging out or shutting down. The handler returns
    /// `true` to let it end and `false` to keep it running. Only the first window's runtime is
    /// asked. A system that is shutting down may end the application whatever the answer is.
    pub fn on_quit(&mut self, handler: impl Fn(&mut S, &mut Act, QuitReason) -> bool + 'static) {
        self.core.shell.on_quit = Some(Rc::new(move |s, a, r| handler(downcast_mut::<S>(s), a, r)));
    }

    /// Sets what is done when the machine goes to sleep and when it wakes. A page has neither.
    pub fn on_power(&mut self, handler: impl Fn(&mut S, &mut Act, Power) + 'static) {
        self.core.shell.on_power =
            Some(Rc::new(move |s, a, p| handler(downcast_mut::<S>(s), a, p)));
    }

    /// Sets what is done when the person clicks a notification of the app: the handler is told
    /// the id the app gave it. It runs on the thread that runs the view, as a `Proxy`'s closure
    /// does, also when the click is what started the application.
    pub fn on_notification(&mut self, handler: impl Fn(&mut S, &mut Act, &str) + 'static) {
        self.core.shell.on_notification = Some(Rc::new(move |s, a, id| {
            handler(downcast_mut::<S>(s), a, id)
        }));
    }

    /// Like `on_notification`, for every response: a click, a button, the text sent from the
    /// notification's field, a dismissal, with the notification's payload.
    pub fn on_notification_event(
        &mut self,
        handler: impl Fn(&mut S, &mut Act, &NotificationEvent) + 'static,
    ) {
        self.core.shell.on_notification_event = Some(Rc::new(move |s, a, ev| {
            handler(downcast_mut::<S>(s), a, ev)
        }));
    }

    /// Sets where the answer of `Act::notification_permission` and
    /// `Act::request_notification_permission` goes.
    pub fn on_notification_permission(
        &mut self,
        handler: impl Fn(&mut S, &mut Act, NotificationPermission) + 'static,
    ) {
        self.core.shell.on_permission =
            Some(Rc::new(move |s, a, p| handler(downcast_mut::<S>(s), a, p)));
    }

    /// Sets where the answers of the credential store go (`Act::credential_set`, `credential_get`,
    /// `credential_delete`). The secret in an answer is wiped when the handler returns.
    pub fn on_credential(
        &mut self,
        handler: impl Fn(&mut S, &mut Act, &CredentialAnswer) + 'static,
    ) {
        self.core.shell.on_credential =
            Some(Rc::new(move |s, a, c| handler(downcast_mut::<S>(s), a, c)));
    }

    /// Sets what is done when the window is full screen, zoomed, minimised, moved or resized, or
    /// gains or loses the keys, with what it is now.
    pub fn on_window_state(&mut self, handler: impl Fn(&mut S, &mut Act, &WindowInfo) + 'static) {
        self.core.shell.on_window = Some(Rc::new(move |s, a, info| {
            handler(downcast_mut::<S>(s), a, info)
        }));
    }
}

impl RuntimeCore {
    /// The forward button of a mouse was used: the handler of `on_forward` decides. True when
    /// it took it.
    pub fn forward_pressed(&mut self) -> bool {
        match self.shell.on_forward.clone() {
            Some(handler) => self.act(|s, a| handler(s, a)),
            None => false,
        }
    }

    /// The back button was used: the overlay on top is dismissed, else the handler of `on_back`
    /// decides. True when something took it.
    pub fn back_pressed(&mut self) -> bool {
        if self.dnd_cancel() || self.dismiss_top() {
            return true;
        }
        match self.shell.on_back.clone() {
            Some(handler) => self.act(|s, a| handler(s, a)),
            None => false,
        }
    }

    // ---- How the application starts and stays ----

    /// The name the system knows the application by, such as `com.example.notes`: letters,
    /// digits, `.`, `-` and `_`. The single instance, the entry that starts it at login and the
    /// notifications of the desktops of Linux are under it.
    pub fn set_app_id(&mut self, id: impl Into<String>) {
        let id = id.into();
        weft_platform::set_app_id(id.clone());
        self.shell.app_id = Some(id);
    }

    /// A second launch of the application hands its arguments to the first, which comes forward
    /// (`on_open` hears the arguments that are links and files), and ends. Needs `set_app_id`.
    /// Takes effect when the window opens (`run`, `run_with`). Where the system has no way (a
    /// page), the application runs as it is.
    pub fn single_instance(&mut self) {
        self.shell.single = true;
    }

    /// Makes the application the one the system opens links of `scheme` with (`notes:` for
    /// `notes:new`): a Linux desktop gets a desktop entry, and macOS needs the scheme in the
    /// application's `Info.plist`, which a program cannot add to itself (`Err` says when the
    /// bundle's has not got it). A link of the scheme in the arguments of a launch is a link for
    /// `on_open`, also when the system could not be told (`Err`).
    pub fn claim_scheme(&mut self, scheme: &str) -> Result<(), String> {
        self.claim_scheme_with(scheme, weft_platform::launch::claim_scheme)
    }

    fn claim_scheme_with(
        &mut self,
        scheme: &str,
        register: impl FnOnce(&str, &str, &std::path::Path) -> Result<(), String>,
    ) -> Result<(), String> {
        let scheme = normalize_scheme(scheme)?;
        if !self.shell.schemes.contains(&scheme) {
            self.shell.schemes.push(scheme.clone());
        }
        if self.shell.system {
            let id = self.shell.app_id.clone().ok_or("set_app_id comes first")?;
            let exe =
                std::env::current_exe().map_err(|e| format!("cannot find the program: {e}"))?;
            register(&id, &scheme, &exe)?;
        }
        Ok(())
    }

    /// Whether the application starts when the person signs in. Without a system it is what
    /// `Act::set_launch_at_login` last said.
    pub fn launch_at_login(&self) -> bool {
        match (&self.shell.app_id, self.shell.system) {
            (Some(id), true) => weft_platform::login::launch_at_login(id),
            _ => self.shell.login,
        }
    }

    /// Whether the application's own dealings with the system go to it: notifications, secrets,
    /// links and files handed to it, the login item. `run` and `run_with` do it; a test or a script
    /// does not, and keeps them in memory (`posted_notifications`, `click_notification`,
    /// `Runtime::open_targets`).
    pub fn use_system_shell(&mut self) {
        self.shell.system = true;
        self.use_system_media();
        let events = Arc::clone(&self.shell.events);
        weft_platform::launch::on_open(move |targets| events.send(Event::Open(targets)));
        let events = Arc::clone(&self.shell.events);
        weft_platform::notify::on_response(move |e| events.send(Event::Notification(e)));
    }

    /// Does what a launch does before the window opens: listens for sleep and wake when a handler
    /// wants them, hands this launch to a running copy when it is a second one (then `false`:
    /// the application is to end), and makes what the arguments say a link or a file to open.
    pub(crate) fn start_shell(&mut self, args: &[String]) -> bool {
        self.start_shell_with(args, weft_platform::launch::handoff_args)
    }

    /// `start_shell`, with `handoff` making what a second copy hands over from its arguments.
    /// When the running copy does not take it, this copy runs and opens what was caught.
    fn start_shell_with(
        &mut self,
        args: &[String],
        handoff: impl FnOnce(&[String]) -> Vec<String>,
    ) -> bool {
        if self.shell.on_power.is_some() {
            let events = Arc::clone(&self.shell.events);
            weft_platform::power::on_power(move |p| events.send(Event::Power(p)));
        }
        if self.shell.on_address.is_some() {
            let events = Arc::clone(&self.shell.events);
            weft_platform::address::on_change(move |name| events.send(Event::Address(name)));
        }
        let mut caught = None;
        // A window that plays its own keys is a run of its own beside a copy that is open.
        let driven = weft_base::dev::var_os("WEFT_SELF_DRIVE").is_some();
        if self.shell.single && !driven {
            match self.shell.app_id.clone() {
                None => eprintln!("weft: single_instance needs set_app_id; running as it is"),
                Some(id) => match weft_platform::instance::acquire(&id, || {
                    caught.insert(handoff(args)).clone()
                }) {
                    Ok(weft_platform::instance::Instance::Handed) => return false,
                    Ok(weft_platform::instance::Instance::First(primary)) => {
                        let events = Arc::clone(&self.shell.events);
                        let schemes = self.shell.schemes.clone();
                        primary.listen(move |args| {
                            let targets = weft_platform::launch::targets_from_args(&args, &schemes);
                            if !targets.is_empty() {
                                events.send(Event::Open(targets));
                            }
                            events.send(Event::Raise);
                        });
                    }
                    Err(e) => eprintln!("weft: no single instance: {e}"),
                },
            }
        }
        let args = caught.as_deref().unwrap_or(args);
        let targets = weft_platform::launch::targets_from_args(args, &self.shell.schemes);
        if !targets.is_empty() {
            self.shell.events.send(Event::Open(targets));
        }
        true
    }

    /// Hands the application links and files, as the system does: for a test or a script, which
    /// cannot open a file with it.
    pub fn open_targets(&mut self, targets: Vec<OpenTarget>) {
        self.shell.events.send(Event::Open(targets));
    }

    /// Does what a browser does when the page's address comes to name `name`: for a test or a
    /// script.
    pub fn open_address(&mut self, name: impl Into<String>) {
        self.shell.events.send(Event::Address(name.into()));
    }

    /// What `Act::show_address` last made the address name, when there is no system.
    pub fn shown_address(&self) -> Option<&str> {
        self.shell.address.as_deref()
    }

    pub(super) fn show_address(&mut self, name: String) {
        if self.shell.system {
            weft_platform::address::show(&name);
        } else {
            self.shell.address = Some(name);
        }
    }

    pub(super) fn travel(&mut self, by: i32) {
        if self.shell.system {
            weft_platform::address::travel(by);
        }
    }

    /// Does what the system does when the machine goes to sleep or wakes: for a test or a script.
    pub fn send_power(&mut self, power: Power) {
        self.shell.events.send(Event::Power(power));
    }

    // ---- Closing and quitting ----

    /// Whether the window was closed (by the person, or a handler's `Act::close`) in a runtime
    /// with no host.
    pub fn window_closed(&self) -> bool {
        self.shell.closed
    }

    /// The room the window's own buttons take over a content that runs under the title bar, as a
    /// view sees it (`Cx::titlebar_inset`).
    pub fn inset(&self) -> Inset {
        self.titlebar_inset()
    }

    /// The person asks to close this window, as the close button does: the handler of
    /// `on_close_request` may keep it open. True when it is closed (or, with no host, when it
    /// would be).
    pub fn close_by_person(&mut self) -> bool {
        if !self.request_close() {
            return false;
        }
        self.close_asked(None);
        true
    }

    pub(crate) fn shell_closed(&mut self) {
        self.shell.closed = true;
    }

    /// What the host asks before it closes the window for the person.
    pub(crate) fn request_close(&mut self) -> bool {
        match self.shell.on_close_request.clone() {
            Some(handler) => self.act(|s, a| handler(s, a)),
            None => true,
        }
    }

    /// What the host asks before it quits for `reason`: true when the application may end.
    pub(crate) fn request_quit(&mut self, reason: QuitReason) -> bool {
        match self.shell.on_quit.clone() {
            Some(handler) => self.act(|s, a| handler(s, a, reason)),
            None => true,
        }
    }

    /// The system asks the application to quit for `reason` (the person logging out, say): it is
    /// asked as the host would, and ends when `on_quit` lets it, which is kept for a runtime with
    /// no host (`take_app_requests`). For a test or a script.
    pub fn quit_for(&mut self, reason: QuitReason) -> bool {
        let allowed = self.request_quit(reason);
        if allowed {
            self.app.asked.push(AppRequest::Quit);
        }
        allowed
    }

    // ---- Notifications ----

    /// The notifications this runtime posted that are still shown, oldest first, when it does
    /// not use the system's (`use_system_shell`).
    pub fn posted_notifications(&self) -> &[Notification] {
        &self.shell.posted
    }

    /// What the person has allowed, as a runtime with no system answers it. It starts as
    /// `Granted`.
    pub fn set_notification_permission(&mut self, permission: NotificationPermission) {
        self.shell.permission = permission;
    }

    /// Clicks the notification the app called `id`, as the person does: it goes from the screen
    /// and `on_notification` hears it. False when none is shown under that id.
    pub fn click_notification(&mut self, id: &str) -> bool {
        self.respond_notification(id, NotificationResponse::Click)
    }

    /// Answers the notification `id` as the person does (a button, a reply, a dismissal). A
    /// dismissal and a click take it from the screen. False when none is shown under that id.
    pub fn respond_notification(&mut self, id: &str, response: NotificationResponse) -> bool {
        let Some(at) = self.shell.posted.iter().position(|n| n.id == id) else {
            return false;
        };
        let keep = matches!(
            response,
            NotificationResponse::Button(_) | NotificationResponse::Reply(_)
        );
        let n = if keep {
            self.shell.posted[at].clone()
        } else {
            self.shell.posted.remove(at)
        };
        self.shell
            .events
            .send(Event::Notification(NotificationEvent {
                id: n.id,
                payload: n.payload,
                response,
            }));
        true
    }

    fn post_notification(&mut self, n: Notification) {
        if self.shell.system {
            // The system drops it when the person refused; the Dock badge is another thing.
            weft_platform::notify::post(n, |result| {
                if let Err(e) = result {
                    eprintln!("weft: notification not shown: {e}");
                }
            });
            return;
        }
        if self.shell.permission != NotificationPermission::Granted {
            return;
        }
        self.shell.posted.retain(|p| p.id != n.id);
        self.shell.posted.push(n);
    }

    fn ask_permission(&mut self, request: bool) {
        let events = Arc::clone(&self.shell.events);
        if self.shell.system {
            let done = move |p| events.send(Event::Permission(p));
            if request {
                weft_platform::notify::request_permission(done);
            } else {
                weft_platform::notify::permission(done);
            }
            return;
        }
        if request && self.shell.permission == NotificationPermission::Undetermined {
            self.shell.permission = NotificationPermission::Granted;
        }
        events.send(Event::Permission(self.shell.permission));
    }

    pub(crate) fn notify_asked(&mut self, n: Notification) {
        self.post_notification(n);
    }

    pub(crate) fn permission_asked(&mut self, request: bool) {
        self.ask_permission(request);
    }

    // ---- Secrets ----

    /// Whether the store of a runtime with no system is locked: every call ends with
    /// `CredentialError::Locked`, as a locked keychain does when it may not ask.
    pub fn lock_credentials(&mut self, locked: bool) {
        self.shell.locked = locked;
    }

    /// The secret a runtime with no system holds under `service` and `account`.
    pub fn stored_credential(&self, service: &str, account: &str) -> Option<&str> {
        self.shell
            .store
            .get(&(service.to_string(), account.to_string()))
            .map(Secret::expose)
    }

    pub(crate) fn credential_asked(&mut self, call: CredentialCall) {
        let events = Arc::clone(&self.shell.events);
        if self.shell.system {
            let spawned = std::thread::Builder::new()
                .name("weft-credentials".into())
                .spawn({
                    let events = Arc::clone(&events);
                    let call = call.clone();
                    move || events.send(Event::Credential(perform(call)))
                });
            if spawned.is_err() {
                events.send(Event::Credential(answer(
                    &call,
                    Err(CredentialError::Failed("no thread for the call".into())),
                )));
            }
            return;
        }
        let result = self.in_memory(&call);
        events.send(Event::Credential(answer(&call, result)));
    }

    fn in_memory(&mut self, call: &CredentialCall) -> Result<Option<Secret>, CredentialError> {
        if self.shell.locked {
            return Err(CredentialError::Locked);
        }
        let key = (call.service.clone(), call.account.clone());
        match call.kind {
            CredentialKind::Set => {
                let secret = call.secret.clone().unwrap_or_default();
                // The old secret is wiped as it is dropped.
                self.shell.store.insert(key, secret);
                Ok(None)
            }
            CredentialKind::Get => self
                .shell
                .store
                .get(&key)
                .cloned()
                .map(Some)
                .ok_or(CredentialError::NotFound),
            CredentialKind::Delete => self
                .shell
                .store
                .remove(&key)
                .map(|_| None)
                .ok_or(CredentialError::NotFound),
        }
    }

    // ---- Login ----

    pub(crate) fn login_asked(&mut self, enabled: bool) {
        match (&self.shell.app_id, self.shell.system) {
            (Some(id), true) => {
                if let Err(e) = weft_platform::login::set_launch_at_login(id, enabled) {
                    eprintln!("weft: launch at login: {e}");
                }
            }
            (None, true) => eprintln!("weft: launch at login needs set_app_id"),
            _ => self.shell.login = enabled,
        }
    }

    // ---- The window ----

    /// What a handler asked of the window in a runtime with no host to do it, oldest first.
    pub fn take_window_requests(&mut self) -> Vec<WindowRequest> {
        std::mem::take(&mut self.shell.requests)
    }

    pub(crate) fn window_asked(&mut self, request: WindowRequest) {
        let id = self.window_id;
        let Some(host) = &self.children.host else {
            // What the window would become, so that a view that reads it follows.
            let mut info = WindowInfo {
                inset: self.titlebar_inset(),
                ..self.window_info().clone()
            };
            match request {
                WindowRequest::ToggleZoom => info.zoomed = !info.zoomed,
                WindowRequest::FullScreen(on) => info.fullscreen = on,
                WindowRequest::Minimise => info.minimised = true,
                WindowRequest::Center => {}
            }
            self.shell.requests.push(request);
            self.set_window_info(info);
            return;
        };
        match request {
            WindowRequest::Minimise => host.minimise(id),
            WindowRequest::ToggleZoom => host.toggle_zoom(id),
            WindowRequest::FullScreen(on) => host.set_full_screen(id, on),
            WindowRequest::Center => host.center(id),
        }
    }

    /// What the window is: as the system last said, or, before it has, what the options say.
    pub fn window_info(&self) -> &WindowInfo {
        static NONE: std::sync::LazyLock<WindowInfo> =
            std::sync::LazyLock::new(WindowInfo::default);
        self.shell.info.as_ref().unwrap_or(&NONE)
    }

    /// The room the window's own buttons take over a content that runs under the title bar
    /// (`WindowOptions::full_size_content`): the system's, once it has said, and the usual of a
    /// title bar of macOS until then. None for a window that does not run under it.
    pub(crate) fn titlebar_inset(&self) -> Inset {
        match &self.shell.info {
            Some(info) => info.inset,
            None if self.app.options.title_bar.is_full_size() => {
                let mut inset = crate::shell::DEFAULT_INSET;
                if let Some((x, y)) = self.app.options.traffic_lights
                    && x.is_finite()
                    && y.is_finite()
                {
                    inset.leading = (inset.leading + (x - 7.0)).max(0.0);
                    inset.height = (inset.height + (y - 6.0)).max(0.0);
                }
                inset
            }
            None => Inset::default(),
        }
    }

    /// The host says what the window is.
    pub(crate) fn set_window_info(&mut self, info: WindowInfo) {
        if self.shell.info.as_ref() == Some(&info) {
            return;
        }
        self.shell.info = Some(info.clone());
        self.view_stale |= self.view_reads & crate::cx::READ_WINDOW != 0;
        self.list = None;
        if let Some(handler) = self.shell.on_window.clone() {
            self.act(|s, a| handler(s, a, &info));
        }
    }

    /// The host says whether the system draws materials, and whether the person asked for less
    /// transparency.
    pub(crate) fn set_materials(&mut self, available: bool, reduced: bool) {
        let changed =
            (self.shell.materials, self.shell.transparency_reduced) != (available, reduced);
        self.shell.materials = available;
        self.shell.transparency_reduced = reduced;
        if changed {
            self.list = None;
        }
    }

    /// The parts of the window that are a system material, in logical px: what the host puts a
    /// material under. Empty when the system has none to draw or less transparency was asked for.
    pub(crate) fn material_regions(&mut self) -> Vec<weft_platform::MaterialRegion> {
        if !self.shell.materials || self.shell.transparency_reduced {
            return Vec::new();
        }
        self.ensure_layout();
        let mut regions = Vec::new();
        if let Some(material) = self.app.options.material {
            regions.push(weft_platform::MaterialRegion {
                rect: weft_base::Rect::new(0.0, 0.0, self.size.0, self.size.1),
                material,
            });
        }
        for &i in &self.lively {
            if let Some(material) = self.nodes[i].props.material
                && !self.is_leaving(i)
            {
                regions.push(weft_platform::MaterialRegion {
                    rect: self.on_screen(i),
                    material,
                });
            }
        }
        regions
    }

    /// What the paint does about materials.
    pub(crate) fn backdrop(&self) -> crate::paint::Backdrop {
        crate::paint::Backdrop {
            system: self.shell.materials && !self.shell.transparency_reduced,
            window: self.app.options.material,
            opaque: self.shell.transparency_reduced,
        }
    }

    /// Whether a press at `at` is on a title bar the app drew (`El::titlebar`): the innermost
    /// element there that is one, with nothing under the pointer between it and the pointer that
    /// takes the press itself. Under a modal overlay (a dialog) nothing beneath takes a press, so
    /// all of a title bar outside it moves and zooms the window, as a sheet leaves the system's.
    pub(crate) fn titlebar_at(&mut self, at: weft_base::Point) -> bool {
        self.ensure_layout();
        if let Some(o) = self.top_overlay()
            && self.nodes[o].props.a11y.modal
        {
            let path = self.path_through(at);
            return !self.in_top(&path, o) && path.iter().any(|&i| self.nodes[i].props.titlebar);
        }
        let path = self.path_at(at);
        for &i in path.iter().rev() {
            let p = &self.nodes[i].props;
            if p.titlebar {
                return true;
            }
            let takes = p.on_press.is_some()
                || p.focusable
                || p.field.is_some()
                || p.on_drag.is_some()
                || p.draggable.is_some()
                || p.on_double_click.is_some()
                || p.on_context_menu.is_some()
                || p.scroll.any()
                || p.on_link.is_some();
            if takes {
                return false;
            }
        }
        false
    }

    // ---- What came in ----

    /// Runs what the system said since the last turn, in the order it came.
    pub(crate) fn deliver_events(&mut self) -> usize {
        let events = self.shell.events.take();
        let count = events.len();
        for event in events {
            match event {
                Event::Open(targets) => {
                    if let Some(handler) = self.shell.on_open.clone() {
                        self.act(|s, a| {
                            // The view runs again unless every run said it changed nothing.
                            let mut unchanged = true;
                            for target in &targets {
                                handler(s, a, target);
                                unchanged &= a.take_kept();
                            }
                            if unchanged {
                                a.view_unchanged();
                            }
                        });
                    }
                }
                Event::Address(name) => {
                    if let Some(handler) = self.shell.on_address.clone() {
                        self.act(|s, a| handler(s, a, &name));
                    }
                }
                Event::Notification(event) => {
                    let click = matches!(event.response, NotificationResponse::Click);
                    let (all, one) = (
                        self.shell.on_notification_event.clone(),
                        self.shell.on_notification.clone(),
                    );
                    if all.is_none() && one.is_none() {
                        continue;
                    }
                    self.act(|s, a| {
                        // The view runs again unless every handler said it changed nothing.
                        let mut unchanged = true;
                        if let Some(all) = all {
                            all(s, a, &event);
                            unchanged &= a.take_kept();
                        }
                        if click && let Some(one) = one {
                            one(s, a, &event.id);
                            unchanged &= a.take_kept();
                        }
                        if unchanged {
                            a.view_unchanged();
                        }
                    });
                }
                Event::Permission(permission) => {
                    if let Some(handler) = self.shell.on_permission.clone() {
                        self.act(|s, a| handler(s, a, permission));
                    }
                }
                Event::Power(power) => {
                    if let Some(handler) = self.shell.on_power.clone() {
                        self.act(|s, a| handler(s, a, power));
                    }
                }
                Event::Credential(answer) => {
                    // The secret is wiped when `answer` is dropped, after the handler.
                    if let Some(handler) = self.shell.on_credential.clone() {
                        self.act(|s, a| handler(s, a, &answer));
                    }
                }
                Event::Microphone(p) => self.microphone_answered(p, false),
                Event::Recording(event) => self.deliver_recording(event),
                Event::Raise => self.ask_app(AppRequest::ShowMain),
            }
        }
        count
    }
}

/// An answer to `call`.
fn answer(
    call: &CredentialCall,
    result: Result<Option<Secret>, CredentialError>,
) -> CredentialAnswer {
    CredentialAnswer {
        tag: call.tag.clone(),
        service: call.service.clone(),
        account: call.account.clone(),
        kind: call.kind,
        result,
    }
}

/// Makes the call to the system's store, on the thread it is on: the call's secret is wiped when
/// it is dropped at the end.
fn perform(call: CredentialCall) -> CredentialAnswer {
    let result = match call.kind {
        CredentialKind::Set => credentials::set(
            &call.service,
            &call.account,
            call.secret.as_ref().unwrap_or(&Secret::default()),
            &call.options,
        )
        .map(|()| None),
        CredentialKind::Get => {
            credentials::get(&call.service, &call.account, &call.options).map(Some)
        }
        CredentialKind::Delete => {
            credentials::delete(&call.service, &call.account, &call.options).map(|()| None)
        }
    };
    answer(&call, result)
}

/// Normalizes and validates a URI scheme per RFC 3986 §3.1:
/// `ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )`, with an optional single trailing `:`.
fn normalize_scheme(raw: &str) -> Result<String, String> {
    let scheme = raw.strip_suffix(':').unwrap_or(raw).to_ascii_lowercase();
    let mut bytes = scheme.bytes();
    let valid = bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'));
    if !valid {
        return Err(format!("invalid link scheme `{raw}`"));
    }
    Ok(scheme)
}

#[cfg(test)]
mod tests {
    use crate::{Cx, El, OpenTarget, Runtime, col};

    fn headless() -> Runtime<()> {
        fn view(_: &(), _: &Cx) -> El<()> {
            col()
        }
        Runtime::new((), view, (200.0, 120.0), 1.0, false)
    }

    /// An app that keeps what it is handed to open.
    fn opener() -> Runtime<Vec<OpenTarget>> {
        fn view(_: &Vec<OpenTarget>, _: &Cx) -> El<Vec<OpenTarget>> {
            col()
        }
        let mut rt = Runtime::new(Vec::new(), view, (200.0, 120.0), 1.0, false);
        rt.on_open(|s: &mut Vec<OpenTarget>, _, t| s.push(t.clone()));
        rt
    }

    /// A copy of the app that claims `notes` and keeps one running copy, as a launch makes it.
    fn launched(id: &str) -> Runtime<Vec<OpenTarget>> {
        let mut rt = opener();
        rt.core.shell.app_id = Some(id.into());
        rt.single_instance();
        rt.claim_scheme("notes").unwrap();
        rt
    }

    #[test]
    fn a_second_launch_hands_its_links_to_the_first_and_ends() {
        let id = format!("dev.weft.test.handoff-{}", std::process::id());
        let mut first = launched(&id);
        assert!(first.core.start_shell(&["notes://first".into()]));
        first.frame();
        assert_eq!(first.state(), &[OpenTarget::Url("notes://first".into())]);

        let mut second = launched(&id);
        assert!(
            !second
                .core
                .start_shell(&["notes://second".into(), "--dark".into()])
        );
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while first.state().len() < 2 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
            first.frame();
        }
        assert_eq!(
            first.state(),
            &[
                OpenTarget::Url("notes://first".into()),
                OpenTarget::Url("notes://second".into())
            ]
        );
        second.frame();
        assert!(second.state().is_empty(), "the second copy keeps nothing");
        // The first copy's listener lives as long as the process; its files go now.
        let lock =
            weft_platform::instance::runtime_dir().join(weft_platform::instance::file_name(&id));
        std::fs::remove_file(lock.with_extension("addr")).ok();
        std::fs::remove_file(lock).ok();
    }

    #[test]
    fn a_launch_the_running_copy_does_not_take_opens_what_it_caught_itself() {
        let id = format!("dev.weft.test.untaken-{}", std::process::id());
        let mut first = launched(&id);
        assert!(first.core.start_shell(&[]));

        // What was caught as events comes with an argument too long to hand over, so the
        // handoff fails: the copy runs, with the caught link as well as its own.
        let mut second = launched(&id);
        let runs = second
            .core
            .start_shell_with(&["notes://argv".into()], |args| {
                let mut out = args.to_vec();
                out.push("notes://caught".into());
                out.push(format!("-{}", "x".repeat(70_000)));
                out
            });
        assert!(runs);
        second.frame();
        assert_eq!(
            second.state(),
            &[
                OpenTarget::Url("notes://argv".into()),
                OpenTarget::Url("notes://caught".into())
            ]
        );
        first.frame();
        assert!(first.state().is_empty(), "nothing reached the first copy");
        let lock =
            weft_platform::instance::runtime_dir().join(weft_platform::instance::file_name(&id));
        std::fs::remove_file(lock.with_extension("addr")).ok();
        std::fs::remove_file(lock).ok();
    }

    #[test]
    fn a_scheme_the_system_was_not_told_of_is_still_read_from_launches() {
        let mut rt = opener();
        rt.core.shell.system = true;
        rt.core.shell.app_id = Some("com.example.test".into());
        let err = rt
            .core
            .claim_scheme_with("Notes:", |_, _, _| Err("not in the bundle".into()))
            .unwrap_err();
        assert_eq!(err, "not in the bundle");
        assert!(rt.core.start_shell(&["notes://new".into()]));
        rt.frame();
        assert_eq!(rt.state(), &[OpenTarget::Url("notes://new".into())]);
    }

    #[test]
    fn claim_scheme_validates_rfc3986_and_normalizes() {
        let mut rt = headless();
        for bad in [
            "",
            ":",
            "notes::",
            "1abc",
            "+abc",
            "-abc",
            ".abc",
            "my_app",
            "notes/open",
            "notes\nexec=evil",
            "notes ",
        ] {
            assert!(rt.claim_scheme(bad).is_err(), "expected error for {bad:?}");
        }
        assert!(rt.core.shell.schemes.is_empty());

        rt.claim_scheme("Notes:").unwrap();
        rt.claim_scheme("notes").unwrap();
        rt.claim_scheme("my+app-1.0").unwrap();
        rt.claim_scheme("a").unwrap();
        assert_eq!(rt.core.shell.schemes, ["notes", "my+app-1.0", "a"]);
    }

    #[test]
    fn claim_scheme_keeps_the_scheme_once_when_the_system_refuses_it() {
        let mut rt = headless();
        rt.core.shell.system = true;
        assert!(rt.claim_scheme("notes").is_err(), "set_app_id comes first");
        assert_eq!(rt.core.shell.schemes, ["notes"]);

        rt.core.shell.app_id = Some("com.example.test".into());
        let mut seen = None;
        let err = rt
            .core
            .claim_scheme_with("Notes:", |id, scheme, _| {
                seen = Some((id.to_string(), scheme.to_string()));
                Err("registration failed".into())
            })
            .unwrap_err();
        assert_eq!(err, "registration failed");
        assert_eq!(seen, Some(("com.example.test".into(), "notes".into())));
        assert_eq!(rt.core.shell.schemes, ["notes"]);

        rt.core
            .claim_scheme_with("Notes:", |id, scheme, _| {
                assert_eq!(id, "com.example.test");
                assert_eq!(scheme, "notes");
                Ok(())
            })
            .unwrap();
        rt.core
            .claim_scheme_with("notes", |_, _, _| Ok(()))
            .unwrap();
        assert_eq!(rt.core.shell.schemes, ["notes"]);
    }
}
