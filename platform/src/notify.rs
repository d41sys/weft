//! Notifications of the system: a message that reaches the person while the window is closed or
//! behind another, with buttons and a field to answer in, and that tells the program when it was
//! clicked.
//!
//! `post` shows one, `permission` and `request_permission` read and ask for the person's leave
//! (the system asks at most once), and the function given to `on_response` hears what the person
//! did with one: clicked it, pressed one of its buttons, answered in its field, or dismissed it.
//! Every answer comes on a thread of the system's choosing; `weft` hands them to the window's
//! thread.
//!
//! macOS needs the program to run from an app bundle (a notification belongs to a bundle
//! identifier): from a bare executable the answer is `Permission::Unsupported`. Windows shows a
//! toast under the app's identifier (`set_app_id`); other desktops use the Notifications service
//! of the session bus. A page shows a `Notification` of the browser, which has a click and no
//! buttons.

use std::sync::{Arc, Mutex};

/// A button under the notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    /// What the program is told when it is pressed.
    pub id: String,
    /// Visible label on the button.
    pub title: String,
}

/// A field the person can answer in, from the notification itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// The text of the button that sends the answer.
    pub button: String,
    /// Placeholder text displayed inside the reply field.
    pub placeholder: String,
}

/// A notification to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notification {
    /// The program's name for it: a notification posted with the id of one that is still shown
    /// replaces it. It is what the program is told when the person clicks it.
    pub id: String,
    /// Primary heading of the notification.
    pub title: String,
    /// Main message body of the notification.
    pub body: String,
    /// Optional secondary heading shown between title and body.
    pub subtitle: Option<String>,
    /// Text the program wants back with the click, whatever it is.
    pub payload: String,
    /// Action buttons attached to the notification.
    pub buttons: Vec<Button>,
    /// Optional inline text-reply field configuration.
    pub reply: Option<Reply>,
    /// Plays the system's notification sound.
    pub sound: bool,
}

impl Notification {
    /// A notification the program calls `id`, with a title and a body.
    pub fn new(id: impl Into<String>, title: impl Into<String>, body: impl Into<String>) -> Self {
        Notification {
            id: id.into(),
            title: title.into(),
            body: body.into(),
            ..Notification::default()
        }
    }

    /// A line between the title and the body.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Text the program is given back with the response.
    pub fn payload(mut self, payload: impl Into<String>) -> Self {
        self.payload = payload.into();
        self
    }

    /// A button, which the program hears of as `Response::Button(id)`.
    pub fn button(mut self, id: impl Into<String>, title: impl Into<String>) -> Self {
        self.buttons.push(Button {
            id: id.into(),
            title: title.into(),
        });
        self
    }

    /// A field to answer in, sent by a button with the title `button`.
    pub fn reply(mut self, button: impl Into<String>, placeholder: impl Into<String>) -> Self {
        self.reply = Some(Reply {
            button: button.into(),
            placeholder: placeholder.into(),
        });
        self
    }

    /// Plays the system's sound with it.
    pub fn sound(mut self) -> Self {
        self.sound = true;
        self
    }
}

/// Whether the person has let the program show notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    /// The person was not asked yet.
    Undetermined,
    /// The person allowed notifications.
    Granted,
    /// The person denied notifications.
    Denied,
    /// The program cannot show notifications here (not in a bundle, no service).
    Unsupported,
}

/// What the person did with a notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Response {
    /// Clicked the notification itself.
    Click,
    /// Pressed the button with this id.
    Button(String),
    /// Sent this answer from the notification's field.
    Reply(String),
    /// Dismissed it (where the system says so).
    Dismiss,
}

/// A response, with the notification it is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// Identifier of the notification that received the interaction.
    pub id: String,
    /// Opaque payload originally attached to the notification.
    pub payload: String,
    /// Action the user took on the notification.
    pub response: Response,
}

/// What is called with each response.
pub(crate) type Handler = Arc<dyn Fn(Event) + Send + Sync>;

