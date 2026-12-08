#![deny(clippy::wildcard_enum_match_arm)]

mod command;
mod dispatch_failure;
mod ignored;
mod shell;
mod started;
mod system_shell;

pub use command::Unanswered;
pub use dispatch_failure::DispatchFailure;
pub use shell::{Call, Code, Complained, Ended, Fan, Output, Printed, Ran};
pub use started::{Pid, Started};
pub use system_shell::SystemShell;
