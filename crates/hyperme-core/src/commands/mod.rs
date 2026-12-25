//! Voice commands (specs/27-voice-commands): what a dictation is routed to, the tools a command
//! can call, and how a command is understood. Nothing here is wired to the dictation path yet.

pub mod dates;
pub mod day;
pub mod event;
pub mod handler;
pub mod keywords;
pub mod questions;
pub mod refers;
pub mod remind;
pub mod route;
pub mod similar;
pub mod stages;
pub mod task_actions;
pub mod ticket;
pub mod tools;
