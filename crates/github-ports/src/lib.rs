#![deny(clippy::wildcard_enum_match_arm)]

mod annotation;
mod output;

pub use annotation::{Annotation, Level, Message, Unannotated};
pub use output::{OutputName, OutputValue, StepOutput, Unassignable};
