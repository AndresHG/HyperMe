//! Provider keys in the macOS keychain (R-25). All of a service's keys live in one generic
//! password (service "HyperMe", account [`KEYS_ACCOUNT`]) as a small JSON object from provider
//! to key. Nothing here logs or returns a key except `get`.
//!
//! Why one item: a build without a Team ID (our self-signed and ad-hoc builds) reads the
//! keychain under a partition named by its own code hash, which changes with every build, so
//! macOS asks for the login password once per item after each rebuild or update. One item
//! makes that one prompt instead of one per key; a Team ID makes it none (docs/RELEASING.md).
//! Keys saved by older builds, one item per provider, move into the shared item when read.
//!
//! A test copy shares the installed app's item but opens it [`KeychainStore::read_only`]: it
//! reads keys and never saves, removes or moves one, so it can never rewrite the owner's item
//! (issue 522).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use hyperme_core::secrets::{SecretError, SecretStore};
use security_framework::base::Error;
use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};

/// `errSecItemNotFound`.
const ITEM_NOT_FOUND: i32 = -25300;

/// The account of the one item that holds all of a service's keys.
pub const KEYS_ACCOUNT: &str = "HyperMe keys";

/// Serialises read-modify-write of the shared item within the process.
static LOCK: Mutex<()> = Mutex::new(());

/// A service's keys, by provider.
type Keys = BTreeMap<String, String>;

/// Reads the shared item's bytes; a missing item is no keys.
fn parse_keys(bytes: &[u8]) -> Result<Keys, SecretError> {
    serde_json::from_slice(bytes)
        .map_err(|_| SecretError("the HyperMe keys in the keychain are not readable".into()))
}

fn encode_keys(keys: &Keys) -> Vec<u8> {
    serde_json::to_vec(keys).expect("a map of strings always serialises")
}

/// What a test copy is told when it tries to change a key.
const READ_ONLY: &str = "This is a test copy of HyperMe: it uses the installed app's keys but \
never saves or removes them. Change the key in the installed HyperMe.";

/// The keychain's generic passwords, one item per service and account. Behind a trait only so
/// tests can check what is written without touching the real Keychain.
trait Items: Send + Sync {
    /// The item's bytes; a missing item is `None`.
    fn get(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>, Error>;
    fn set(&self, service: &str, account: &str, bytes: &[u8]) -> Result<(), Error>;
    /// A missing item is the keychain's `errSecItemNotFound`.
    fn delete(&self, service: &str, account: &str) -> Result<(), Error>;
}

/// The login keychain.
struct Keychain;

/// Spec 671 (R-27, AC-26): every call this process made to the real Keychain, in a rig build
/// only, so a run with a scenario can show it made none.
#[cfg(feature = "rig")]
static KEYCHAIN_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many times this process has called the real Keychain (a rig build only).
#[cfg(feature = "rig")]
pub fn keychain_calls() -> usize {
    KEYCHAIN_CALLS.load(std::sync::atomic::Ordering::SeqCst)
}

impl Keychain {
    fn count(&self) {
        #[cfg(feature = "rig")]
        KEYCHAIN_CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Items for Keychain {
    fn get(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>, Error> {
        self.count();
        match get_generic_password(service, account) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
            Err(error) => Err(error),
        }
    }
    fn set(&self, service: &str, account: &str, bytes: &[u8]) -> Result<(), Error> {
        self.count();
        set_generic_password(service, account, bytes)
    }
    fn delete(&self, service: &str, account: &str) -> Result<(), Error> {
        self.count();
        delete_generic_password(service, account)
    }
}

/// The keychain's items in memory: for this module's tests, and the rig's scenario (spec 671,
/// R-27), which starts with no key and never touches the real Keychain.
#[cfg(any(test, feature = "rig"))]
#[derive(Default)]
struct MemoryItems(Mutex<BTreeMap<(String, String), Vec<u8>>>);

#[cfg(any(test, feature = "rig"))]
impl Items for MemoryItems {
    fn get(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>, Error> {
        let items = self.0.lock().unwrap_or_else(|p| p.into_inner());
        Ok(items.get(&(service.into(), account.into())).cloned())
    }
    fn set(&self, service: &str, account: &str, bytes: &[u8]) -> Result<(), Error> {
        let mut items = self.0.lock().unwrap_or_else(|p| p.into_inner());
        items.insert((service.into(), account.into()), bytes.to_vec());
        Ok(())
    }
    fn delete(&self, service: &str, account: &str) -> Result<(), Error> {
        let mut items = self.0.lock().unwrap_or_else(|p| p.into_inner());
        match items.remove(&(service.into(), account.into())) {
            Some(_) => Ok(()),
            None => Err(Error::from_code(ITEM_NOT_FOUND)),
        }
    }
}

/// Accounts whose key the in-memory keychain fails to read, as a locked or damaged keychain
/// would (a rig build only): set by the rig's `POST /rig/keychain-fault/<account>`, so an end to
/// end test reaches what the app says when one key cannot be read (#1086).
#[cfg(feature = "rig")]
static FAILING: Mutex<std::collections::BTreeSet<String>> =
    Mutex::new(std::collections::BTreeSet::new());

/// Makes every later read of `account`'s key from an in-memory store fail (a rig build only).
#[cfg(feature = "rig")]
pub fn fail_reads_of(account: &str) {
    FAILING
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(account.to_owned());
}

/// The keychain, as a [`SecretStore`].
#[derive(Clone)]
pub struct KeychainStore {
    service: String,
    read_only: bool,
    items: Arc<dyn Items>,
    /// Made by [`KeychainStore::in_memory`] (a rig build only).
    #[cfg(feature = "rig")]
    in_memory: bool,
}

impl fmt::Debug for KeychainStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("KeychainStore");
        debug.field("service", &self.service);
        if self.read_only {
            debug.field("read_only", &true);
        }
        debug.finish()
    }
}

impl Default for KeychainStore {
    fn default() -> Self {
        Self::with_service("HyperMe")
    }
}

impl KeychainStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// A store under another service name, so tests never touch the app's entries.
    pub fn with_service(service: &str) -> Self {
        Self::with_items(service, Arc::new(Keychain))
    }