static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

/// Sets what is called with each response, on a thread of the system's choosing. The system
/// keeps the responses of notifications that were clicked before the program ran and tells them
/// when it has somewhere to send them, so this is set as early as it can be.
pub fn on_response(handler: impl Fn(Event) + Send + Sync + 'static) {
    *HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(handler));
    imp::listen();
}

/// Hands a response to what `on_response` set (a phone has no responses to hand).
#[cfg_attr(mobile, allow(dead_code))]
pub(crate) fn dispatch(event: Event) {
    let handler = HANDLER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(handler) = handler {
        handler(event);
    }
}

/// Reads the person's answer, and calls `done` with it.
pub fn permission(done: impl FnOnce(Permission) + Send + 'static) {
    imp::permission(Box::new(done));
}

/// Asks the person, unless they were asked (the system shows its question once), and calls
/// `done` with the answer.
pub fn request_permission(done: impl FnOnce(Permission) + Send + 'static) {
    imp::request(Box::new(done));
}

/// Shows `notification`, and calls `done` with whether the system took it.
pub fn post(notification: Notification, done: impl FnOnce(Result<(), String>) + Send + 'static) {
    imp::post(notification, Box::new(done));
}

/// What `permission` and `request_permission` call.
pub(crate) type Done<T> = Box<dyn FnOnce(T) + Send>;

// ---- macOS: UserNotifications ----

#[cfg(target_os = "macos")]
mod imp {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::ptr::NonNull;
    use std::sync::{LazyLock, Mutex};

