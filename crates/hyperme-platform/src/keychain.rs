//! Provider keys in the macOS keychain (R-25). All of a service's keys live in one generic
//! password (service "HyperMe", account [`KEYS_ACCOUNT`]) as a small JSON object from provider
//! to key. Nothing here logs or returns a key except `get`.
//!
//! Why one item: a build without a Team ID (our self-signed and ad-hoc builds) reads the
//! keychain under a partition named by its own code hash, which changes with every build, so
//! macOS asks for the login password once per item after each rebuild or update. One item
//! makes that one prompt instead of one per key; a Team ID makes it none (docs/RELEASING.md).
//! Keys saved by older builds, one item per provider, move into the shared item when read.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;

use hyperme_core::secrets::{SecretError, SecretStore};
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

/// The keychain, as a [`SecretStore`].
#[derive(Clone)]
pub struct KeychainStore {
    service: String,
}

impl fmt::Debug for KeychainStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeychainStore")
            .field("service", &self.service)
            .finish()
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
        KeychainStore {
            service: service.to_owned(),
        }
    }
}

/// The keychain's own message for an error code. It never contains the key.
fn keychain_error(
    what: &str,
    provider: &str,
    error: security_framework::base::Error,
) -> SecretError {
    let reason = error
        .message()
        .unwrap_or_else(|| format!("error {}", error.code()));
    SecretError(format!("could not {what} the {provider} key: {reason}"))
}

impl KeychainStore {
    fn read_keys(&self) -> Result<Keys, SecretError> {
        match get_generic_password(&self.service, KEYS_ACCOUNT) {
            Ok(bytes) => parse_keys(&bytes),
            Err(error) if error.code() == ITEM_NOT_FOUND => Ok(Keys::new()),
            Err(error) => Err(keychain_error("read", "HyperMe", error)),
        }
    }

    fn write_keys(&self, keys: &Keys) -> Result<(), SecretError> {
        if keys.is_empty() {
            return match delete_generic_password(&self.service, KEYS_ACCOUNT) {
                Err(error) if error.code() != ITEM_NOT_FOUND => {
                    Err(keychain_error("delete", "HyperMe", error))
                }
                _ => Ok(()),
            };
        }
        set_generic_password(&self.service, KEYS_ACCOUNT, &encode_keys(keys))
            .map_err(|error| keychain_error("save", "HyperMe", error))
    }

    /// A key an older build saved in its own item, if there is one.
    fn read_legacy(&self, provider: &str) -> Result<Option<String>, SecretError> {
        match get_generic_password(&self.service, provider) {
            Ok(bytes) => String::from_utf8(bytes).map(Some).map_err(|_| {
                SecretError(format!("the {provider} key in the keychain is not text"))
            }),
            Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
            Err(error) => Err(keychain_error("read", provider, error)),
        }
    }

    /// Removes an older build's item for `provider`; best effort, the shared item wins.
    fn drop_legacy(&self, provider: &str) {
        let _ = delete_generic_password(&self.service, provider);
    }
}

impl SecretStore for KeychainStore {
    fn get(&self, provider: &str) -> Result<Option<String>, SecretError> {
        let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut keys = self.read_keys()?;
        if let Some(key) = keys.get(provider) {
            return Ok(Some(key.clone()));
        }
        let Some(key) = self.read_legacy(provider)? else {
            return Ok(None);
        };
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
        let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut keys = self.read_keys()?;
        keys.insert(provider.to_owned(), key.to_owned());
        self.write_keys(&keys)?;
        self.drop_legacy(provider);
        Ok(())
    }

    fn delete(&self, provider: &str) -> Result<(), SecretError> {
        let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut keys = self.read_keys()?;
        if keys.remove(provider).is_some() {
            self.write_keys(&keys)?;
        }
        match delete_generic_password(&self.service, provider) {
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

    /// The shared item round-trips several providers' keys.
    #[test]
    fn keys_round_trip_through_the_shared_item() {
        let mut keys = Keys::new();
        keys.insert("groq".into(), "fake-key-aaaa".into());
        keys.insert("openai".into(), "fake-key-bbbb".into());
        assert_eq!(parse_keys(&encode_keys(&keys)).unwrap(), keys);
    }

    /// A damaged item is an error that never echoes its bytes.
    #[test]
    fn a_damaged_item_is_an_error_without_its_contents() {
        let error = parse_keys(b"fake-key-cccc").unwrap_err();
        assert!(!error.to_string().contains("fake-key"), "{error}");
    }
}
