//! Throwaway branch, never merged: which numbered variant of the code this copy runs. 0 is the app as it is.
use std::sync::OnceLock;

/// The number in `HYPERME_NUMBER`, read once; the app logs it as it starts.
pub(crate) fn number() -> u32 {
    static NUMBER: OnceLock<u32> = OnceLock::new();
    *NUMBER.get_or_init(|| {
        let n = std::env::var("HYPERME_NUMBER").map_or(0, |n| n.parse().expect("a number"));
        println!("rig number {n}");
        n
    })
}