    use block2::{Block, RcBlock};
    use objc2::declare::ClassBuilder;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject, Sel};
    use objc2::{ClassType, class, msg_send, sel};
    use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent,
        UNNotificationAction, UNNotificationActionOptions, UNNotificationCategory,
        UNNotificationCategoryOptions, UNNotificationRequest, UNNotificationSettings,
        UNNotificationSound, UNTextInputNotificationAction, UNUserNotificationCenter,
    };

    use super::{Button, Done, Event, Notification, Permission, Reply, Response, dispatch};

    const NEEDS_BUNDLE: &str = "notifications need the program to run from an app bundle";

    /// Whether the program runs from a bundle with an identifier, which the notification center
    /// needs (it stops a program with none).
    fn bundled() -> bool {
        NSBundle::mainBundle().bundleIdentifier().is_some()
    }

    fn center() -> Option<Retained<UNUserNotificationCenter>> {
        bundled().then(UNUserNotificationCenter::currentNotificationCenter)
    }

    fn status_of(status: UNAuthorizationStatus) -> Permission {
        match status {
            UNAuthorizationStatus::NotDetermined => Permission::Undetermined,
            UNAuthorizationStatus::Denied => Permission::Denied,
            _ => Permission::Granted,
        }
    }

    /// `done`, which a block that may be called more than once holds to call once.
    fn once<T: 'static>(done: Done<T>) -> impl Fn(T) {
        let slot = Mutex::new(Some(done));
        move |value| {
            if let Some(done) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
                done(value);
            }
        }
    }

    pub(super) fn permission(done: Done<Permission>) {
        let Some(center) = center() else {
            return done(Permission::Unsupported);
        };
        let done = once(done);
        let block = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the system passes live settings for the call.
            let status = unsafe { settings.as_ref().authorizationStatus() };
            done(status_of(status));
        });
        center.getNotificationSettingsWithCompletionHandler(&block);
    }

    pub(super) fn request(done: Done<Permission>) {
        let Some(center) = center() else {
            return done(Permission::Unsupported);
        };
        listen();
        let done = once(done);
        let block = RcBlock::new(move |granted: Bool, _: *mut NSError| {
            done(if granted.as_bool() {
                Permission::Granted
            } else {
                Permission::Denied
            });
        });
        let options = UNAuthorizationOptions::Alert
            | UNAuthorizationOptions::Sound
            | UNAuthorizationOptions::Badge;
        center.requestAuthorizationWithOptions_completionHandler(options, &block);
    }

    /// The buttons and field a category has, by the name the category goes by.
    type Spec = (String, Vec<Button>, Option<Reply>);

    static CATEGORIES: Mutex<Vec<Spec>> = Mutex::new(Vec::new());

    /// The name of the category for these buttons and this field: the same for the same
    /// ones, so that the categories do not pile up.
    fn category_name(buttons: &[Button], reply: &Option<Reply>) -> String {
        let mut h = DefaultHasher::new();
        buttons.iter().for_each(|b| (&b.id, &b.title).hash(&mut h));
        reply
            .as_ref()
            .map(|r| (&r.button, &r.placeholder))
            .hash(&mut h);
        format!("weft.{:016x}", h.finish())
    }

    fn ns(text: &str) -> Retained<NSString> {
        NSString::from_str(text)
    }

    /// Tells the center the categories the program has used, which replaces the set it had.
    fn register_categories(center: &UNUserNotificationCenter, specs: &[Spec]) {
        let categories: Vec<Retained<UNNotificationCategory>> = specs
            .iter()
            .map(|(name, buttons, reply)| {
                let mut actions: Vec<Retained<UNNotificationAction>> = buttons
                    .iter()
                    .map(|b| {
                        UNNotificationAction::actionWithIdentifier_title_options(
                            &ns(&b.id),
                            &ns(&b.title),
                            UNNotificationActionOptions::empty(),
                        )
                    })
                    .collect();
                if let Some(reply) = reply {
                    let field = UNTextInputNotificationAction::actionWithIdentifier_title_options_textInputButtonTitle_textInputPlaceholder(
                        &ns(REPLY_ACTION),
                        &ns(&reply.button),
                        UNNotificationActionOptions::empty(),
                        &ns(&reply.button),
                        &ns(&reply.placeholder),
                    );
                    actions.push(Retained::into_super(field));
                }
                UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                    &ns(name),
                    &NSArray::from_retained_slice(&actions),
                    &NSArray::new(),
                    UNNotificationCategoryOptions::CustomDismissAction,
                )
            })
            .collect();
        let array = NSArray::from_retained_slice(&categories);
        // SAFETY: a set made of the array, given to the setter that takes a set of categories.
        unsafe {
            let set: Retained<AnyObject> = msg_send![class!(NSSet), setWithArray: &*array];
            let _: () = msg_send![center, setNotificationCategories: &*set];
        }
    }

    /// The identifier of the action of the answer field.
    const REPLY_ACTION: &str = "weft.reply";
    const DEFAULT_ACTION: &str = "com.apple.UNNotificationDefaultActionIdentifier";
    const DISMISS_ACTION: &str = "com.apple.UNNotificationDismissActionIdentifier";
    /// The key of the payload in the notification's user info.
    const PAYLOAD_KEY: &str = "weft.payload";

    pub(super) fn post(n: Notification, done: Done<Result<(), String>>) {
        let Some(center) = center() else {
            return done(Err(NEEDS_BUNDLE.to_string()));
        };
        listen();
        let category = (!n.buttons.is_empty() || n.reply.is_some())
            .then(|| category_name(&n.buttons, &n.reply));
        if let Some(name) = &category {
            let mut specs = CATEGORIES.lock().unwrap_or_else(|e| e.into_inner());
            if !specs.iter().any(|s| &s.0 == name) {
                specs.push((name.clone(), n.buttons.clone(), n.reply.clone()));
            }
            register_categories(&center, &specs);
        }
        // SAFETY: plain constructors and setters of the content and the request, and a block the
        // call copies.
        unsafe {
            let content = UNMutableNotificationContent::new();
            content.setTitle(&ns(&n.title));
            content.setBody(&ns(&n.body));
            if let Some(subtitle) = &n.subtitle {
                content.setSubtitle(&ns(subtitle));
            }
            if let Some(name) = &category {
                content.setCategoryIdentifier(&ns(name));
            }
            if n.sound {
                content.setSound(Some(&UNNotificationSound::defaultSound()));
            }
            let info = NSDictionary::from_retained_objects(&[&*ns(PAYLOAD_KEY)], &[ns(&n.payload)]);
            content.setUserInfo(&Retained::cast_unchecked::<NSDictionary>(info));
            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                &ns(&n.id),
                &content,
                None,
            );
            let done = once(done);
            let block = RcBlock::new(move |error: *mut NSError| {
                // SAFETY: the system passes null or a live error for the call.
                match error.as_ref() {
                    Some(e) => done(Err(e.localizedDescription().to_string())),
                    None => done(Ok(())),
                }
            });
            center.addNotificationRequest_withCompletionHandler(&request, Some(&block));
        }
    }

    // ---- The delegate that hears the responses ----

    /// `userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:`
    extern "C" fn did_receive(
        _: *mut AnyObject,
        _: Sel,
        _: *mut AnyObject,
        response: *mut AnyObject,
        handler: *mut Block<dyn Fn()>,
    ) {
        // SAFETY: the system passes a live response and a block, valid for the call; the
        // accessors are those of `UNNotificationResponse` and its text input subclass.
        unsafe {
            if let Some(response) = response.as_ref() {
                let action: Retained<NSString> = msg_send![response, actionIdentifier];
                let notification: Retained<AnyObject> = msg_send![response, notification];
                let request: Retained<AnyObject> = msg_send![&*notification, request];
                let id: Retained<NSString> = msg_send![&*request, identifier];
                let content: Retained<AnyObject> = msg_send![&*request, content];
                let info: Retained<NSDictionary> = msg_send![&*content, userInfo];
                let payload = info
                    .objectForKey(&*ns(PAYLOAD_KEY))
                    .filter(|v| msg_send![&**v, isKindOfClass: NSString::class()])
                    // SAFETY: checked `isKindOfClass: NSString::class()` immediately above.
                    .map(|v| Retained::cast_unchecked::<NSString>(v).to_string())
                    .unwrap_or_default();
                let action = action.to_string();
                let response = if action == DEFAULT_ACTION {
                    Some(Response::Click)
                } else if action == DISMISS_ACTION {
                    Some(Response::Dismiss)
                } else if action == REPLY_ACTION {
                    let text: Retained<NSString> = msg_send![response, userText];
                    Some(Response::Reply(text.to_string()))
                } else {
                    Some(Response::Button(action))
                };
                if let Some(response) = response {
                    dispatch(Event {
                        id: id.to_string(),
                        payload,
                        response,
                    });
                }
            }
            if let Some(handler) = handler.as_ref() {
                handler.call(());
            }
        }
    }

    /// `userNotificationCenter:willPresentNotification:withCompletionHandler:`: a notification
    /// is shown while the program is in front too; the program decides whether to post one.
    extern "C" fn will_present(
        _: *mut AnyObject,
        _: Sel,
        _: *mut AnyObject,
        _: *mut AnyObject,
        handler: *mut Block<dyn Fn(usize)>,
    ) {
        // Banner, list and sound.
        const SHOW: usize = (1 << 4) | (1 << 3) | (1 << 1);
        // SAFETY: a block the system passes, valid for the call.
        unsafe {
            if let Some(handler) = handler.as_ref() {
                handler.call((SHOW,));
            }
        }
    }

    static DELEGATE_CLASS: LazyLock<Option<&'static AnyClass>> = LazyLock::new(|| {
        let mut b = ClassBuilder::new(c"WeftNotificationDelegate", NSObject::class())?;
        if let Some(protocol) =
            objc2::runtime::AnyProtocol::get(c"UNUserNotificationCenterDelegate")
        {
            b.add_protocol(protocol);
        }
        // SAFETY: the functions have the arguments their selectors have.
        unsafe {
            b.add_method(
                sel!(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:),
                did_receive
                    as extern "C" fn(
                        *mut AnyObject,
                        Sel,
                        *mut AnyObject,
                        *mut AnyObject,
                        *mut Block<dyn Fn()>,
                    ),
            );
            b.add_method(
                sel!(userNotificationCenter:willPresentNotification:withCompletionHandler:),
                will_present
                    as extern "C" fn(
                        *mut AnyObject,
                        Sel,
                        *mut AnyObject,
                        *mut AnyObject,
                        *mut Block<dyn Fn(usize)>,
                    ),
            );
        }
        Some(b.register())
    });

    thread_local! {
        /// The one delegate, kept for the life of the main thread: the center does not retain it.
        static DELEGATE: std::cell::RefCell<Option<Retained<AnyObject>>> =
            const { std::cell::RefCell::new(None) };
    }

    /// Makes the center's delegate, which hears the responses; a response of a notification
    /// clicked before the program ran is told the moment it is set.
    pub(super) fn listen() {
        let Some(center) = center() else {
            return;
        };
        let Some(class) = *DELEGATE_CLASS else {
            return;
        };
        DELEGATE.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_some() {
                return;
            }
            // SAFETY: a plain `new` of the class made above; the setter takes any object that
            // answers the delegate's methods, which the class does.
            unsafe {
                let delegate: Retained<AnyObject> = msg_send![class, new];
                let _: () = msg_send![&*center, setDelegate: &*delegate];
                *slot = Some(delegate);
            }
        });
    }
}

