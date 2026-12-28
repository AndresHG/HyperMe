//! HyperMe's platform code: the real implementations of `hyperme_core::traits`. Code that only
//! works on one OS sits in a `cfg(target_os)` module.

#[cfg(unix)]
pub mod agent;
#[cfg(target_os = "macos")]
mod ax;
#[cfg(target_os = "macos")]
pub mod bubble;
pub mod card_keys;
pub mod crash;
pub mod deleted_words;
pub mod dictionary_store;
#[cfg(target_os = "macos")]
pub mod field_watcher;
pub mod forgetting;
pub mod history;
mod holding;
pub mod hotkey;
pub mod intake_store;
#[cfg(target_os = "macos")]
pub mod keychain;
pub mod knowledge_page;
pub mod knowledge_store;
pub mod learned;
pub mod learning;
pub mod log_file;
pub mod microphone;
pub mod native_bubble;
#[cfg(target_os = "macos")]
pub mod output_mute;
pub mod paste;
#[cfg(target_os = "macos")]
pub mod perf_marks;
#[cfg(target_os = "macos")]
pub mod permissions;
pub mod power;
#[cfg(target_os = "macos")]
pub mod presence;
// Spec 1049: the native quick panel's C interface.
pub mod questions;
pub mod quick_panel;
pub mod remembering;
pub mod sample_store;
#[cfg(target_os = "macos")]
pub mod selection;
#[cfg(target_os = "macos")]
pub mod sounds;
pub mod task_store;
pub mod timing;
pub mod trace_store;
pub mod whole_file;
