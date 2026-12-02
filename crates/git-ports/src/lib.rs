#![deny(clippy::wildcard_enum_match_arm)]

mod branch;
mod commands;

pub use branch::{Branch, Unbranched};
pub use commands::{BranchDelete, Fetch, Listing, Status, StatusShort, WorktreeAdd, WorktreeList, WorktreeRemove};