// ---- Windows: toasts ----

#[cfg(target_os = "windows")]
mod imp {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::{IReference, TypedEventHandler};
    use windows::UI::Notifications::{
        NotificationSetting, ToastActivatedEventArgs, ToastDismissalReason,
        ToastDismissedEventArgs, ToastNotification, ToastNotificationManager,
    };
    use windows::core::{HSTRING, IInspectable, Interface};

    use super::{Done, Event, Notification, Permission, Response, dispatch};
    use crate::appid::app_id;
    use crate::registry;

    fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    /// The identifier the toasts are shown under, made known to the system with the name the
    /// person sees, so that no shortcut in the Start menu is needed.
    fn identity() -> Result<HSTRING, String> {
        let id = app_id().ok_or("set the app's id (set_app_id) before showing notifications")?;
        registry::set_string(
            &format!("Software\\Classes\\AppUserModelId\\{id}"),
            "DisplayName",
            &id,
        )?;
        Ok(HSTRING::from(id))
    }

    /// The toast's XML: the launch argument is the id and the payload; each button is an
    /// action, and the field an input and the button that sends it.
    pub(crate) fn toast_xml(n: &Notification) -> String {
        let mut xml = format!(
            "<toast launch=\"click\" activationType=\"foreground\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>",
            escape(&n.title),
            escape(&n.body)
        );
        if let Some(subtitle) = &n.subtitle {
            xml.push_str(&format!("<text>{}</text>", escape(subtitle)));
        }
        xml.push_str("</binding></visual>");
        if !n.buttons.is_empty() || n.reply.is_some() {
            xml.push_str("<actions>");
            if let Some(reply) = &n.reply {
                xml.push_str(&format!(
                    "<input id=\"reply\" type=\"text\" placeHolderContent=\"{}\"/><action content=\"{}\" arguments=\"reply\" activationType=\"foreground\" hint-inputId=\"reply\"/>",
                    escape(&reply.placeholder),
                    escape(&reply.button)
                ));
            }
            for b in &n.buttons {
                xml.push_str(&format!(
                    "<action content=\"{}\" arguments=\"button:{}\" activationType=\"foreground\"/>",
                    escape(&b.title),
                    escape(&b.id)
                ));
            }
            xml.push_str("</actions>");
        }
        if !n.sound {
            xml.push_str("<audio silent=\"true\"/>");
        }
        xml.push_str("</toast>");
        xml
    }

