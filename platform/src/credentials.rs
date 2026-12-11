//! Secrets in the system's credential store: the keychain of macOS, the Credential Manager of
//! Windows, the Secret Service (`org.freedesktop.secrets`) of other desktops.
//!
//! A secret is kept under a `service` (what it is for) and an `account` (whose it is). The three
//! calls block, and the system may ask the person (a locked keychain, a prompt for access), so
//! they are made on a thread of their own, never on the main thread; `weft` does that for the
//! app. A secret is a `Secret`: it is wiped from memory when it is dropped, so it is held
//! only for as long as the call that needs it.
//!
//! A page has no credential store: its answer is `CredentialError::Unsupported`.

use std::fmt;

/// A secret held in memory only as long as this value lives: its bytes are overwritten with zeros
/// when it is dropped, and it prints as `Secret(..)`.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Secret(String);

impl Secret {
    /// Wraps `text` in a secret whose backing bytes are zeroed on drop.
    pub fn new(text: impl Into<String>) -> Secret {
        Secret(text.into())
    }

    /// The text, to be used and not kept.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Returns `true` if the secret contains no bytes.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Overwrites the text with zeros, all of the room it was given and not only its length, and
    /// leaves the secret empty.
    pub fn wipe(&mut self) {
        wipe_string(&mut self.0);
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl From<String> for Secret {
    fn from(text: String) -> Secret {
        Secret(text)
    }
}

impl From<&str> for Secret {
    fn from(text: &str) -> Secret {
        Secret(text.to_string())
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// Overwrites every byte `text` has room for with zeros (the compiler is not let to drop the
/// writes, as it may for a buffer that is freed next), and empties it.
pub fn wipe_string(text: &mut String) {
    // SAFETY: zeros are valid UTF-8, and the string is cleared before the borrow ends.
    let bytes = unsafe { text.as_mut_vec() };
    wipe_bytes(bytes);
    bytes.clear();
}

/// `wipe_string` for bytes: the vector's whole capacity is zeroed and it is emptied.
pub fn wipe_bytes(bytes: &mut Vec<u8>) {
    let capacity = bytes.capacity();
    let ptr = bytes.as_mut_ptr();
    // SAFETY: the vector owns `capacity` bytes from `ptr`, and writing a byte is valid for
    // memory that was never initialised too.
    unsafe {
        for i in 0..capacity {
            std::ptr::write_volatile(ptr.add(i), 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    bytes.clear();
}

/// Why the store did not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CredentialError {
    /// There is no secret under that service and account.
    NotFound,
    /// The store is locked, or would have to ask the person and was told not to
    /// (`Prompt::Never`).
    Locked,
    /// The person was asked and refused, or cancelled.
    Denied,
    /// This system has no credential store the program can use.
    Unsupported,
    /// The store said something else.
    Failed(String),
}

impl fmt::Display for CredentialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CredentialError::NotFound => f.write_str("no secret is kept under that name"),
            CredentialError::Locked => f.write_str("the credential store is locked"),
            CredentialError::Denied => f.write_str("access to the credential store was refused"),
            CredentialError::Unsupported => {
                f.write_str("this system has no credential store for the program to use")
            }
            CredentialError::Failed(why) => write!(f, "the credential store failed: {why}"),
        }
    }
}

impl std::error::Error for CredentialError {}

/// Whether the store may ask the person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Prompt {
    /// The system asks when it needs to (unlock the keychain, allow access).
    #[default]
    Allowed,
    /// The system is not to show anything: a call that would need it ends with
    /// `CredentialError::Locked`. (macOS answers so; elsewhere the store's own prompt cannot be
    /// kept from showing, and the call is made as it is.)
    Never,
}

/// How a call is made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Whether the credential store may show a user prompt.
    pub prompt: Prompt,
    /// What the system's prompt says the secret is wanted for, where it shows one (macOS).
    pub reason: Option<String>,
}

fn check(service: &str, account: &str) -> Result<(), CredentialError> {
    if service.is_empty() || account.is_empty() {
        return Err(CredentialError::Failed(
            "a service and an account are needed".to_string(),
        ));
    }
    Ok(())
}

/// Keeps `secret` under `service` and `account`, replacing what was there.
pub fn set(
    service: &str,
    account: &str,
    secret: &Secret,
    options: &Options,
) -> Result<(), CredentialError> {
    check(service, account)?;
    imp::set(service, account, secret, options)
}

/// The secret kept under `service` and `account`.
pub fn get(service: &str, account: &str, options: &Options) -> Result<Secret, CredentialError> {
    check(service, account)?;
    imp::get(service, account, options)
}

/// Removes the secret kept under `service` and `account`; `NotFound` when there is none.
pub fn delete(service: &str, account: &str, options: &Options) -> Result<(), CredentialError> {
    check(service, account)?;
    imp::delete(service, account, options)
}

/// Converts raw secret bytes into a `Secret` without cloning the buffer, wiping the bytes before
/// returning an error if they are not valid UTF-8.
#[cfg(any(target_os = "macos", target_os = "windows", desktop_unix, test))]
fn secret_from_bytes(bytes: Vec<u8>) -> Result<Secret, CredentialError> {
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Secret::from(text)),
        Err(err) => {
            let mut bad = err.into_bytes();
            wipe_bytes(&mut bad);
            Err(CredentialError::Failed(
                "the secret is not text".to_string(),
            ))
        }
    }
}