    fn with_items(service: &str, items: Arc<dyn Items>) -> Self {
        KeychainStore {
            service: service.to_owned(),
            read_only: false,
            items,
            #[cfg(feature = "rig")]
            in_memory: false,
        }
    }

    /// A store whose items live in this process's memory, empty at start and shared by every
    /// such store, so a key saved through one is read through another (spec 671, R-27: a rig
    /// build's scenario). It never calls the real Keychain.
    #[cfg(feature = "rig")]
    pub fn in_memory(service: &str) -> Self {
        static MEMORY: std::sync::OnceLock<Arc<MemoryItems>> = std::sync::OnceLock::new();
        let mut store = Self::with_items(service, MEMORY.get_or_init(Arc::default).clone());
        store.in_memory = true;
        store
    }

    /// Whether this store was made by [`KeychainStore::in_memory`], so a test can check it
    /// before it writes anything (a rig build only).
    #[cfg(feature = "rig")]
    pub fn is_in_memory(&self) -> bool {
        self.in_memory
    }

    /// The same store, but it only reads: saving or removing a key is refused, and a key an
    /// older build left in its own item is read where it is, never moved (issue 522).
    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    /// Whether this store refuses to change keys.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// The keychain service this store reads and writes (the app's tests check a test copy
    /// never names the installed app's, #788).
    pub fn service(&self) -> &str {
        &self.service
    }

    fn refuse_if_read_only(&self) -> Result<(), SecretError> {
        if self.read_only {
            return Err(SecretError(READ_ONLY.to_owned()));
        }
        Ok(())
    }
}

/// The keychain's own message for an error code. It never contains the key.
fn keychain_error(what: &str, provider: &str, error: Error) -> SecretError {
    let reason = error
        .message()
        .unwrap_or_else(|| format!("error {}", error.code()));
    SecretError(format!("could not {what} the {provider} key: {reason}"))
}

impl KeychainStore {
    fn read_keys(&self) -> Result<Keys, SecretError> {
        match self.items.get(&self.service, KEYS_ACCOUNT) {
            Ok(Some(bytes)) => parse_keys(&bytes),
            Ok(None) => Ok(Keys::new()),
            Err(error) => Err(keychain_error("read", "HyperMe", error)),
        }
    }

