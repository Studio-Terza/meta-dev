#![deny(clippy::wildcard_enum_match_arm)]

mod command;
mod dispatch_failure;
mod ignored;
mod scripted;
mod shell;
mod system_shell;

pub use command::{Command, Heard, Unanswered};
pub use dispatch_failure::DispatchFailure;
pub use scripted::Scripted;
pub use shell::{Call, Complained, Printed, Ran, Shell, ShellFiller, shell_ops};
pub use system_shell::SystemShell;
