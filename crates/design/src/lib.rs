#![deny(clippy::wildcard_enum_match_arm)]

mod cli;
mod hook_event;

pub use cli::{Cli, Failure};