    pub(super) fn listen() {}

    pub(super) fn permission(done: Done<Permission>) {
        let answer = identity()
            .and_then(|id| {
                ToastNotificationManager::CreateToastNotifierWithId(&id).map_err(|e| e.to_string())
            })
            .and_then(|notifier| notifier.Setting().map_err(|e| e.to_string()));
        done(match answer {
            Ok(NotificationSetting::Enabled) => Permission::Granted,
            Ok(_) => Permission::Denied,
            Err(_) => Permission::Unsupported,
        });
    }

    /// Windows has no question to ask: a program shows toasts unless the person turned them off
    /// for it.
    pub(super) fn request(done: Done<Permission>) {
        permission(done);
    }

    pub(super) fn post(n: Notification, done: Done<Result<(), String>>) {
        done(show(&n));
    }

    fn show(n: &Notification) -> Result<(), String> {
        let id = identity()?;
        let err = |e: windows::core::Error| e.to_string();
        let doc = XmlDocument::new().map_err(err)?;
        doc.LoadXml(&HSTRING::from(toast_xml(n))).map_err(err)?;
        let toast = ToastNotification::CreateToastNotification(&doc).map_err(err)?;
        toast.SetTag(&HSTRING::from(n.id.as_str())).map_err(err)?;
        let (tag, payload) = (n.id.clone(), n.payload.clone());
        toast
            .Activated(&TypedEventHandler::new(
                move |_, args: windows::core::Ref<'_, IInspectable>| {
                    let Some(args) = args.as_ref() else {
                        return Ok(());
                    };
                    let args: ToastActivatedEventArgs = args.cast()?;
                    let what = args.Arguments()?.to_string();
                    let response = if what == "reply" {
                        let text = args
                            .UserInput()
                            .and_then(|input| input.Lookup(&HSTRING::from("reply")))
                            .and_then(|v| v.cast::<IReference<HSTRING>>())
                            .and_then(|v| v.Value())
                            .map(|v| v.to_string())
                            .unwrap_or_default();
                        Response::Reply(text)
                    } else if let Some(button) = what.strip_prefix("button:") {
                        Response::Button(button.to_string())
                    } else {
                        Response::Click
                    };
                    dispatch(Event {
                        id: tag.clone(),
                        payload: payload.clone(),
                        response,
                    });
                    Ok(())
                },
            ))
            .map_err(err)?;
        let (tag, payload) = (n.id.clone(), n.payload.clone());
        toast
            .Dismissed(&TypedEventHandler::new(
                move |_, args: windows::core::Ref<'_, ToastDismissedEventArgs>| {
                    if let Some(args) = args.as_ref()
                        && args.Reason()? == ToastDismissalReason::UserCanceled
                    {
                        dispatch(Event {
                            id: tag.clone(),
                            payload: payload.clone(),
                            response: Response::Dismiss,
                        });
                    }
                    Ok(())
                },
            ))
            .map_err(err)?;
        ToastNotificationManager::CreateToastNotifierWithId(&id)
            .and_then(|notifier| notifier.Show(&toast))
            .map_err(err)
    }
}