    fn write_keys(&self, keys: &Keys) -> Result<(), SecretError> {
        self.refuse_if_read_only()?;
        if keys.is_empty() {
            return match self.items.delete(&self.service, KEYS_ACCOUNT) {
                Err(error) if error.code() != ITEM_NOT_FOUND => {
                    Err(keychain_error("delete", "HyperMe", error))
                }
                _ => Ok(()),
            };
        }
        self.items
            .set(&self.service, KEYS_ACCOUNT, &encode_keys(keys))
            .map_err(|error| keychain_error("save", "HyperMe", error))
    }

    /// A key an older build saved in its own item, if there is one.
    fn read_legacy(&self, provider: &str) -> Result<Option<String>, SecretError> {
        match self.items.get(&self.service, provider) {
            Ok(Some(bytes)) => String::from_utf8(bytes).map(Some).map_err(|_| {
                SecretError(format!("the {provider} key in the keychain is not text"))
            }),
            Ok(None) => Ok(None),
            Err(error) => Err(keychain_error("read", provider, error)),
        }
    }

    /// Removes an older build's item for `provider`; best effort, the shared item wins.
    fn drop_legacy(&self, provider: &str) {
        if !self.read_only {
            let _ = self.items.delete(&self.service, provider);
        }
    }
}

impl SecretStore for KeychainStore {
    fn get(&self, provider: &str) -> Result<Option<String>, SecretError> {
        #[cfg(feature = "rig")]
        if self.in_memory
            && FAILING
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(provider)
        {
            return Err(SecretError(format!("the {provider} key could not be read")));
        }
        let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut keys = self.read_keys()?;
        if let Some(key) = keys.get(provider) {
            return Ok(Some(key.clone()));
        }
        let Some(key) = self.read_legacy(provider)? else {
            return Ok(None);
        };
        // A test copy reads the old item where it is: moving it would rewrite the owner's item.
        if self.read_only {
            return Ok(Some(key));
        }
        keys.insert(provider.to_owned(), key.clone());
        if self.write_keys(&keys).is_ok() {
            self.drop_legacy(provider);
        }
        Ok(Some(key))
    }

    fn set(&self, provider: &str, key: &str) -> Result<(), SecretError> {
        let key = key.trim();
        if key.is_empty() {
            return Err(SecretError(format!("the {provider} key is empty")));
        }
        self.refuse_if_read_only()?;
        let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut keys = self.read_keys()?;
        keys.insert(provider.to_owned(), key.to_owned());
        self.write_keys(&keys)?;
        self.drop_legacy(provider);
        Ok(())
    }