/// Whether this is a build that has a store to call. (It does not say the store is there: a
/// desktop with no Secret Service answers a call with `Failed`.)
pub fn available() -> bool {
    !cfg!(target_family = "wasm")
}

// ---- macOS: Security.framework ----

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;

    use super::{CredentialError, Options, Prompt, Secret};

    type CFTypeRef = *const c_void;
    type CFIndex = isize;

    #[repr(C)]
    struct CFDictionaryKeyCallBacks([usize; 5]);
    #[repr(C)]
    struct CFDictionaryValueCallBacks([usize; 4]);

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFTypeDictionaryKeyCallBacks: CFDictionaryKeyCallBacks;
        static kCFTypeDictionaryValueCallBacks: CFDictionaryValueCallBacks;
        static kCFBooleanTrue: CFTypeRef;
        fn CFRelease(cf: CFTypeRef);
        fn CFStringCreateWithBytes(
            alloc: CFTypeRef,
            bytes: *const u8,
            len: CFIndex,
            encoding: u32,
            external: u8,
        ) -> CFTypeRef;
        fn CFDataCreate(alloc: CFTypeRef, bytes: *const u8, len: CFIndex) -> CFTypeRef;
        fn CFDataGetLength(data: CFTypeRef) -> CFIndex;
        fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
        fn CFDictionaryCreate(
            alloc: CFTypeRef,
            keys: *const CFTypeRef,
            values: *const CFTypeRef,
            count: CFIndex,
            key_callbacks: *const CFDictionaryKeyCallBacks,
            value_callbacks: *const CFDictionaryValueCallBacks,
        ) -> CFTypeRef;
    }

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        static kSecClass: CFTypeRef;
        static kSecClassGenericPassword: CFTypeRef;
        static kSecAttrService: CFTypeRef;
        static kSecAttrAccount: CFTypeRef;
        static kSecAttrAccessible: CFTypeRef;
        static kSecAttrAccessibleWhenUnlocked: CFTypeRef;
        static kSecValueData: CFTypeRef;
        static kSecReturnData: CFTypeRef;
        static kSecMatchLimit: CFTypeRef;
        static kSecMatchLimitOne: CFTypeRef;
        static kSecUseAuthenticationUI: CFTypeRef;
        static kSecUseAuthenticationUIFail: CFTypeRef;
        static kSecUseOperationPrompt: CFTypeRef;
        fn SecItemAdd(attributes: CFTypeRef, result: *mut CFTypeRef) -> i32;
        fn SecItemCopyMatching(query: CFTypeRef, result: *mut CFTypeRef) -> i32;
        fn SecItemUpdate(query: CFTypeRef, attributes: CFTypeRef) -> i32;
        fn SecItemDelete(query: CFTypeRef) -> i32;
    }

    const UTF8: u32 = 0x0800_0100;
    const ERR_DUPLICATE: i32 = -25299;
    const ERR_NOT_FOUND: i32 = -25300;
    const ERR_INTERACTION_NOT_ALLOWED: i32 = -25308;
    const ERR_NOT_AVAILABLE: i32 = -25291;
    const ERR_AUTH_FAILED: i32 = -25293;
    const ERR_USER_CANCELED: i32 = -128;

    /// A Core Foundation object this module made, released when it is dropped.
    struct Owned(CFTypeRef);

    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the object was made by a `Create` function and is released once.
                unsafe { CFRelease(self.0) };
            }
        }
    }

    fn string(text: &str) -> Owned {
        // SAFETY: the bytes are valid for the call, which copies them.
        Owned(unsafe {
            CFStringCreateWithBytes(
                std::ptr::null(),
                text.as_ptr(),
                text.len() as CFIndex,
                UTF8,
                0,
            )
        })
    }

    fn data(bytes: &[u8]) -> Owned {
        // SAFETY: as for `string`.
        Owned(unsafe { CFDataCreate(std::ptr::null(), bytes.as_ptr(), bytes.len() as CFIndex) })
    }

    fn dictionary(pairs: &[(CFTypeRef, CFTypeRef)]) -> Owned {
        let keys: Vec<CFTypeRef> = pairs.iter().map(|p| p.0).collect();
        let values: Vec<CFTypeRef> = pairs.iter().map(|p| p.1).collect();
        // SAFETY: the arrays hold `len` live objects, which the dictionary retains.
        Owned(unsafe {
            CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                pairs.len() as CFIndex,
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            )
        })
    }

    fn error(status: i32) -> CredentialError {
        match status {
            ERR_NOT_FOUND => CredentialError::NotFound,
            ERR_INTERACTION_NOT_ALLOWED | ERR_NOT_AVAILABLE => CredentialError::Locked,
            ERR_AUTH_FAILED | ERR_USER_CANCELED => CredentialError::Denied,
            other => CredentialError::Failed(format!("Security.framework error {other}")),
        }
    }

    /// The items of `service` and `account` as a query; `extra` are more keys of it.
    fn query(
        service: &Owned,
        account: &Owned,
        options: &Options,
        reason: &Option<Owned>,
        extra: &[(CFTypeRef, CFTypeRef)],
    ) -> Owned {
        // SAFETY: reading the framework's constants.
        let mut pairs = unsafe {
            vec![
                (kSecClass, kSecClassGenericPassword),
                (kSecAttrService, service.0),
                (kSecAttrAccount, account.0),
            ]
        };
        pairs.extend_from_slice(extra);
        // SAFETY: as above.
        unsafe {
            if options.prompt == Prompt::Never {
                pairs.push((kSecUseAuthenticationUI, kSecUseAuthenticationUIFail));
            }
            if let Some(reason) = reason {
                pairs.push((kSecUseOperationPrompt, reason.0));
            }
        }
        dictionary(&pairs)
    }

    pub(super) fn set(
        service: &str,
        account: &str,
        secret: &Secret,
        options: &Options,
    ) -> Result<(), CredentialError> {
        let (service, account) = (string(service), string(account));
        let reason = options.reason.as_deref().map(string);
        let value = data(secret.expose().as_bytes());
        // SAFETY: the constants and the objects made above are live for the calls.
        unsafe {
            let add = {
                let mut pairs = vec![
                    (kSecClass, kSecClassGenericPassword),
                    (kSecAttrService, service.0),
                    (kSecAttrAccount, account.0),
                    (kSecValueData, value.0),
                    (kSecAttrAccessible, kSecAttrAccessibleWhenUnlocked),
                ];
                if options.prompt == Prompt::Never {
                    pairs.push((kSecUseAuthenticationUI, kSecUseAuthenticationUIFail));
                }
                dictionary(&pairs)
            };
            let status = SecItemAdd(add.0, std::ptr::null_mut());
            if status != ERR_DUPLICATE {
                return if status == 0 {
                    Ok(())
                } else {
                    Err(error(status))
                };
            }
            let find = query(&service, &account, options, &reason, &[]);
            let change = dictionary(&[(kSecValueData, value.0)]);
            match SecItemUpdate(find.0, change.0) {
                0 => Ok(()),
                status => Err(error(status)),
            }
        }
    }

    pub(super) fn get(
        service: &str,
        account: &str,
        options: &Options,
    ) -> Result<Secret, CredentialError> {
        let (service, account) = (string(service), string(account));
        let reason = options.reason.as_deref().map(string);
        // SAFETY: as in `set`; the data the call returns is read, copied into a `Secret`, and
        // released.
        unsafe {
            let find = query(
                &service,
                &account,
                options,
                &reason,
                &[
                    (kSecReturnData, kCFBooleanTrue),
                    (kSecMatchLimit, kSecMatchLimitOne),
                ],
            );
            let mut found: CFTypeRef = std::ptr::null();
            let status = SecItemCopyMatching(find.0, &mut found);
            if status != 0 {
                return Err(error(status));
            }
            let found = Owned(found);
            if found.0.is_null() {
                return Err(CredentialError::Failed(
                    "Security.framework returned no data".to_string(),
                ));
            }
            let len = CFDataGetLength(found.0);
            let owned = if len <= 0 {
                Vec::new()
            } else {
                let ptr = CFDataGetBytePtr(found.0);
                if ptr.is_null() {
                    return Err(CredentialError::Failed(
                        "Security.framework returned null data pointer".to_string(),
                    ));
                }
                // SAFETY: `found.0` is a non-null `CFData` owned for this scope, `len > 0`, and
                // `ptr` is non-null and points to `len` readable bytes owned by `found`.
                std::slice::from_raw_parts(ptr, len as usize).to_vec()
            };
            drop(found);
            super::secret_from_bytes(owned)
        }
    }

    pub(super) fn delete(
        service: &str,
        account: &str,
        options: &Options,
    ) -> Result<(), CredentialError> {
        let (service, account) = (string(service), string(account));
        let reason = options.reason.as_deref().map(string);
        let find = query(&service, &account, options, &reason, &[]);
        // SAFETY: as in `set`.
        match unsafe { SecItemDelete(find.0) } {
            0 => Ok(()),
            status => Err(error(status)),
        }
    }
}