// ---- Other desktops: the Notifications service of the session bus ----

#[cfg(desktop_unix)]
mod imp {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex, Once};

    use zbus::blocking::{Connection, MessageIterator, Proxy};
    use zbus::zvariant::Value;
    use zbus::{MatchRule, message::Type};

    use super::{Done, Event, Notification, Permission, Response, dispatch};
    use crate::appid::app_id;

    const BUS: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    /// What is shown, by the number the service gave it: the program's name for it and its
    /// payload, and the number the program's name last had.
    #[derive(Default)]
    struct Shown {
        by_number: HashMap<u32, (String, String)>,
        by_name: HashMap<String, u32>,
    }

    static SHOWN: LazyLock<Mutex<Shown>> = LazyLock::new(Mutex::default);

    fn shown() -> std::sync::MutexGuard<'static, Shown> {
        SHOWN.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn proxy(connection: &Connection) -> zbus::Result<Proxy<'_>> {
        Proxy::new(connection, BUS, PATH, BUS)
    }

    pub(super) fn permission(done: Done<Permission>) {
        done(
            match Connection::session()
                .and_then(|c| proxy(&c)?.call::<_, _, ()>("GetServerInformation", &()))
            {
                Ok(()) => Permission::Granted,
                Err(_) => Permission::Unsupported,
            },
        );
    }

    /// There is nothing to ask of the person: the service shows what it is sent.
    pub(super) fn request(done: Done<Permission>) {
        permission(done);
    }

    pub(super) fn post(n: Notification, done: Done<Result<(), String>>) {
        done(show(&n).map_err(|e| e.to_string()));
    }

    fn show(n: &Notification) -> zbus::Result<()> {
        let connection = Connection::session()?;
        let service = proxy(&connection)?;
        let capabilities: Vec<String> = service.call("GetCapabilities", &())?;
        let has = |name: &str| capabilities.iter().any(|c| c == name);
        // The default action is the click on the notification itself.
        let mut actions: Vec<&str> = Vec::new();
        if has("actions") {
            actions.extend(["default", "Open"]);
            for b in &n.buttons {
                actions.extend([b.id.as_str(), b.title.as_str()]);
            }
        }
        let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
        if let Some(reply) = n.reply.as_ref().filter(|_| has("inline-reply")) {
            actions.extend(["inline-reply", reply.button.as_str()]);
            hints.insert(
                "x-kde-reply-placeholder-text",
                Value::from(reply.placeholder.as_str()),
            );
        }
        if !n.sound {
            hints.insert("suppress-sound", Value::from(true));
        }
        let body = match &n.subtitle {
            Some(subtitle) => format!("{subtitle}\n{}", n.body),
            None => n.body.clone(),
        };
        let replaces = shown().by_name.get(&n.id).copied().unwrap_or(0);
        let number: u32 = service.call(
            "Notify",
            &(
                app_id().unwrap_or_else(|| "weft".to_string()),
                replaces,
                "",
                n.title.as_str(),
                body,
                actions,
                hints,
                -1i32,
            ),
        )?;
        let mut shown = shown();
        shown.by_name.insert(n.id.clone(), number);
        shown
            .by_number
            .insert(number, (n.id.clone(), n.payload.clone()));
        Ok(())
    }

    fn respond(number: u32, response: Response, forget: bool) {
        let found = {
            let mut shown = shown();
            let found = shown.by_number.get(&number).cloned();
            if forget && let Some((name, _)) = &found {
                shown.by_number.remove(&number);
                if shown.by_name.get(name) == Some(&number) {
                    shown.by_name.remove(name);
                }
            }
            found
        };
        if let Some((id, payload)) = found {
            dispatch(Event {
                id,
                payload,
                response,
            });
        }
    }

    pub(super) fn listen() {
        static STARTED: Once = Once::new();
        STARTED.call_once(start);
    }

    fn start() {
        let spawned = std::thread::Builder::new()
            .name("weft-notifications".into())
            .spawn(|| {
                let Ok(connection) = Connection::session() else {
                    return;
                };
                let Ok(rule) = MatchRule::builder()
                    .msg_type(Type::Signal)
                    .interface(BUS)
                    .and_then(|b| b.path(PATH))
                    .map(|b| b.build())
                else {
                    return;
                };
                let Ok(signals) = MessageIterator::for_match_rule(rule, &connection, None) else {
                    return;
                };
                for message in signals.flatten() {
                    let header = message.header();
                    let Some(member) = header.member().map(ToString::to_string) else {
                        continue;
                    };
                    let body = message.body();
                    match member.as_str() {
                        "ActionInvoked" => {
                            if let Ok((number, action)) = body.deserialize::<(u32, String)>() {
                                let response = match action.as_str() {
                                    "default" => Response::Click,
                                    other => Response::Button(other.to_string()),
                                };
                                respond(number, response, false);
                            }
                        }
                        "NotificationReplied" => {
                            if let Ok((number, text)) = body.deserialize::<(u32, String)>() {
                                respond(number, Response::Reply(text), false);
                            }
                        }
                        "NotificationClosed" => {
                            // 2 is "dismissed by the user".
                            if let Ok((number, reason)) = body.deserialize::<(u32, u32)>() {
                                let response = (reason == 2).then_some(Response::Dismiss);
                                match response {
                                    Some(response) => respond(number, response, true),
                                    None => {
                                        let mut shown = shown();
                                        if let Some((name, _)) = shown.by_number.remove(&number)
                                            && shown.by_name.get(&name) == Some(&number)
                                        {
                                            shown.by_name.remove(&name);
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            });
        if let Err(e) = spawned {
            eprintln!("weft: cannot listen for notification responses: {e}");
        }
    }
}

// ---- A phone: not yet ----

#[cfg(mobile)]
mod imp {
    use super::{Done, Notification, Permission};

    pub(super) fn listen() {}

    pub(super) fn permission(done: Done<Permission>) {
        done(Permission::Unsupported);
    }

    pub(super) fn request(done: Done<Permission>) {
        done(Permission::Unsupported);
    }

    pub(super) fn post(_: Notification, done: Done<Result<(), String>>) {
        done(Err("notifications are not shown on a phone yet".to_string()));
    }
}

// ---- A page: the browser's notifications ----

#[cfg(target_family = "wasm")]
mod imp {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;
    use web_sys::{Notification as Web, NotificationOptions, NotificationPermission};

    use super::{Done, Event, Notification, Permission, Response, dispatch};

    fn of(p: NotificationPermission) -> Permission {
        match p {
            NotificationPermission::Granted => Permission::Granted,
            NotificationPermission::Denied => Permission::Denied,
            _ => Permission::Undetermined,
        }
    }

    pub(super) fn listen() {}

    pub(super) fn permission(done: Done<Permission>) {
        done(of(Web::permission()));
    }

    pub(super) fn request(done: Done<Permission>) {
        match Web::request_permission() {
            Ok(promise) => wasm_bindgen_futures::spawn_local(async move {
                let answer = wasm_bindgen_futures::JsFuture::from(promise).await;
                done(match answer {
                    Ok(v) => match v.as_string().as_deref() {
                        Some("granted") => Permission::Granted,
                        Some("denied") => Permission::Denied,
                        _ => Permission::Undetermined,
                    },
                    Err(_) => Permission::Unsupported,
                });
            }),
            Err(_) => done(Permission::Unsupported),
        }
    }

    pub(super) fn post(n: Notification, done: Done<Result<(), String>>) {
        let options = NotificationOptions::new();
        options.set_body(&n.body);
        options.set_tag(&n.id);
        options.set_silent(Some(!n.sound));
        match Web::new_with_options(&n.title, &options) {
            Ok(web) => {
                let (id, payload) = (n.id, n.payload);
                let click = Closure::<dyn FnMut()>::new(move || {
                    dispatch(Event {
                        id: id.clone(),
                        payload: payload.clone(),
                        response: Response::Click,
                    });
                });
                web.set_onclick(Some(click.as_ref().unchecked_ref()));
                click.forget();
                done(Ok(()));
            }
            Err(e) => done(Err(format!("{e:?}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_response_goes_to_the_handler_that_was_set() {
        let (tx, rx) = std::sync::mpsc::channel();
        *HANDLER.lock().unwrap() = Some(Arc::new(move |e| tx.send(e).unwrap()));
        dispatch(Event {
            id: "chat-7".into(),
            payload: "{\"chat\":7}".into(),
            response: Response::Reply("on my way".into()),
        });
        let got = rx.try_recv().unwrap();
        assert_eq!(got.id, "chat-7");
        assert_eq!(got.payload, "{\"chat\":7}");
        assert_eq!(got.response, Response::Reply("on my way".into()));
        *HANDLER.lock().unwrap() = None;
    }
}