    fn delete(&self, provider: &str) -> Result<(), SecretError> {
        self.refuse_if_read_only()?;
        let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut keys = self.read_keys()?;
        if keys.remove(provider).is_some() {
            self.write_keys(&keys)?;
        }
        match self.items.delete(&self.service, provider) {
            Err(error) if error.code() != ITEM_NOT_FOUND => {
                Err(keychain_error("delete", provider, error))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1086: a fault set for one account fails reads of that account's key from an in-memory
    /// store, as a locked keychain would; every other key still reads.
    #[cfg(feature = "rig")]
    #[test]
    fn a_faulted_account_fails_to_read_and_the_others_still_do() {
        let store = KeychainStore::in_memory("HyperMe");
        store.set("rig-fault-kept", "kept-key").unwrap();
        store.set("rig-fault-failed", "lost-key").unwrap();
        fail_reads_of("rig-fault-failed");
        assert!(store.get("rig-fault-failed").is_err());
        assert_eq!(
            store.get("rig-fault-kept").unwrap().as_deref(),
            Some("kept-key")
        );
    }

    /// Spec 671 AC-26: a rig scenario's stores share one set of items in memory, start empty,
    /// and call the real Keychain not once, whatever they read, save or remove.
    #[cfg(feature = "rig")]
    #[test]
    fn memory_stores_share_their_items_and_never_call_the_keychain() {
        let before = keychain_calls();
        let one = KeychainStore::in_memory("HyperMe");
        let other = KeychainStore::in_memory("HyperMe");
        assert!(one.is_in_memory() && other.is_in_memory());
        assert!(!KeychainStore::with_service("HyperMe").is_in_memory());
        assert_eq!(one.get("rig-test-provider").unwrap(), None);
        one.set("rig-test-provider", "made-up").unwrap();
        assert_eq!(
            other.get("rig-test-provider").unwrap().as_deref(),
            Some("made-up")
        );
        other.delete("rig-test-provider").unwrap();
        assert_eq!(one.get("rig-test-provider").unwrap(), None);
        assert_eq!(keychain_calls(), before);
    }

    /// The shared item round-trips several providers' keys.
    #[test]
    fn keys_round_trip_through_the_shared_item() {
        let mut keys = Keys::new();
        keys.insert("groq".into(), "fake-key-aaaa".into());
        keys.insert("openai".into(), "fake-key-bbbb".into());
        assert_eq!(parse_keys(&encode_keys(&keys)).unwrap(), keys);
    }

    fn memory_store(read_only: bool) -> (KeychainStore, Arc<MemoryItems>) {
        let items = Arc::new(MemoryItems::default());
        let mut store = KeychainStore::with_items("HyperMe", items.clone());
        if read_only {
            store = store.read_only();
        }
        (store, items)
    }

    fn snapshot(items: &MemoryItems) -> BTreeMap<(String, String), Vec<u8>> {
        items.0.lock().unwrap().clone()
    }

    /// Issue 522 (a): a read-only store (a test copy's) never writes the shared item: saving
    /// and removing a key are refused in plain words, and the item is left as it was.
    #[test]
    fn a_read_only_store_never_writes_the_shared_item() {
        let (store, items) = memory_store(true);
        let mut keys = Keys::new();
        keys.insert("groq".into(), "fake-key-owner".into());
        items
            .set("HyperMe", KEYS_ACCOUNT, &encode_keys(&keys))
            .unwrap();
        let before = snapshot(&items);

        let error = store.set("groq", "fake-key-test").unwrap_err().to_string();
        assert!(error.contains("test copy"), "{error}");
        assert!(error.contains("installed HyperMe"), "{error}");
        assert!(!error.contains("fake-key"), "{error}");
        let error = store.delete("groq").unwrap_err().to_string();
        assert!(error.contains("test copy"), "{error}");
        assert_eq!(snapshot(&items), before, "the owner's item is untouched");
        assert_eq!(
            store.get("groq").unwrap().as_deref(),
            Some("fake-key-owner")
        );
    }

    /// Issue 522 (a): a read-only store still reads a key an older build saved in its own item,
    /// but never moves it into the shared item or deletes the old one.
    #[test]
    fn a_read_only_store_never_migrates_legacy_items() {
        let (store, items) = memory_store(true);
        items.set("HyperMe", "groq", b"fake-key-legacy").unwrap();
        let before = snapshot(&items);
        assert_eq!(
            store.get("groq").unwrap().as_deref(),
            Some("fake-key-legacy")
        );
        assert_eq!(snapshot(&items), before, "no migration in a test copy");
    }

    /// The other direction: the installed app's store still saves, removes and migrates.
    #[test]
    fn a_writable_store_saves_and_migrates() {
        let (store, items) = memory_store(false);
        items.set("HyperMe", "openai", b"fake-key-legacy").unwrap();
        assert_eq!(
            store.get("openai").unwrap().as_deref(),
            Some("fake-key-legacy")
        );
        assert_eq!(
            items.get("HyperMe", "openai").unwrap(),
            None,
            "old item moved"
        );
        store.set("groq", "fake-key-new").unwrap();
        let shared = parse_keys(&items.get("HyperMe", KEYS_ACCOUNT).unwrap().unwrap()).unwrap();
        assert_eq!(
            shared.get("openai").map(String::as_str),
            Some("fake-key-legacy")
        );
        assert_eq!(shared.get("groq").map(String::as_str), Some("fake-key-new"));
        store.delete("groq").unwrap();
        store.delete("openai").unwrap();
        assert_eq!(items.get("HyperMe", KEYS_ACCOUNT).unwrap(), None);
    }

    /// A damaged item is an error that never echoes its bytes.
    #[test]
    fn a_damaged_item_is_an_error_without_its_contents() {
        let error = parse_keys(b"fake-key-cccc").unwrap_err();
        assert!(!error.to_string().contains("fake-key"), "{error}");
    }
}