// ---- Windows: the Credential Manager ----

#[cfg(target_os = "windows")]
mod imp {
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    };

    use super::{CredentialError, Options, Secret};

    /// The longest secret a generic credential holds (`CRED_MAX_CREDENTIAL_BLOB_SIZE`).
    const MAX_BLOB: usize = 5 * 512;

    const ERROR_NOT_FOUND: u32 = 1168;
    const ERROR_NO_SUCH_LOGON_SESSION: u32 = 1312;
    const ERROR_CANCELLED: u32 = 1223;
    const ERROR_ACCESS_DENIED: u32 = 5;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn target(service: &str, account: &str) -> Vec<u16> {
        wide(&format!("{service}/{account}"))
    }

    fn error(code: u32) -> CredentialError {
        match code {
            ERROR_NOT_FOUND => CredentialError::NotFound,
            ERROR_NO_SUCH_LOGON_SESSION => CredentialError::Locked,
            ERROR_CANCELLED | ERROR_ACCESS_DENIED => CredentialError::Denied,
            other => CredentialError::Failed(format!("Credential Manager error {other}")),
        }
    }

    fn last_error() -> u32 {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32
    }

    pub(super) fn set(
        service: &str,
        account: &str,
        secret: &Secret,
        _: &Options,
    ) -> Result<(), CredentialError> {
        let bytes = secret.expose().as_bytes();
        if bytes.len() > MAX_BLOB {
            return Err(CredentialError::Failed(format!(
                "a secret may be {MAX_BLOB} bytes at most here"
            )));
        }
        let mut name = target(service, account);
        let mut user = wide(account);
        // SAFETY: a zeroed `CREDENTIALW` is valid (null pointers, zeros); the strings and the
        // blob live until the call returns, which copies them.
        let ok = unsafe {
            let mut credential: CREDENTIALW = std::mem::zeroed();
            credential.Type = CRED_TYPE_GENERIC;
            credential.TargetName = name.as_mut_ptr();
            credential.UserName = user.as_mut_ptr();
            credential.CredentialBlobSize = bytes.len() as u32;
            credential.CredentialBlob = bytes.as_ptr().cast_mut();
            credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
            CredWriteW(&credential, 0)
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(error(last_error()))
        }
    }

    pub(super) fn get(
        service: &str,
        account: &str,
        _: &Options,
    ) -> Result<Secret, CredentialError> {
        let name = target(service, account);
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `found` is where the system puts a credential it allocated, which is freed
        // below once its blob is copied out.
        let owned = unsafe {
            if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) == 0 {
                return Err(error(last_error()));
            }
            if found.is_null() {
                return Err(CredentialError::Failed(
                    "Credential Manager returned no data".to_string(),
                ));
            }
            let blob_ptr = (*found).CredentialBlob;
            let len = (*found).CredentialBlobSize as usize;
            let owned = if len == 0 {
                Ok(Vec::new())
            } else if blob_ptr.is_null() {
                Err(CredentialError::Failed(
                    "Credential Manager returned null blob pointer".to_string(),
                ))
            } else {
                // SAFETY: `found` is a valid `CREDENTIALW` allocated by `CredReadW`, `len > 0`,
                // and `blob_ptr` is non-null and points to `len` readable and writable bytes
                // owned by `found` until `CredFree`.
                let bytes = std::slice::from_raw_parts(blob_ptr, len).to_vec();
                // The system's copy is zeroed before it is given back.
                std::ptr::write_bytes(blob_ptr, 0, len);
                Ok(bytes)
            };
            CredFree(found.cast());
            owned?
        };
        super::secret_from_bytes(owned)
    }

    pub(super) fn delete(service: &str, account: &str, _: &Options) -> Result<(), CredentialError> {
        let name = target(service, account);
        // SAFETY: `name` ends in a zero.
        if unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
            Ok(())
        } else {
            Err(error(last_error()))
        }
    }
}

