#![deny(clippy::wildcard_enum_match_arm)]

mod call;
mod failure;
mod ignored;
mod started;
mod system_shell;

pub use call::built::Built;
pub use call::{Call, Fan, Lasting, Output, Ran};
pub use failure::{DispatchFailure, Unanswered};
pub use started::Started;
pub use system_shell::SystemShell;
