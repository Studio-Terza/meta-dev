#![deny(clippy::wildcard_enum_match_arm)]

mod call;
mod failure;
mod ignored;
mod own_program;
mod started;
mod system_shell;

pub use call::{Call, Fan, Output, Ran};
pub use failure::{DispatchFailure, Unanswered};
pub use own_program::OwnProgram;
pub use started::Started;
pub use system_shell::SystemShell;
