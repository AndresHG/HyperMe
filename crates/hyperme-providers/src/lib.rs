//! HyperMe's network providers, behind the traits in `hyperme_core::traits`. Endpoints and
//! model names come from the config (R-26); keys are passed in by the caller, read from the
//! keychain, and never appear in an error message (R-25).

pub mod actions;
pub mod answers;
pub mod any;
pub mod assemblyai;
pub mod chat;
pub mod cleanup;
pub mod commands;
pub mod device;
pub mod local;
pub mod mcp;
mod messages;
pub mod models;
pub mod oauth;
pub mod openai_rt;
mod responses;
pub mod setup;
pub mod soniox;
pub mod speechmatics;
pub mod transcribe;
mod ws;
