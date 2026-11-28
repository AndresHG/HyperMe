//! Slice 9 (keychain half): the macOS keychain behind `SecretStore` (R-25, AC-18). The live
//! tests write to the login keychain under a test service name and clean up after themselves;
//! they are ignored by default so `cargo test` never touches the user's keychain. Run them with
//! `cargo test -p hyperme-platform --test keychain -- --ignored`.

#![cfg(target_os = "macos")]

use hyperme_core::secrets::SecretStore;
use hyperme_platform::keychain::KeychainStore;

const FAKE: &str = "fake-key-eeee";

fn store() -> KeychainStore {
    KeychainStore::with_service("HyperMe tests")
}

fn provider(name: &str) -> String {
    format!("{name}-{}", std::process::id())
}

/// R-25: an empty or blank key is refused rather than stored.
#[test]
fn blank_keys_are_refused() {
    let error = store().set("groq", "  ").unwrap_err();
    assert!(error.to_string().contains("empty"), "{error}");
}

/// R-25: the store's debug output names its service, never a key.
#[test]
fn debug_output_names_only_the_service() {
    assert_eq!(
        format!("{:?}", store()),
        r#"KeychainStore { service: "HyperMe tests" }"#
    );
}

/// AC-18: keys are written to and read from the keychain through `SecretStore`; replacing and
/// deleting work, and a missing key is `None`, not an error.
#[test]
#[ignore = "writes to the login keychain"]
fn keys_round_trip_through_the_keychain() {
    let store = store();
    let provider = provider("roundtrip");
    assert_eq!(store.get(&provider).unwrap(), None);
    store.set(&provider, FAKE).unwrap();
    assert_eq!(store.get(&provider).unwrap().as_deref(), Some(FAKE));
    store.set(&provider, " fake-key-ffff \n").unwrap();
    assert_eq!(
        store.get(&provider).unwrap().as_deref(),
        Some("fake-key-ffff"),
        "keys are trimmed"
    );
    store.delete(&provider).unwrap();
    assert_eq!(store.get(&provider).unwrap(), None);
    store.delete(&provider).unwrap();
}

/// Keychain prompt fix: several keys share one keychain item, so a new build without a Team ID
/// asks for the password once, not once per key; a key an older build saved in its own item
/// is still read, then moved into the shared item.
#[test]
#[ignore = "writes to the login keychain"]
fn keys_share_one_item_and_old_items_move_into_it() {
    use security_framework::passwords::{get_generic_password, set_generic_password};
    let service = format!("HyperMe tests {}", std::process::id());
    let store = KeychainStore::with_service(&service);
    let (old, new) = (provider("old"), provider("new"));

    set_generic_password(&service, &old, b"fake-key-1111").unwrap();
    store.set(&new, "fake-key-2222").unwrap();
    assert_eq!(store.get(&old).unwrap().as_deref(), Some("fake-key-1111"));
    assert_eq!(
        get_generic_password(&service, &old).unwrap_err().code(),
        -25300,
        "the old per-key item is gone once moved"
    );
    let shared = get_generic_password(&service, hyperme_platform::keychain::KEYS_ACCOUNT).unwrap();
    let shared = String::from_utf8(shared).unwrap();
    assert!(shared.contains(&old) && shared.contains(&new));

    store.delete(&old).unwrap();
    store.delete(&new).unwrap();
    assert_eq!(
        get_generic_password(&service, hyperme_platform::keychain::KEYS_ACCOUNT)
            .unwrap_err()
            .code(),
        -25300,
        "the shared item goes with its last key"
    );
}