// ---- Linux and the other desktops: the Secret Service ----

#[cfg(desktop_unix)]
mod imp {
    use std::collections::HashMap;

    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

    use super::{CredentialError, Options, Secret};

    const BUS: &str = "org.freedesktop.secrets";
    const ROOT: &str = "/org/freedesktop/secrets";
    const DEFAULT_COLLECTION: &str = "/org/freedesktop/secrets/aliases/default";
    const SERVICE: &str = "org.freedesktop.Secret.Service";
    const COLLECTION: &str = "org.freedesktop.Secret.Collection";
    const ITEM: &str = "org.freedesktop.Secret.Item";
    const PROMPT: &str = "org.freedesktop.Secret.Prompt";

    fn failed(e: impl std::fmt::Display) -> CredentialError {
        CredentialError::Failed(e.to_string())
    }

    /// A session with the service, in which secrets travel as they are (the bus is the person's
    /// own and private to them).
    struct Session {
        connection: Connection,
        path: OwnedObjectPath,
    }

    impl Session {
        fn open() -> Result<Session, CredentialError> {
            let connection = Connection::session().map_err(failed)?;
            let service = Proxy::new(&connection, BUS, ROOT, SERVICE).map_err(failed)?;
            let (_, path): (OwnedValue, OwnedObjectPath) = service
                .call("OpenSession", &("plain", Value::from("")))
                .map_err(failed)?;
            Ok(Session { connection, path })
        }

