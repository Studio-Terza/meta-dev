#![deny(clippy::wildcard_enum_match_arm)]

mod command;
mod dispatch_failure;
mod ignored;
mod shell;
mod started;
mod system_shell;

pub use command::{Heard, Unanswered};
pub use dispatch_failure::DispatchFailure;
pub use shell::{Call, Complained, Output, Printed, Ran, Shell, ShellFiller, shell_ops};
pub use started::{Pid, Started};
pub use system_shell::SystemShell;
