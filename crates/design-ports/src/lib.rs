#![deny(clippy::wildcard_enum_match_arm)]

mod agent;

pub use agent::{Agent, AgentLoad, AgentUnload, Unlisted};
