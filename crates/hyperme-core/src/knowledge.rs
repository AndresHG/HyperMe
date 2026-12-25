//! The knowledge base's rules (spec 12): pages, and the plan of a change. No files, no clock, no
//! network; `hyperme-platform`'s `knowledge_store` keeps them on disk.

pub mod change;
pub mod copies;
pub mod fact;
pub mod link;
pub mod merge;
pub mod page;
pub mod private;
pub mod remember;
pub mod who;