        fn proxy<'a>(
            &'a self,
            path: &'a str,
            interface: &'static str,
        ) -> Result<Proxy<'a>, CredentialError> {
            Proxy::new(&self.connection, BUS, path, interface).map_err(failed)
        }

        /// Runs the prompt the service asked for, when it did, and waits for the person.
        fn prompt(&self, path: &ObjectPath<'_>) -> Result<(), CredentialError> {
            if path.as_str() == "/" {
                return Ok(());
            }
            let prompt = self.proxy(path.as_str(), PROMPT)?;
            let mut completed = prompt.receive_signal("Completed").map_err(failed)?;
            prompt.call::<_, _, ()>("Prompt", &("",)).map_err(failed)?;
            let message = completed
                .next()
                .ok_or_else(|| failed("the prompt ended without an answer"))?;
            let (dismissed, _): (bool, OwnedValue) =
                message.body().deserialize().map_err(failed)?;
            if dismissed {
                Err(CredentialError::Denied)
            } else {
                Ok(())
            }
        }

        /// The collection secrets are kept in, unlocked.
        fn collection(&self) -> Result<OwnedObjectPath, CredentialError> {
            let path = OwnedObjectPath::try_from(DEFAULT_COLLECTION).map_err(failed)?;
            let collection = self.proxy(DEFAULT_COLLECTION, COLLECTION)?;
            let locked: bool = collection.get_property("Locked").unwrap_or(false);
            if locked {
                self.unlock(&path)?;
            }
            Ok(path)
        }

        fn unlock(&self, object: &OwnedObjectPath) -> Result<(), CredentialError> {
            let service = self.proxy(ROOT, SERVICE)?;
            let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = service
                .call("Unlock", &(vec![object.clone()],))
                .map_err(failed)?;
            self.prompt(&prompt)?;
            let locked: bool = self
                .proxy(
                    object.as_str(),
                    if object.as_str() == DEFAULT_COLLECTION {
                        COLLECTION
                    } else {
                        ITEM
                    },
                )?
                .get_property("Locked")
                .unwrap_or(false);
            if locked {
                Err(CredentialError::Locked)
            } else {
                Ok(())
            }
        }

        /// The item kept for `service` and `account`, unlocked.
        fn find(&self, service: &str, account: &str) -> Result<OwnedObjectPath, CredentialError> {
            let attributes = attributes(service, account);
            let (open, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = self
                .proxy(ROOT, SERVICE)?
                .call("SearchItems", &(attributes,))
                .map_err(failed)?;
            if let Some(item) = open.into_iter().next() {
                return Ok(item);
            }
            let item = locked.into_iter().next().ok_or(CredentialError::NotFound)?;
            self.unlock(&item)?;
            Ok(item)
        }
    }

    fn attributes<'a>(service: &'a str, account: &'a str) -> HashMap<&'a str, &'a str> {
        HashMap::from([
            ("application", "weft"),
            ("service", service),
            ("account", account),
        ])
    }

    struct SecretTuple<'a> {
        inner: (OwnedObjectPath, Vec<u8>, Vec<u8>, &'a str),
    }

    impl Drop for SecretTuple<'_> {
        fn drop(&mut self) {
            super::wipe_bytes(&mut self.inner.2);
        }
    }

    pub(super) fn set(
        service: &str,
        account: &str,
        secret: &Secret,
        _: &Options,
    ) -> Result<(), CredentialError> {
        let session = Session::open()?;
        let collection = session.collection()?;
        let properties: HashMap<&str, Value<'_>> = HashMap::from([
            (
                "org.freedesktop.Secret.Item.Label",
                Value::from(format!("{service} ({account})")),
            ),
            (
                "org.freedesktop.Secret.Item.Attributes",
                Value::new(attributes(service, account)),
            ),
        ]);
        let wrapped = SecretTuple {
            inner: (
                session.path.clone(),
                Vec::<u8>::new(),
                secret.expose().as_bytes().to_vec(),
                "text/plain",
            ),
        };
        let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = session
            .proxy(collection.as_str(), COLLECTION)?
            .call("CreateItem", &(properties, &wrapped.inner, true))
            .map_err(failed)?;
        drop(wrapped);
        session.prompt(&prompt)
    }

    pub(super) fn get(
        service: &str,
        account: &str,
        _: &Options,
    ) -> Result<Secret, CredentialError> {
        let session = Session::open()?;
        let item = session.find(service, account)?;
        let (_, _, value, _): (OwnedObjectPath, Vec<u8>, Vec<u8>, String) = session
            .proxy(item.as_str(), ITEM)?
            .call("GetSecret", &(session.path.clone(),))
            .map_err(failed)?;
        super::secret_from_bytes(value)
    }

    pub(super) fn delete(service: &str, account: &str, _: &Options) -> Result<(), CredentialError> {
        let session = Session::open()?;
        let item = session.find(service, account)?;
        let prompt: OwnedObjectPath = session
            .proxy(item.as_str(), ITEM)?
            .call("Delete", &())
            .map_err(failed)?;
        session.prompt(&prompt)
    }
}

