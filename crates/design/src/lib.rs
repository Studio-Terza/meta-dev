#![deny(clippy::wildcard_enum_match_arm)]

mod cli;
mod hook_event;
mod lint;

pub use cli::outcome::Outcome;
pub use cli::uttered::{Said, Settled, Uttered};
pub use cli::{Agents, Answer, Asked, Cli, Failure};
pub use hook_event::HookEvent;
pub use lint::{Lint, Root, Verdict};
