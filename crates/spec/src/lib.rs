#![deny(clippy::wildcard_enum_match_arm)]

mod edit;
mod message;
mod names;
mod spec;
mod typed;

pub use edit::{Edit, Misread};