// ---- A page, and a phone ----

#[cfg(any(target_family = "wasm", mobile))]
mod imp {
    use super::{CredentialError, Options, Secret};

    pub(super) fn set(_: &str, _: &str, _: &Secret, _: &Options) -> Result<(), CredentialError> {
        Err(CredentialError::Unsupported)
    }

    pub(super) fn get(_: &str, _: &str, _: &Options) -> Result<Secret, CredentialError> {
        Err(CredentialError::Unsupported)
    }

    pub(super) fn delete(_: &str, _: &str, _: &Options) -> Result<(), CredentialError> {
        Err(CredentialError::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_prints_without_its_text_and_is_wiped_by_hand() {
        let mut secret = Secret::new("correct horse");
        assert_eq!(format!("{secret:?}"), "Secret(..)");
        assert_eq!(secret.expose(), "correct horse");
        secret.wipe();
        assert!(secret.is_empty());
    }

    #[test]
    fn wiping_zeroes_the_room_the_text_had() {
        let mut bytes = Vec::with_capacity(64);
        bytes.extend_from_slice(b"hunter2");
        let ptr = bytes.as_ptr();
        wipe_bytes(&mut bytes);
        assert!(bytes.is_empty());
        // SAFETY: the vector still owns its 64 bytes; they were written, so they are readable.
        let room = unsafe { std::slice::from_raw_parts(ptr, 8) };
        assert!(room.iter().all(|&b| b == 0), "{room:?}");
    }

    #[test]
    fn wiping_empty_bytes_is_safe() {
        let mut empty = Vec::new();
        wipe_bytes(&mut empty);
        assert!(empty.is_empty());
    }

    #[test]
    fn secret_from_bytes_moves_valid_utf8_and_rejects_invalid_without_cloning() {
        let raw = b"top-secret-token".to_vec();
        let raw_ptr = raw.as_ptr();
        let secret = secret_from_bytes(raw).expect("valid UTF-8");
        assert_eq!(secret.expose(), "top-secret-token");
        assert_eq!(secret.expose().as_ptr(), raw_ptr);

        let empty = secret_from_bytes(Vec::new()).expect("empty secret");
        assert!(empty.is_empty());

        let err = secret_from_bytes(vec![b's', b'e', b'c', 0xff]).unwrap_err();
        assert!(matches!(err, CredentialError::Failed(_)));
    }

    #[test]
    fn an_empty_name_is_refused_before_the_store_is_asked() {
        let options = Options::default();
        assert!(matches!(
            get("", "me", &options),
            Err(CredentialError::Failed(_))
        ));
        assert!(matches!(
            set("svc", "", &Secret::new("x"), &options),
            Err(CredentialError::Failed(_))
        ));
    }

    /// The real store: set, get, replace, delete. It may ask the person (or find the store
    /// locked, as a CI machine does), so it runs only when `WEFT_TEST_CREDENTIALS=1`.
    #[test]
    fn the_system_store_round_trips() {
        if std::env::var("WEFT_TEST_CREDENTIALS").as_deref() != Ok("1") {
            return;
        }
        let service = format!("weft-test-{}", std::process::id());
        let options = Options::default();
        let _ = delete(&service, "me", &options);
        assert_eq!(
            get(&service, "me", &options),
            Err(CredentialError::NotFound)
        );
        set(&service, "me", &Secret::new("one"), &options).unwrap();
        assert_eq!(get(&service, "me", &options).unwrap().expose(), "one");
        set(&service, "me", &Secret::new("two ü"), &options).unwrap();
        assert_eq!(get(&service, "me", &options).unwrap().expose(), "two ü");
        delete(&service, "me", &options).unwrap();
        assert_eq!(
            get(&service, "me", &options),
            Err(CredentialError::NotFound)
        );
        assert_eq!(
            delete(&service, "me", &options),
            Err(CredentialError::NotFound)
        );
    }
}
