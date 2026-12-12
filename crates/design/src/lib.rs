#![deny(clippy::wildcard_enum_match_arm)]

mod cli;
mod hook_event;

pub use cli::outcome::Outcome;
pub use cli::uttered::{Said, Settled, Uttered};
pub use cli::{Agents, Axis, Built, Cli, Count, Counting, Failure, Permille, Sought};
pub use hook_event::HookEvent;
