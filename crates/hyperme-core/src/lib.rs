//! HyperMe's core: config, the dictation state machine and the traits that keep platform and
//! network code out of it. Nothing here calls the OS or the network.

pub mod actions;
pub mod approval;
pub mod audio;
pub mod brief;
pub mod calendar;
pub mod chat;
pub mod commands;
pub mod config;
pub mod config_file;
pub mod connector_settings;
pub mod connector_setup;
pub mod connectors;
pub mod cost;
pub mod diagnostics;
pub mod dictation;
pub mod dictionary;
pub mod edit;
pub mod fallback;
pub mod field_watch;
pub mod geometry;
pub mod health;
pub mod hints;
pub mod lang;
pub mod learning;
pub mod llm;
pub mod mail;
pub mod microphones;
pub mod people;
pub mod registry;
pub mod report;
pub mod samples;
pub mod schedule;
pub mod scheduler;
pub mod secrets;
pub mod sheet;
pub mod sync;
pub mod tasks;
pub mod tone;
pub mod trace;
pub mod traits;
pub mod usage;
pub mod waiting_mark;
pub mod warnings;

/// Throwaway for issue 711.
pub const THROWAWAY: &str = include_str! {"../../../docs/PRD.md"};
